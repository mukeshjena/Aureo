//! Quiet "Thinking" line with streamed reasoning, collapsing to "Thought for N s".

pub mod looked;
pub mod ran;
pub mod worked;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use dioxus::prelude::*;

use crate::config::strings;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::Mark;

/// `streaming` is true for the live reply; `answering` once answer text has started
/// (or the reply is stored). Renders nothing when there is no reasoning text.
#[component]
pub fn Thinking(text: String, streaming: bool, answering: bool) -> Element {
    let started = use_hook(Instant::now);
    let frozen = use_hook(|| Rc::new(Cell::new(None::<u64>)));
    let mut manual = use_signal(|| None::<bool>);
    if text.is_empty() {
        return rsx! {};
    }
    if streaming && answering && frozen.get().is_none() {
        frozen.set(Some(started.elapsed().as_secs().max(1)));
    }
    let thinking_now = streaming && !answering;
    let open = manual().unwrap_or(thinking_now);
    let label = match (thinking_now, frozen.get()) {
        (true, _) => strings::THINKING.to_string(),
        (false, Some(n)) => format!("{} {n}{}", strings::THOUGHT_FOR, strings::SECONDS_SUFFIX),
        (false, None) => strings::THOUGHTS.to_string(),
    };
    let cls = if thinking_now {
        "think-line live"
    } else {
        "think-line"
    };
    rsx! {
        div { class: if open { "think open" } else { "think" },
            button { class: cls, "aria-expanded": "{open}",
                onclick: move |_| manual.set(Some(!open)),
                Mark { live: thinking_now }
                span { class: "think-label", "{label}" }
                Icon { glyph: Glyph::ChevronDown }
            }
            if open { div { class: "think-body", div { class: "think-text", "{text}" } } }
        }
    }
}
