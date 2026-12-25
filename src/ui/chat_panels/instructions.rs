//! In-flow editor for the per-chat instructions override.

use dioxus::prelude::*;

use crate::config::strings;
use crate::domain::Chat;
use crate::state::Ctx;
use crate::storage::repos::chats;

/// Edits the optional instructions sent in addition to the global ones. A blank text clears it.
#[component]
pub fn ChatInstructions(ctx: Ctx, chat: Chat, on_saved: EventHandler<Option<String>>) -> Element {
    let mut text = use_signal(|| chat.instructions.clone().unwrap_or_default());
    let mut saved = use_signal(|| false);
    let chat_id = chat.id.clone();
    rsx! {
        div { class: "chat-instructions",
            p { class: "muted", "{strings::CHAT_INSTRUCTIONS_HINT}" }
            textarea { rows: "5", value: "{text}", placeholder: strings::INSTRUCTIONS_EXAMPLE, "aria-label": strings::CHAT_INSTRUCTIONS,
                oninput: move |e| { text.set(e.value()); saved.set(false); } }
            button { class: "primary",
                onclick: move |_| {
                    let trimmed = text.read().trim().to_string();
                    let value = (!trimmed.is_empty()).then_some(trimmed);
                    let _ = chats::set_instructions(&ctx.db, &ctx.owner_id, &chat_id, value.as_deref());
                    saved.set(true);
                    on_saved.call(value);
                },
                if saved() { "{strings::SAVED}" } else { "{strings::SAVE}" } }
        }
    }
}
