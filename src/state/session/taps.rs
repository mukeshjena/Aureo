//! Buttons on notifications: ending work, and answering a conversation without opening the app.
//! Coding work is reached directly; a chat lives with the screen, so it is asked there.

use serde_json::Value;
use tokio::sync::watch;

use super::errand;
use super::target::Target;
use crate::agent::{jobs, run};
use crate::domain::MessageKind;
use crate::state::chat_ops::versions;
use crate::state::Ctx;
use crate::storage::repos::code::{self, Place};
use crate::storage::repos::{chats, messages};
use std::sync::{LazyLock, Mutex, PoisonError};

/// Something a chat has to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    Stop(String),
    /// Show it and let it answer what was just added.
    Answer(String),
}

static WISHES: Mutex<Vec<Wish>> = Mutex::new(Vec::new());
static NEWS: LazyLock<watch::Sender<u64>> = LazyLock::new(|| watch::channel(0).0);

fn wish(w: Wish) {
    WISHES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(w);
    NEWS.send_modify(|n| *n += 1);
}

/// Tells when there are new ones.
pub fn news() -> watch::Receiver<u64> {
    NEWS.subscribe()
}

/// The wishes so far, once.
pub fn take() -> Vec<Wish> {
    std::mem::take(&mut WISHES.lock().unwrap_or_else(PoisonError::into_inner))
}

fn place(ctx: &Ctx, project: &str, session: Option<i64>) -> Option<Place> {
    let p = code::get(&ctx.db, &ctx.owner_id, project)?;
    Some(session.map_or_else(|| p.place(), |s| Place::new(project, s)))
}

/// Stop was pressed on the notice about `go`.
pub fn halt(ctx: &Ctx, go: &str) {
    match Target::parse(go) {
        Some(Target::Code(project, session)) => {
            if let Some(at) = place(ctx, &project, session) {
                run::stop(&at);
                jobs::stop_all(&at, true);
            }
        }
        Some(Target::Chat(id)) => wish(Wish::Stop(id)),
        Some(Target::Terminal) => {
            for row in crate::terminal::session::rows() {
                crate::terminal::session::close(row.id);
            }
        }
        Some(Target::Pilot) => crate::pilot::stop(),
        _ => {}
    }
}

/// An answer that was typed into the notice about `go`.
pub fn reply(ctx: &Ctx, go: &str, words: &str) {
    match Target::parse(go) {
        Some(Target::Code(project, session)) => {
            if let Some(at) = place(ctx, &project, session) {
                run::send_to(ctx, &at, words);
            }
        }
        Some(Target::Chat(id)) => {
            let known =
                chats::list(&ctx.db, &ctx.owner_id).is_ok_and(|all| all.iter().any(|c| c.id == id));
            if !known {
                return;
            }
            let last = versions::load(ctx, &id).1.last().map(|m| m.id.clone());
            let message = crate::ui::pages::chat_support::new_message(
                &id,
                last,
                MessageKind::User,
                words.to_string(),
            );
            if messages::insert(&ctx.db, &ctx.owner_id, &message).is_ok() {
                errand::add(&id);
                wish(Wish::Answer(id));
            }
        }
        _ => {}
    }
}

/// Takes in what the phone kept while nobody listened.
pub fn replies(ctx: &Ctx, kept: &Value) {
    for r in kept["list"].as_array().into_iter().flatten() {
        if let (Some(go), Some(text)) = (r["go"].as_str(), r["text"].as_str()) {
            reply(ctx, go, text);
        }
    }
}
