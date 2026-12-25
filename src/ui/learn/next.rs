//! The messages a reply suggests to send next, one tap each, or to change first.

use dioxus::prelude::*;

use super::strings as text;
use crate::ui::components::icon::{Glyph, Icon};

#[component]
pub fn NextMessages(
    list: Vec<String>,
    on_say: EventHandler<String>,
    /// Puts the words into the message box instead.
    on_edit: EventHandler<String>,
) -> Element {
    // A second tap must not send a second message.
    let mut sent = use_signal(|| false);
    if list.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "next-says", role: "group", "aria-label": text::NEXT,
            for (i, words) in list.into_iter().enumerate() {
                div { key: "{i}", class: "next-say", style: "--i: {i}",
                    button { class: "next-go", disabled: sent(),
                        onclick: {
                            let words = words.clone();
                            move |_| if !sent() { sent.set(true); on_say.call(words.clone()); }
                        },
                        "{words}"
                    }
                    button { class: "icon next-edit", disabled: sent(), "aria-label": "{text::NEXT_EDIT}: {words}", title: text::NEXT_EDIT,
                        onclick: move |_| on_edit.call(words.clone()),
                        Icon { glyph: Glyph::Edit }
                    }
                }
            }
        }
    }
}
