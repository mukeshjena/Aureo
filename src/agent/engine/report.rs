//! What a finished request leaves behind: the files it changed, how long it took, how it ended.

use serde_json::json;

use super::{Session, Turn};
use crate::agent::files::links;
use crate::agent::kit;
use crate::agent::pages;
use crate::agent::workspace::Workspace;
use crate::agent::{edit, undo};
use crate::config::code_strings as text;
use crate::made;
use crate::storage::repos::code::{self, Kind};
use crate::terminal::machine;

/// Most new files that are shown though the model did not hand them over.
const FOUND: usize = 4;

/// How a request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Done,
    /// Plan mode: the plan is ready and nothing was changed.
    Planned,
    Stopped,
    /// Too many steps for one request.
    Paused,
    Failed,
    /// The project was removed, or there was nothing to do.
    Gone,
}

impl End {
    fn code(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Planned => "plan",
            Self::Stopped => "stopped",
            Self::Paused => "paused",
            Self::Failed | Self::Gone => "failed",
        }
    }
}

impl Session<'_> {
    /// Every local file the pages changed by request `turn` point to but which is not there.
    pub fn missing_files(&self, ws: &Workspace, turn: i64) -> Vec<String> {
        let c = self.ctx;
        code::before(&c.db, &c.owner_id, self.at, turn)
            .unwrap_or_default()
            .into_iter()
            .filter(|(path, _)| path.to_lowercase().ends_with(".html") && ws.has_file(path))
            .filter(|(path, _)| !pages::is_built(ws, path))
            .flat_map(|(path, _)| {
                links::missing(ws, &path)
                    .into_iter()
                    .filter(|m| !kit::draws(ws, &path, m))
                    .map(|m| format!("{path} points to {m}, which does not exist"))
                    .collect::<Vec<_>>()
            })
            .take(12)
            .collect()
    }

    /// Files for the person: what the model handed over, else documents and pictures that are
    /// new. Many new ones are parts of an app, not results.
    pub(super) fn made(turn: &Turn) -> Vec<String> {
        let Some((dir, before)) = &turn.seen else {
            return Vec::new();
        };
        let mut new = made::fresh(before, &made::look(dir));
        new.retain(|f| made::wanted(f));
        if new.len() > FOUND {
            new.clear();
        }
        let temp = machine::temp();
        let carry = |path: &String| made::carried(temp.as_deref(), dir, path);
        let named: Vec<String> = turn.files.iter().map(carry).collect();
        made::choose(dir, &named, &new)
    }

    /// Stores the closing entry of a request.
    pub fn finish(&self, turn: &Turn, end: End, secs: i64) {
        let c = self.ctx;
        let Some(project) = self.project().filter(|_| end != End::Gone) else {
            return;
        };
        match end {
            End::Stopped => self.add(Kind::Note, text::STOPPED, ""),
            End::Paused => self.add(Kind::Note, text::STEP_LIMIT, ""),
            _ => {}
        }
        let ws = Workspace::open(&project.root);
        let files: Vec<_> = undo::changes(c, self.at, turn.id, &ws)
            .into_iter()
            .map(|(path, before, after)| {
                let state = match (&before, &after) {
                    (None, _) => "new",
                    (_, None) => "deleted",
                    _ => "edited",
                };
                let d = edit::diff(
                    before.as_deref().unwrap_or_default(),
                    after.as_deref().unwrap_or_default(),
                );
                json!({"path": path, "state": state, "added": d.added, "removed": d.removed,
                    "diff": d.text})
            })
            .collect();
        let steps = self.run.snapshot().step;
        let made = Self::made(turn);
        if files.is_empty()
            && made.is_empty()
            && steps < 2
            && matches!(end, End::Done | End::Failed)
        {
            return;
        }
        let mut meta = json!({"turn": turn.id, "end": end.code(), "secs": secs, "steps": steps,
            "files": files});
        if let Some(t) = &turn.tested {
            meta["tested"] = json!({"pages": t.pages, "pressed": t.pressed, "faults": t.faults,
                "which": turn.looks.tried});
        }
        if turn.spent[0] > 0 {
            meta["spent"] = json!(turn.spent);
            meta["guessed"] = json!(turn.guessed);
        }
        if !made.is_empty() {
            meta["made"] = json!(made);
        }
        self.add(Kind::Done, "", &meta.to_string());
    }
}
