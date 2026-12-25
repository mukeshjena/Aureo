//! One topic of a phase: a line with a check box that unfolds to the explanation.

use std::collections::HashMap;

use dioxus::prelude::*;

use super::strings as text;
use crate::learn::roadmap::Topic;
use crate::markdown::render::{Line, Ticks};
use crate::markdown::Markdown;
use crate::ui::components::icon::{Glyph, Icon};

/// Topics the person folded or unfolded, by phase and number. Kept outside of the card, as
/// the card is made anew once the reply is stored.
static FOLDS: GlobalSignal<HashMap<(String, usize), bool>> = Signal::global(HashMap::new);

/// Whether the person folded or unfolded a topic.
pub fn fold(phase: &str, i: usize) -> Option<bool> {
    FOLDS.read().get(&(phase.to_string(), i)).copied()
}

pub fn set_fold(phase: &str, i: usize, open: Option<bool>) {
    let key = (phase.to_string(), i);
    match open {
        Some(open) => FOLDS.write().insert(key, open),
        None => FOLDS.write().remove(&key),
    };
}

/// Without `on_tick` the topic is still being written.
#[component]
pub fn TopicRow(
    id: String,
    topic: Topic,
    done: bool,
    open: bool,
    ticks: Option<Ticks>,
    on_fold: EventHandler<()>,
    on_tick: Option<EventHandler<bool>>,
) -> Element {
    let empty = topic.body.is_empty();
    let class = match (done, open && !empty) {
        (true, true) => "topic done open",
        (true, false) => "topic done",
        (false, true) => "topic open",
        (false, false) => "topic",
    };
    let label = topic.title.replace(['`', '*'], "");
    rsx! {
        div { id, class,
            div { class: "topic-head",
                button { class: "topic-tick", role: "checkbox", "aria-checked": "{done}", "aria-label": "{label}", disabled: on_tick.is_none(),
                    onclick: move |_| if let Some(tick) = on_tick { tick.call(!done) },
                    span { class: if done { "tick-box on" } else { "tick-box" }, Icon { glyph: Glyph::Check } }
                }
                // Beside the button that covers it, so the words can be found and read out.
                div { class: "topic-name", Line { text: topic.title.clone() } }
                if !empty {
                    button { class: "topic-fold", "aria-expanded": "{open}", "aria-label": "{label}", onclick: move |_| on_fold.call(()), Icon { glyph: Glyph::ChevronDown } }
                }
            }
            if open && !empty {
                div { class: "topic-body",
                    Markdown { text: topic.body.clone(), ticks }
                    if let Some(tick) = on_tick {
                        button { class: if done { "topic-done again" } else { "topic-done" }, onclick: move |_| tick.call(!done),
                            if !done { Icon { glyph: Glyph::Check } }
                            if done { "{text::MARK_OPEN}" } else { "{text::MARK_DONE}" }
                        }
                    }
                }
            }
        }
    }
}
