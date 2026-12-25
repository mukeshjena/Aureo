//! Loading and persisting the selected version path of a chat.

use crate::domain::Message;
use crate::services::versions::{default_leaf, path_to};
use crate::state::Ctx;
use crate::storage::repos::{messages, settings};

/// Settings key prefix; the chat id is appended.
const KEY_LEAF_PREFIX: &str = "chat.leaf.";

fn key(chat_id: &str) -> String {
    format!("{KEY_LEAF_PREFIX}{chat_id}")
}

/// Every stored message of a chat and the selected path through them.
pub fn load(ctx: &Ctx, chat_id: &str) -> (Vec<Message>, Vec<Message>) {
    let all = messages::list(&ctx.db, &ctx.owner_id, chat_id).unwrap_or_default();
    let stored = settings::get(&ctx.db, &ctx.owner_id, &key(chat_id))
        .ok()
        .flatten();
    let mut path = stored
        .as_deref()
        .map(|leaf| path_to(&all, leaf))
        .unwrap_or_default();
    if path.is_empty() {
        path = default_leaf(&all)
            .map(|leaf| path_to(&all, leaf))
            .unwrap_or_default();
    }
    (all, path)
}

/// Remembers which version path is selected.
pub fn remember_leaf(ctx: &Ctx, chat_id: &str, leaf: &str) {
    let _ = settings::set(&ctx.db, &ctx.owner_id, &key(chat_id), leaf);
}

/// Stores the leaf of `path` as the selected one and returns the refreshed message tree.
pub fn sync(ctx: &Ctx, chat_id: &str, path: &[Message]) -> Vec<Message> {
    if let Some(last) = path.last() {
        remember_leaf(ctx, chat_id, &last.id);
    }
    messages::list(&ctx.db, &ctx.owner_id, chat_id).unwrap_or_default()
}
