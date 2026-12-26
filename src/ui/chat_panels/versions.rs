//! Version switcher (`‹ 2 / 3 ›`) and the "Regenerate with…" model list.

use std::collections::HashMap;

use dioxus::prelude::*;

use crate::config::{care_strings as text, strings};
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
pub fn VersionSwitch(
    pos: Position,
    disabled: bool,
    on_step: EventHandler<i32>,
    /// Shows them beside each other.
    #[props(default)]
    on_compare: Option<EventHandler<()>>,
) -> Element {
    rsx! {
        div { class: "versions",
            button { class: "icon", "aria-label": strings::PREVIOUS_VERSION, disabled: disabled || pos.index <= 1,
                onclick: move |_| on_step.call(-1), Icon { glyph: Glyph::Back } }
            if let Some(on) = on_compare { button { class: "versions-all", title: text::COMPARE, "aria-label": "{pos.index} / {pos.total}, {text::COMPARE}", onclick: move |_| on.call(()), "{pos.index} / {pos.total}" } }
            else { span { "{pos.index} / {pos.total}" } }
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
    /// Keeps the reply and has another model write one beside it.
    on_compare: EventHandler<()>,
) -> Element {
    rsx! {
        Popup { title: strings::REGENERATE_WITH_TITLE.to_string(), on_close,
            div { class: "drop-list", role: "menu",
                button { class: "drop-row", role: "menuitem", onclick: move |_| on_compare.call(()), Icon { glyph: Glyph::Collapse } span { class: "drop-name", "{text::COMPARE}" } }
                for (id, name, aside) in choices {
                    button { key: "{id}", class: "drop-row", role: "menuitem", onclick: move |_| on_pick.call(id.clone()),
                        span { class: "drop-name", "{name}" if !aside.is_empty() { small { "{aside}" } } }
                    }
                }
            }
        }
    }
}
