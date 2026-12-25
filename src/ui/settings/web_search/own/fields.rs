//! Small parts of the form: a field with its name over it, and a choice of two.

use dioxus::prelude::*;

/// One line of text. `hint` stands below it.
#[component]
pub fn Line(
    label: &'static str,
    id: &'static str,
    #[props(default)] place: &'static str,
    #[props(default)] hint: &'static str,
    #[props(default)] mono: bool,
    #[props(default)] tall: bool,
    value: String,
    on_text: EventHandler<String>,
) -> Element {
    let class = if mono { "mono-field" } else { "" };
    let told = (!hint.is_empty()).then(|| format!("{id}-hint"));
    rsx! {
        div { class: "form-line",
            label { r#for: id, "{label}" }
            if tall {
                textarea { id, class, rows: "3", placeholder: place, autocapitalize: "off", autocorrect: "off", spellcheck: "false", "aria-describedby": told.clone(), value: "{value}", oninput: move |e| on_text.call(e.value()) }
            } else {
                input { id, class, r#type: "text", placeholder: place, autocomplete: "off", autocapitalize: "off", autocorrect: "off", spellcheck: "false", "aria-describedby": told.clone(), value: "{value}", oninput: move |e| on_text.call(e.value()) }
            }
            if !hint.is_empty() { small { id: told, "{hint}" } }
        }
    }
}

/// Buttons of which one is pressed.
#[component]
pub fn OneOf(
    label: &'static str,
    names: Vec<&'static str>,
    picked: usize,
    on_pick: EventHandler<usize>,
) -> Element {
    rsx! {
        div { class: "form-line",
            span { class: "form-name", "{label}" }
            div { class: "form-seg", role: "group", "aria-label": label,
                for (n, name) in names.into_iter().enumerate() {
                    button { key: "{name}", r#type: "button", "aria-pressed": "{n == picked}", onclick: move |_| on_pick.call(n), "{name}" }
                }
            }
        }
    }
}
