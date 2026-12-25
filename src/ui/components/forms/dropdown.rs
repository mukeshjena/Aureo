//! A choice of one out of several, drawn by the app itself.

use dioxus::prelude::*;

use crate::config::strings;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::Popup;

/// More choices than this get a field to search in.
const SEARCH_FROM: usize = 9;

/// One choice: its value, its name, and a quieter word beside it.
pub type Choice = (String, String, String);

#[component]
pub fn Dropdown(
    /// Read out, and shown as the title of the list.
    label: String,
    value: String,
    choices: Vec<Choice>,
    on_pick: EventHandler<String>,
    glyph: Option<Glyph>,
    #[props(default)] class: String,
) -> Element {
    let mut open = use_signal(|| false);
    let mut words = use_signal(String::new);
    let shown = choices
        .iter()
        .find(|c| c.0 == value)
        .map_or_else(|| value.clone(), |c| c.1.clone());
    let many = choices.len() >= SEARCH_FROM;
    let typed = words.read().to_lowercase();
    let list = choices
        .into_iter()
        .filter(|c| typed.is_empty() || c.1.to_lowercase().contains(&typed));
    rsx! {
        button { class: "drop {class}", r#type: "button", "aria-haspopup": "listbox", "aria-expanded": "{open()}", "aria-label": "{label}: {shown}", title: "{shown}",
            onclick: move |_| { words.set(String::new()); open.toggle(); },
            if let Some(glyph) = glyph { Icon { glyph } }
            span { class: "drop-value", "{shown}" }
            Icon { glyph: Glyph::ChevronDown }
        }
        if open() {
            Popup { label: label.clone(), on_close: move |()| open.set(false),
                if many { input { class: "drop-find", r#type: "search", "aria-label": "{strings::SEARCH_CHIP}", placeholder: "{strings::SEARCH_CHIP}", value: "{words}", oninput: move |e| words.set(e.value()) } }
                div { class: "drop-list", role: "listbox", "aria-label": "{label}",
                    for (id, name, aside) in list {
                        {
                            let on = id == value;
                            rsx! {
                                button { key: "{id}", class: if on { "drop-row on" } else { "drop-row" }, r#type: "button", role: "option", "aria-selected": "{on}",
                                    onclick: move |_| { open.set(false); on_pick.call(id.clone()); },
                                    span { class: "drop-name", "{name}" if !aside.is_empty() { small { "{aside}" } } }
                                    if on { Icon { glyph: Glyph::Check } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
