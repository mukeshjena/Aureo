//! Adding what the pages name and the app can supply: the design kit and real photos.

use super::super::act::Done;
use super::super::{Session, Turn};
use crate::agent::kit;
use crate::agent::undo;
use crate::agent::workspace::Workspace;
use crate::config::code_strings as text;
use crate::online::photos;

impl Session<'_> {
    fn put(&self, ws: &Workspace, turn: i64, path: &str, content: &str) -> bool {
        undo::keep(self.ctx, self.at, turn, ws, path);
        self.run.wrote(path);
        ws.write(path, content).is_ok()
    }

    /// Writes the parts of the kit and the photos that the changed files name and lack.
    pub(in crate::agent::engine) async fn supply(
        &self,
        ws: &Workspace,
        turn: &mut Turn,
        changed: &[String],
    ) -> Vec<Done> {
        let mut out = Vec::new();
        let mut parts = kit::needed(ws, changed);
        parts.retain(|(path, content)| self.put(ws, turn.id, path, content));
        if !parts.is_empty() {
            self.run.update(|l| l.changed += parts.len());
            out.push(Done::aside("kit", text::KIT_ADDED, kit::told(&parts)));
        }
        // A picture that was looked for once is not looked for again.
        let mut missing = kit::pictures(ws, changed);
        missing.retain(|p| !turn.sought.contains(p));
        if missing.is_empty() || self.run.is_stopped() {
            return out;
        }
        let first = turn.sought.is_empty();
        turn.sought.extend(missing.iter().cloned());
        if !first && !photos::ready() {
            return out; // Said once is enough.
        }
        self.run
            .update(|l| l.status = text::FINDING_PHOTOS.to_string());
        let drawn = changed.iter().any(|p| kit::draws(ws, p, "photos/"));
        let found = tokio::select! {
            f = kit::fetch(ws, &missing, drawn) => f,
            () = self.run.stop_requested() => return out,
        };
        for path in &found.files {
            self.run.wrote(path);
        }
        self.run.update(|l| l.changed += found.files.len());
        let about = match found.files.len() {
            0 => text::NO_PHOTOS.to_string(),
            1 => text::ONE_PHOTO.to_string(),
            n => format!("{n} {}", text::PHOTOS_ADDED),
        };
        out.push(Done::aside("photos", &about, found.told));
        out
    }
}
