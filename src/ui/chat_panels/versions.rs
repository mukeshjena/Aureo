//! Version switcher (`‹ 2 / 3 ›`) and the "Regenerate with…" model list.

use std::collections::HashMap;

use dioxus::prelude::*;

use crate::config::strings;
use crate::services::versions::Position;
use crate::ui::components::forms::dropdown::Choice;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::Popup;

/// What the message list needs to draw version controls.
#[derive(Clone, PartialEq, Default)]
pub struct VersionInfo {
    /// Position of each message that has siblings.
    pub positions: HashMap<String, Position>,
    /// Enabled models offered by "Regenerate with…" .
    pub choices: Vec<Choice>,
}

/// Small `‹ 2 / 3 ›` control; `on_step` receives -1 or 1.
#[component]
pub fn VersionSwitch(pos: Position, disabled: bool, on_step: EventHandler<i32>) -> Element {
    rsx! {
        div { class: "versions",
            button { class: "icon", "aria-label": strings::PREVIOUS_VERSION, disabled: disabled || pos.index <= 1,
                onclick: move |_| on_step.call(-1), Icon { glyph: Glyph::Back } }
            span { "{pos.index} / {pos.total}" }
            button { class: "icon", "aria-label": strings::NEXT_VERSION, disabled: disabled || pos.index >= pos.total,
                onclick: move |_| on_step.call(1), Icon { glyph: Glyph::Chevron } }
        }
    }
}

/// The enabled models, to write the reply again with another one.
#[component]
pub fn RegenWith(
    choices: Vec<Choice>,
    on_pick: EventHandler<String>,
    on_close: EventHandler<()>,
) -> Element {
    rsx! {
        Popup { title: strings::REGENERATE_WITH_TITLE.to_string(), on_close,
            div { class: "drop-list", role: "menu",
                for (id, name, aside) in choices {
                    button { key: "{id}", class: "drop-row", role: "menuitem", onclick: move |_| on_pick.call(id.clone()),
                        span { class: "drop-name", "{name}" if !aside.is_empty() { small { "{aside}" } } }
                    }
                }
            }
        }
    }
}
