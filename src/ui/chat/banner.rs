//! Inline banner offering Compact and New chat from summary.

use dioxus::prelude::*;

use crate::config::strings;

/// Shown when the chat nears its context limit.
#[component]
pub fn Banner(
    full: bool,
    busy: bool,
    on_compact: EventHandler<()>,
    on_new: EventHandler<()>,
) -> Element {
    let text = if busy {
        strings::COMPACTING
    } else if full {
        strings::CONTEXT_FULL
    } else {
        strings::BANNER_NEAR_LIMIT
    };
    rsx! {
        div { class: "banner", role: "status",
            span { "{text}" }
            if !busy {
                span { class: "banner-actions",
                    button { class: "outline", onclick: move |_| on_compact.call(()), "{strings::COMPACT}" }
                    button { class: "outline", onclick: move |_| on_new.call(()), "{strings::NEW_FROM_SUMMARY}" }
                }
            }
        }
    }
}
