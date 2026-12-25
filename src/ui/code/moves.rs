//! What a conversation can do to its project besides talking: taking changes back, keeping
//! them, going to another point, and opening a shell.

use std::collections::HashMap;

use dioxus::prelude::*;
use serde_json::json;

use super::session::blocks::Change;
use super::session::finish::{votes_kept, votes_of};
use crate::agent::{undo, workspace::Workspace};
use crate::config::{code_strings as text, work_strings as words};
use crate::state::session::{Nav, Page};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{self, Kind, Place, Project};
use crate::storage::repos::settings;
use crate::terminal::{machine, session};
use crate::ui::terminal::new_shell;

fn tell(ctx: &Ctx, at: &Place, told: &str, meta: &serde_json::Value) {
    let (db, me) = (&ctx.db, &ctx.owner_id);
    let meta = json!([meta]).to_string();
    let _ = code::append(db, me, at, Kind::Result, told, &meta, now_secs());
}

/// Takes the changes of request `turn` and later ones back, and tells the model.
pub fn undo_turn(ctx: &Ctx, project: &Project, at: &Place, turn: i64) -> Result<usize, String> {
    let files = undo::restore(ctx, project, at, turn)?;
    if files.is_empty() {
        return Err(text::NOTHING_TO_UNDO.into());
    }
    let note = format!("{} ({})", text::DID_UNDO, files.len());
    let told = format!(
        "The user took back your changes. These files are again as they were before that request; \
read them before editing:\n{}",
        files.join("\n")
    );
    let meta = json!({"op": "undo", "turn": turn, "note": note, "ok": true});
    tell(ctx, at, &told, &meta);
    Ok(files.len())
}

/// Puts one file back as it was before request `turn`, and tells the model.
pub fn put_back(
    ctx: &Ctx,
    project: &Project,
    at: &Place,
    turn: i64,
    path: &str,
) -> Result<(), String> {
    undo::restore_one(ctx, project, at, turn, path)?;
    let told = format!(
        "The user took back your changes to {path}. Read it before editing it again; the other \
files stay as you left them."
    );
    let note = format!("{} {path}", words::REVERTED);
    let meta = json!({"op": "undo", "turn": turn, "path": path, "note": note, "ok": true});
    tell(ctx, at, &told, &meta);
    Ok(())
}

fn key(what: &str, id: &str) -> String {
    format!("code.{what}.{id}")
}

fn kept(ctx: &Ctx, key: &str) -> String {
    let found = settings::get(&ctx.db, &ctx.owner_id, key);
    found.ok().flatten().unwrap_or_default()
}

/// Where the accepted request of one conversation is noted.
fn kept_of(at: &Place) -> String {
    format!("code.kept.{}#{}", at.project, at.session)
}

/// The last request whose changes were accepted.
pub fn accepted(ctx: &Ctx, at: &Place) -> i64 {
    // The first key is from when a project had one note for all its conversations.
    let of = |key: &str| kept(ctx, key).parse::<i64>().unwrap_or_default();
    of(&key("kept", &at.project)).max(of(&kept_of(at)))
}

pub fn accept(ctx: &Ctx, at: &Place, turn: i64) {
    let _ = settings::set(&ctx.db, &ctx.owner_id, &kept_of(at), &turn.to_string());
}

/// Of the changes since request `turn`, those that still make a difference. A file that was made
/// and deleted again by hand leaves nothing to decide.
pub fn still_open(ctx: &Ctx, at: &Place, turn: i64, mut files: Vec<Change>) -> Vec<Change> {
    let Some(project) = code::get(&ctx.db, &ctx.owner_id, &at.project) else {
        return files;
    };
    let now = undo::changes(ctx, at, turn, &Workspace::open(&project.root));
    files.retain(|c| now.iter().any(|(path, ..)| *path == c.path));
    files
}

pub fn votes(ctx: &Ctx, id: &str) -> HashMap<i64, bool> {
    votes_of(&kept(ctx, &key("votes", id)))
}

pub fn keep_votes(ctx: &Ctx, id: &str, all: &HashMap<i64, bool>) {
    let _ = settings::set(&ctx.db, &ctx.owner_id, &key("votes", id), &votes_kept(all));
}

/// Goes to a shell in the project's folder, the open one if there is any.
pub fn shell_here(ctx: &Ctx, id: &str, mut page: Nav) {
    let Some(p) = code::get(&ctx.db, &ctx.owner_id, id) else {
        return;
    };
    let open = session::rows()
        .into_iter()
        .find(|r| r.typed && r.alive && r.project.as_deref() == Some(id));
    match (open, Workspace::open(&p.root)) {
        (Some(r), _) => page.terminal.set(Some(r.id)),
        (None, Workspace::Dir(dir)) if machine::ready() => {
            new_shell(page, &dir, &p.name, Some(id));
        }
        _ => {}
    }
    page.set(Page::Terminal);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::config::{presets::PresetCatalog, AppConfig};
    use crate::storage::{repos::owners, Db};

    #[test]
    fn a_file_that_came_and_went_is_not_open() {
        let dir = std::env::temp_dir().join(format!("aureo-open-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let ctx = Ctx {
            cfg: Arc::new(AppConfig::load().expect("config")),
            presets: Arc::new(PresetCatalog::load(None).expect("presets")),
            db: Db::open_in_memory().expect("db"),
            owner_id: "a".into(),
            platform: Arc::from(crate::platform::current()),
        };
        owners::create(&ctx.db, "a", "h", 1).expect("owner");
        let project = Project {
            id: "p".into(),
            name: "site".into(),
            root: dir.display().to_string(),
            auto: false,
            plan: false,
            session: 0,
            profile_id: None,
            updated_at: 1,
        };
        code::create(&ctx.db, "a", &project).expect("project");
        let ws = Workspace::open(&project.root);
        let at = project.place();
        ws.write("old", "1").expect("write");
        for name in ["old", "made", "gone"] {
            undo::keep(&ctx, &at, 1, &ws, name);
            ws.write(name, "2").expect("write");
        }
        let files = ["old", "made", "gone"].map(|path| Change {
            path: path.into(),
            ..Change::default()
        });
        let open = |ctx: &Ctx| {
            let left = still_open(ctx, &at, 1, files.to_vec());
            left.into_iter().map(|c| c.path).collect::<Vec<_>>()
        };
        assert_eq!(open(&ctx), ["old", "made", "gone"]);
        ws.delete("gone").expect("delete");
        ws.delete("old").expect("delete");
        // The old file can still be brought back, so it stays.
        assert_eq!(open(&ctx), ["old", "made"]);
        std::fs::remove_dir_all(dir).ok();
    }
}
