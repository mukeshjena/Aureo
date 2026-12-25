//! Shown in place of the chat until a model with a key is there.

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::{Nav, Page};
use crate::ui::components::logo::Logo;

/// Says that a provider is needed, and leads to the page that adds one.
#[component]
pub fn KeyBox(mut page: Nav) -> Element {
    rsx! {
        div { class: "empty",
            Logo {}
            div { class: "keybox",
                h2 { "{strings::NO_KEY_TITLE}" }
                p { class: "muted", "{strings::NO_KEY_BODY}" }
                button { class: "primary", onclick: move |_| page.set(Page::AddProvider), "{strings::ADD_PROVIDER}" }
                p { class: "muted", "{strings::KEY_NOTE}" }
            }
        }
    }
}
