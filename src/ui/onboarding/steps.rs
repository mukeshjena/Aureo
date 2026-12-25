//! The four onboarding slides.

use dioxus::prelude::*;

use super::photo::PhotoEditor;
use crate::config::strings;
use crate::state::session::Profile;
use crate::ui::components::avatar::Avatar;

/// Slide 1.
pub fn welcome() -> Element {
    rsx! {
        section { class: "ob-slide",
            {super::mark()}
            h1 { "{strings::OB_WELCOME_TITLE}" }
            p { class: "muted", "{strings::OB_WELCOME_BODY}" }
        }
    }
}

/// Slide 2: device name and Android ID (shown, never stored in the clear).
pub fn device(name: &str, id: &str) -> Element {
    rsx! {
        section { class: "ob-slide",
            h1 { "{strings::OB_DEVICE_TITLE}" }
            p { class: "muted", "{strings::OB_DEVICE_BODY}" }
            div { class: "card-list ob-card",
                div { class: "item stack", span { class: "muted", "{strings::DEVICE}" } span { "{name}" } }
                div { class: "item stack", span { class: "muted", "{strings::DEVICE_ID}" } span { class: "mono", "{id}" } }
            }
            p { class: "muted small", "{strings::DEVICE_ID_NOTE}" }
        }
    }
}

/// Slide 3: mandatory name, optional cropped photo.
pub fn profile(
    preview: Profile,
    mut name: Signal<String>,
    mut photo: Signal<Option<String>>,
    error: bool,
    on_next: EventHandler<()>,
) -> Element {
    rsx! {
        section { class: "ob-slide scroll",
            h1 { "{strings::OB_NAME_TITLE}" }
            p { class: "muted", "{strings::OB_NAME_BODY}" }
            PhotoEditor { preview: preview.clone(), on_done: move |url| photo.set(Some(url)) }
            if photo().is_some() { button { class: "link-btn", onclick: move |_| photo.set(None), "{strings::REMOVE_PHOTO}" } }
            input { r#type: "text", placeholder: "{strings::NAME_HINT}", maxlength: "40", value: "{name}", oninput: move |e| name.set(e.value()),
                onkeydown: move |e| if e.key() == Key::Enter { on_next.call(()) } }
            if error { p { class: "error-text", "{strings::OB_NAME_REQUIRED}" } }
        }
    }
}

/// Slide 4.
pub fn done(p: &Profile) -> Element {
    rsx! {
        section { class: "ob-slide",
            Avatar { profile: p.clone(), class: "xl" }
            h1 { "{strings::OB_DONE_TITLE}" }
            p { class: "muted", "{strings::OB_DONE_BODY}{p.name.trim()}" }
        }
    }
}
