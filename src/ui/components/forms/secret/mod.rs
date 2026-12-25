//! A field for a key or a token: hidden, easy to paste into, and shown on request.

use dioxus::prelude::*;

use crate::config::work_strings as text;
use crate::ui::components::icon::{Glyph, Icon};

/// A popup is placed before it is shown, and until then nothing in it can take the focus.
const FOCUS: &str = "setTimeout(function(){var i=document.querySelector('.pop .secret input');if(i)i.focus({preventScroll:true})},80)";

/// What is pasted often ends with a line break or a space, and none of these keys holds one.
fn clean(typed: &str) -> String {
    typed.chars().filter(|c| !c.is_control()).collect()
}

/// The input and its eye, as one box. Enter in a `form` around it sends that form.
#[component]
pub fn SecretField(
    /// Read out, and shown in the empty field unless there is a `place`.
    label: String,
    #[props(default)] place: String,
    value: Signal<String>,
    /// The id a visible label points at.
    #[props(default)]
    id: String,
    /// Begin here when its popup opens.
    #[props(default)]
    focus: bool,
) -> Element {
    let mut value = value;
    let mut shown = use_signal(|| false);
    let place = if place.is_empty() { &label } else { &place };
    let eye = if shown() {
        text::HIDE_KEY
    } else {
        text::SHOW_KEY
    };
    rsx! {
        div { class: "secret", onmounted: move |_| if focus { let _ = document::eval(FOCUS); },
            input { id: (!id.is_empty()).then_some(id), r#type: if shown() { "text" } else { "password" }, "aria-label": "{label}", placeholder: "{place}",
                autocomplete: "off", autocapitalize: "off", autocorrect: "off", spellcheck: "false",
                value: "{value}", oninput: move |e| value.set(clean(&e.value())) }
            button { class: "secret-eye", r#type: "button", "aria-label": eye, title: eye, "aria-pressed": "{shown()}", onclick: move |_| shown.toggle(),
                Icon { glyph: if shown() { Glyph::EyeOff } else { Glyph::Eye } } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn a_pasted_line_break_is_no_part_of_the_key() {
        assert_eq!(clean("ghp_abc\r\n"), "ghp_abc");
        assert_eq!(clean("Bearer x"), "Bearer x");
    }
}
