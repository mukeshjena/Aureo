//! How full the model's memory is with this chat, and the way back after a rewind.

use dioxus::prelude::*;

use crate::config::{strings, work_strings as text};
use crate::domain::{Message, MessageKind};
use crate::services::context::Budget;
use crate::services::metrics::estimate_tokens;
use crate::state::session::Nav;
use crate::ui::components::feedback::context::ContextGauge;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::SheetFrame;

/// What the memory holds, by who wrote it.
fn parts(path: &[Message], b: &Budget) -> Vec<(String, u64)> {
    let of = |kind: MessageKind| {
        let mine = path.iter().filter(|m| m.kind == kind);
        mine.map(|m| u64::from(estimate_tokens(&m.content, b.chars_per_token)))
            .sum()
    };
    vec![
        (text::CONTEXT_YOU.to_string(), of(MessageKind::User)),
        (text::CONTEXT_MODEL.to_string(), of(MessageKind::Assistant)),
    ]
}

#[component]
pub fn ChatContext(
    page: Nav,
    path: Vec<Message>,
    budget: Budget,
    busy: bool,
    on_compact: EventHandler<()>,
    on_new: EventHandler<()>,
) -> Element {
    let mut nav = page;
    let few = path.len() < 4;
    rsx! {
        SheetFrame { page, title: text::CONTEXT.to_string(), form: true,
            ContextGauge { parts: parts(&path, &budget), window: u64::from(budget.history_tokens()),
                button { class: "outline wide", disabled: busy || few, onclick: move |_| { nav.sheet.set(None); on_compact.call(()); }, "{text::CONDENSE_NOW}" }
                button { class: "outline wide", disabled: busy || few, onclick: move |_| { nav.sheet.set(None); on_new.call(()); }, "{strings::NEW_FROM_SUMMARY}" }
            }
        }
    }
}

/// Shown after going back in a chat: what came later is kept, and one tap away.
#[component]
pub fn Rewound(on_back: EventHandler<()>) -> Element {
    rsx! {
        div { class: "rewound", role: "status",
            Icon { glyph: Glyph::RotateLeft }
            span { "{text::LATER_HIDDEN}" }
            button { class: "link-btn", onclick: move |_| on_back.call(()), "{text::REWOUND_BACK}" }
        }
    }
}
