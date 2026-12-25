//! Edit the local name and photo.

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::{Nav, ProfileStore};
use crate::state::Ctx;
use crate::ui::components::page_header::PageHeader;
use crate::ui::onboarding::PhotoEditor;

/// Profile page.
#[component]
pub fn ProfilePage(ctx: Ctx, mut page: Nav, mut profile: ProfileStore) -> Element {
    let mut name = use_signal(|| profile.get().name);
    let mut photo = use_signal(|| profile.get().photo);
    let mut saved = use_signal(|| false);
    let blank = name().trim().is_empty();
    let preview = crate::state::session::Profile {
        name: name(),
        photo: photo(),
    };
    rsx! {
        main { class: "main",
            PageHeader { title: strings::PROFILE.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column center-col",
                PhotoEditor { preview, on_done: move |url| { photo.set(Some(url)); saved.set(false); } }
                if photo().is_some() { button { class: "link-btn", onclick: move |_| { photo.set(None); saved.set(false); }, "{strings::REMOVE_PHOTO}" } }
                div { class: "section-title self-start", "{strings::NAME_LABEL}" }
                input { r#type: "text", maxlength: "40", placeholder: "{strings::NAME_HINT}", value: "{name}", oninput: move |e| { name.set(e.value()); saved.set(false); } }
                button { class: "primary", disabled: blank, onclick: {
                    let ctx = ctx.clone();
                    move |_| { profile.save(&ctx, &name(), Some(photo())); saved.set(true); }
                }, if saved() { "{strings::SAVED}" } else { "{strings::SAVE}" } }
            } }
        }
    }
}
