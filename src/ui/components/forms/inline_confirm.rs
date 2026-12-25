//! Two-step destructive action that confirms in place (no dialog).

use dioxus::prelude::*;

use crate::config::strings;
use crate::ui::components::icon::{Glyph, Icon};

/// Shows an action button; after one tap it asks for confirmation inline.
#[component]
pub fn InlineConfirm(label: String, on_confirm: EventHandler<()>) -> Element {
    let mut armed = use_signal(|| false);
    rsx! {
        if armed() {
            span { class: "confirm",
                button { class: "danger", onclick: move |_| { armed.set(false); on_confirm.call(()); }, "{label}" }
                button { onclick: move |_| armed.set(false), "{strings::CANCEL}" }
            }
        } else {
            button { class: "icon", "aria-label": "{label}", onclick: move |_| armed.set(true), Icon { glyph: Glyph::Trash } }
        }
    }
}
