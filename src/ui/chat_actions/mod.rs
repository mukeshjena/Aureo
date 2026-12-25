//! Long-running chat actions: compacting a chat, or continuing it in a new one.

pub mod commands;
mod loose;
pub mod runs;
pub mod search;
pub mod turn;

use dioxus::prelude::*;

use crate::config::strings;
use crate::domain::{Chat, Message};
use crate::markdown::gist;
use crate::memory;
use crate::online::{content, ran};
use crate::services::summarizer::Summary;
use crate::state::compact::{continue_chat, summarize};
use crate::state::Ctx;
use crate::storage::repos::{chats, messages, settings};
use crate::ui::pages::chat_support::{key_auto, visible_path_refs};

/// Letters of a reply in a notice of the phone.
const NOTICE: usize = 220;

/// What the phone says when a reply has ended: the chat and how the reply begins.
fn notice(
    ctx: &Ctx,
    chat: &str,
    temporary: bool,
    done: &Result<(), String>,
    last: Option<&Message>,
) -> (String, String) {
    let begins = |m: &Message| gist(&ran::without(&ran::answer(&m.content)), NOTICE);
    let (title, words) = match done {
        Err(why) => (strings::NOTIFY_FAILED, gist(why, NOTICE)),
        Ok(()) => (strings::NOTIFY_DONE, last.map(begins).unwrap_or_default()),
    };
    // Nothing of a temporary chat is to be read outside of it.
    if temporary || words.is_empty() {
        return (title.into(), strings::NOTIFY_BODY.into());
    }
    let all = chats::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    let name = all.into_iter().find(|c| c.id == chat).map(|c| c.title);
    match name.filter(|n| done.is_ok() && !n.trim().is_empty()) {
        Some(name) => (name, words),
        None => (title.into(), words),
    }
}

/// Setting that names the temporary chat, so it can be removed even after a restart.
pub const KEY_TEMP_CHAT: &str = "temp.chat";

/// Deletes the temporary chat and its pictures once it is no longer the open one.
pub fn drop_temporary(ctx: &Ctx, runs: runs::Runs, open: Option<&str>) -> bool {
    let id = settings::get(&ctx.db, &ctx.owner_id, KEY_TEMP_CHAT)
        .ok()
        .flatten()
        .unwrap_or_default();
    if id.is_empty() || open == Some(id.as_str()) {
        return false;
    }
    runs.discard(&id);
    if let Ok(dir) = ctx.platform.data_dir() {
        for m in messages::list(&ctx.db, &ctx.owner_id, &id).unwrap_or_default() {
            for picture in content::view(&m.content).images {
                content::delete_picture(&dir, &picture);
            }
        }
    }
    let _ = chats::delete(&ctx.db, &ctx.owner_id, &id);
    let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_TEMP_CHAT, "");
    true
}

/// Nothing is learned from the temporary chat, and it is told nothing.
fn is_temporary(ctx: &Ctx, chat: &str) -> bool {
    let kept = settings::get(&ctx.db, &ctx.owner_id, KEY_TEMP_CHAT);
    kept.ok().flatten().is_some_and(|t| t == chat)
}

/// Stores the facts that came with a summary of a chat.
pub fn keep_facts(ctx: &Ctx, chat: &str, s: &Summary) {
    if !is_temporary(ctx, chat) {
        memory::keep(ctx, chat, &s.facts);
    }
}

/// The chat page state these actions read and update.
#[derive(Clone, Copy)]
pub struct Compaction {
    pub msgs: Signal<Vec<Message>>,
    pub chat_meta: Signal<Option<Chat>>,
    pub selected: Signal<Option<String>>,
    pub compacting: Signal<bool>,
    pub error: Signal<Option<String>>,
    pub reload: Signal<u32>,
    pub current: Signal<Option<String>>,
}

impl Compaction {
    /// Folds everything but the newest turns into a summary.
    pub fn compact(mut self, ctx: &Ctx) {
        let (Some(chat), false) = ((self.chat_meta)(), (self.compacting)()) else {
            return;
        };
        let routes = ctx.routes((self.selected)().as_deref());
        if routes.is_empty() {
            return;
        }
        let ctx = ctx.clone();
        self.compacting.set(true);
        spawn(async move {
            let all = self.msgs.read().clone();
            let keep = ctx.cfg.limits.keep_recent_messages;
            let candidates: Vec<&Message> = visible_path_refs(&all, Some(&chat));
            let fold = candidates.len().saturating_sub(keep);
            if fold > 0 {
                match summarize(&ctx, routes, &candidates[..fold], chat.summary.as_deref()).await {
                    Ok(s) => {
                        let upto = candidates[fold - 1].id.clone();
                        let _ =
                            chats::set_summary(&ctx.db, &ctx.owner_id, &chat.id, &s.summary, &upto);
                        let key = key_auto(&chat.id);
                        let _ = settings::set(&ctx.db, &ctx.owner_id, &key, "0");
                        keep_facts(&ctx, &chat.id, &s);
                        let mut updated = chat.clone();
                        updated.summary = Some(s.summary);
                        updated.summary_upto = Some(upto);
                        if self.current.peek().as_ref() == Some(&updated.id) {
                            self.chat_meta.set(Some(updated));
                        }
                    }
                    Err(_) => self.error.set(Some(strings::COMPACT_FAILED.to_string())),
                }
            }
            self.compacting.set(false);
        });
    }

    /// Summarises the chat and carries on in a fresh one.
    pub fn new_chat(mut self, ctx: &Ctx) {
        let (Some(chat), false) = ((self.chat_meta)(), (self.compacting)()) else {
            return;
        };
        let routes = ctx.routes((self.selected)().as_deref());
        if routes.is_empty() {
            return;
        }
        let ctx = ctx.clone();
        self.compacting.set(true);
        spawn(async move {
            let all = self.msgs.read().clone();
            let candidates: Vec<&Message> = visible_path_refs(&all, Some(&chat));
            match summarize(&ctx, routes, &candidates, chat.summary.as_deref()).await {
                Ok(s) => {
                    keep_facts(&ctx, &chat.id, &s);
                    let fresh = continue_chat(&ctx, &chat, &s.summary, (self.selected)());
                    self.reload.set((self.reload)() + 1);
                    // Only when the person is still in the chat they asked this for.
                    if self.current.peek().as_ref() == Some(&chat.id) {
                        self.current.set(Some(fresh.id));
                    }
                }
                Err(_) => self.error.set(Some(strings::COMPACT_FAILED.to_string())),
            }
            self.compacting.set(false);
        });
    }
}
