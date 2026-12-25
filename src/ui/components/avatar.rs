//! Round avatar: the profile photo, or the first letter of the name.

use dioxus::prelude::*;

use crate::state::session::Profile;
use crate::ui::components::icon::{Glyph, Icon};

/// Avatar for a profile; size comes from the parent's CSS.
#[component]
pub fn Avatar(profile: Profile, #[props(default)] class: String) -> Element {
    rsx! {
        span { class: "avatar {class}", role: "img", "aria-label": "{profile.name}",
            if let Some(src) = profile.photo.clone() {
                img { src: "{src}", alt: "" }
            } else if profile.name.trim().is_empty() {
                Icon { glyph: Glyph::User }
            } else {
                "{profile.initial()}"
            }
        }
    }
}
