//! Header for full pages: back button, title and an optional action.

use dioxus::prelude::*;

use super::icon::{Glyph, Icon};
use crate::config::strings;

/// Page title bar with a Back button; `children` sits on the right.
#[component]
pub fn PageHeader(title: String, on_back: EventHandler<()>, children: Element) -> Element {
    rsx! {
        header { class: "header page-head",
            button { class: "icon", "aria-label": strings::BACK, onclick: move |_| on_back.call(()), Icon { glyph: Glyph::ArrowLeft } }
            div { class: "title", "{title}" }
            div { class: "spacer", {children} }
        }
    }
}
