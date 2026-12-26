//! Replies that can be worked with: roadmaps, check boxes and suggested messages.

pub mod card;
pub mod next;
mod quiz;
pub mod review;
pub mod strings;
mod topic;

use std::collections::HashMap;

use dioxus::prelude::*;

use crate::domain::Message;
use crate::learn::marks::{outlines, Marks, Outline};
use crate::state::Ctx;
use crate::storage::repos::marks;

/// What was ticked and answered in the open chat, for everything drawn in it.
#[derive(Clone, Copy, PartialEq)]
pub struct Kept {
    all: Signal<HashMap<String, Marks>>,
    /// Every phase in the chat.
    courses: Memo<Vec<Outline>>,
    /// Words are being looked for, so nothing may stay folded.
    finding: Signal<bool>,
    /// Next messages are wanted.
    pub suggests: bool,
    keep: Callback<(String, String, Option<&'static str>)>,
}

impl Kept {
    /// The mark at one place of a message.
    pub fn get(&self, message: &str, slot: &str) -> Option<String> {
        self.all.read().get(message)?.get(slot).cloned()
    }

    /// All marks of a message.
    pub fn of(&self, message: &str) -> Marks {
        self.all.read().get(message).cloned().unwrap_or_default()
    }

    /// The same, for work done on a tap.
    pub fn now(&self, message: &str) -> Marks {
        self.all.peek().get(message).cloned().unwrap_or_default()
    }

    /// Keeps a mark, or takes it away.
    pub fn put(&self, message: &str, slot: &str, value: Option<&'static str>) {
        self.keep
            .call((message.to_string(), slot.to_string(), value));
    }
}

/// Offers the marks of the open chat to everything below the page.
pub fn use_kept(
    ctx: &Ctx,
    chat: Signal<Option<String>>,
    path: Signal<Vec<Message>>,
    finding: Signal<bool>,
) {
    let mut all = use_signal(HashMap::<String, Marks>::new);
    let courses = use_memo(move || outlines(&path.read()));
    use_effect({
        let ctx = ctx.clone();
        move || {
            let id = chat().unwrap_or_default();
            all.set(marks::of_chat(&ctx.db, &ctx.owner_id, &id).unwrap_or_default());
        }
    });
    let keep = use_callback({
        let ctx = ctx.clone();
        move |(message, slot, value): (String, String, Option<&'static str>)| {
            let _ = marks::set(&ctx.db, &ctx.owner_id, &message, &slot, value);
            let mut all = all.write();
            let marks = all.entry(message).or_default();
            match value {
                Some(value) => marks.insert(slot, value.to_string()),
                None => marks.remove(&slot),
            };
        }
    });
    let suggests = use_hook(|| ctx.suggests_next());
    use_context_provider(|| Kept {
        all,
        courses,
        finding,
        suggests,
        keep,
    });
}

/// Brings something into view without moving more than needed.
fn show(id: &str) {
    let id = serde_json::to_string(id).unwrap_or_default();
    let _ = document::eval(&format!("window.aureoShow && window.aureoShow({id})"));
}
