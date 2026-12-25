//! The buttons over the models of one provider, and what they do.

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::Nav;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::SheetFrame;

/// What the buttons do, in the order they stand in.
const ALL: [(Glyph, &str, &str); 4] = [
    (
        Glyph::Sync,
        strings::REFRESH_LIST,
        strings::REFRESH_LIST_ABOUT,
    ),
    (
        Glyph::Bolt,
        strings::TEST_ENABLED,
        strings::TEST_ENABLED_ABOUT,
    ),
    (Glyph::AllOn, strings::ENABLE_ALL, strings::ENABLE_ALL_ABOUT),
    (
        Glyph::AllOff,
        strings::DISABLE_ALL,
        strings::DISABLE_ALL_ABOUT,
    ),
];

/// A button that is only an icon; a ring turns in it while it is at work.
#[component]
pub fn Tool(
    glyph: Glyph,
    name: &'static str,
    #[props(default)] busy: bool,
    #[props(default)] off: bool,
    on_press: EventHandler<()>,
) -> Element {
    rsx! {
        button { class: "icon", "aria-label": name, title: name, "aria-busy": "{busy}", disabled: busy || off, onclick: move |_| on_press.call(()),
            if busy { i { class: "spin" } } else { Icon { glyph } }
        }
    }
}

#[component]
pub fn ButtonsInfo(page: Nav) -> Element {
    rsx! {
        SheetFrame { page, title: strings::MODEL_BUTTONS.to_string(),
            ul { class: "tools-info",
                for (glyph, name, about) in ALL {
                    li { key: "{name}", Icon { glyph } span { strong { "{name}" } small { class: "muted", "{about}" } } }
                }
            }
            p { class: "muted tools-more", "{strings::STATUS_TAP_HINT}" }
        }
    }
}
