//! Switch control.

use dioxus::prelude::*;

/// On/off switch with a visible label row.
#[component]
pub fn Toggle(
    label: String,
    hint: Option<String>,
    value: bool,
    on_change: EventHandler<bool>,
) -> Element {
    rsx! {
        button { class: "toggle-row", r#type: "button", role: "switch", "aria-checked": "{value}", onclick: move |_| on_change.call(!value),
            span { class: "toggle-text",
                span { "{label}" }
                if let Some(h) = hint { span { class: "muted", "{h}" } }
            }
            span { class: if value { "switch on" } else { "switch" }, i {} }
        }
    }
}
