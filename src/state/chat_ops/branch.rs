//! "Branch in new chat": a copy of the conversation up to one message.

use uuid::Uuid;

use crate::domain::{Chat, Message};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::{chats, marks, messages};

/// Copies `path` up to and including `upto` into a new chat and returns its id.
pub fn branch(ctx: &Ctx, origin: &Chat, path: &[Message], upto: &str) -> Option<String> {
    let end = path.iter().position(|m| m.id == upto)?;
    let now = now_secs();
    let chat = Chat {
        id: Uuid::new_v4().to_string(),
        pinned: false,
        summary: None,
        summary_upto: None,
        origin_chat_id: Some(origin.id.clone()),
        created_at: now,
        updated_at: now,
        ..origin.clone()
    };
    chats::insert(&ctx.db, &ctx.owner_id, &chat).ok()?;
    let mut parent = None;
    for m in &path[..=end] {
        let copy = Message {
            id: Uuid::new_v4().to_string(),
            chat_id: chat.id.clone(),
            parent_id: parent,
            ..m.clone()
        };
        messages::insert(&ctx.db, &ctx.owner_id, &copy).ok()?;
        let _ = marks::copy(&ctx.db, &ctx.owner_id, &m.id, &copy.id);
        parent = Some(copy.id);
    }
    Some(chat.id)
}
