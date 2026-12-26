//! Commands of the person's own that run by themselves in a project. They are kept in the app and
//! never read from the project, so a folder from somebody else cannot bring its own.

use serde::{Deserialize, Serialize};

use crate::state::Ctx;
use crate::storage::repos::settings;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steps {
    /// After each change, such as a formatter.
    #[serde(default)]
    pub after: String,
    /// Before the work counts as done, such as the tests.
    #[serde(default)]
    pub end: String,
}

fn key(project: &str) -> String {
    format!("code.steps.{project}")
}

pub fn of(ctx: &Ctx, project: &str) -> Steps {
    let kept = settings::get(&ctx.db, &ctx.owner_id, &key(project));
    let kept = kept.ok().flatten().unwrap_or_default();
    serde_json::from_str(&kept).unwrap_or_default()
}

pub fn keep(ctx: &Ctx, project: &str, steps: &Steps) {
    if let Ok(text) = serde_json::to_string(steps) {
        let _ = settings::set(&ctx.db, &ctx.owner_id, &key(project), &text);
    }
}
