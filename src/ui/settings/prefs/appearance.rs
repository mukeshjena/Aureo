//! Appearance: theme and accent colour.

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::page_header::PageHeader;

pub const KEY_THEME: &str = "ui.theme";
pub const KEY_ACCENT: &str = "ui.accent";

/// (stored value, label)
const THEMES: [(&str, &str); 3] = [
    ("system", strings::THEME_SYSTEM),
    ("light", strings::THEME_LIGHT),
    ("dark", strings::THEME_DARK),
];
/// (stored value, label, colour)
pub const ACCENTS: [(&str, &str, &str); 5] = [
    ("blue", "Blue", "#3b82f6"),
    ("violet", "Violet", "#6a5cff"),
    ("green", "Green", "#16a34a"),
    ("orange", "Orange", "#ea6a12"),
    ("pink", "Pink", "#e0357f"),
];

/// Colour for a stored accent name.
pub fn accent_color(name: &str) -> &'static str {
    ACCENTS
        .iter()
        .find(|a| a.0 == name)
        .map_or(ACCENTS[0].2, |a| a.2)
}

/// Appearance page.
#[component]
pub fn AppearancePage(
    ctx: Ctx,
    mut page: Nav,
    theme: Signal<String>,
    accent: Signal<String>,
) -> Element {
    rsx! {
        main { class: "main",
            PageHeader { title: strings::APPEARANCE.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column",
                div { class: "section-title", "{strings::THEME_LABEL}" }
                div { class: "segmented big", role: "radiogroup",
                    for (value, label) in THEMES {
                        {
                            let ctx = ctx.clone();
                            rsx! {
                                button { key: "{value}", class: if theme() == value { "seg on" } else { "seg" }, role: "radio", "aria-checked": "{theme() == value}",
                                    onclick: move |_| { theme.set(value.to_string()); let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_THEME, value); },
                                    "{label}" }
                            }
                        }
                    }
                }
                div { class: "section-title", "{strings::ACCENT_LABEL}" }
                div { class: "card-list swatches",
                    for (value, label, color) in ACCENTS {
                        {
                            let ctx = ctx.clone();
                            rsx! {
                                button { key: "{value}", class: "item", role: "radio", "aria-checked": "{accent() == value}",
                                    onclick: move |_| { accent.set(value.to_string()); let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_ACCENT, value); },
                                    span { class: "dot", style: "background: {color}" }
                                    span { class: "grow", span { "{label}" } }
                                    if accent() == value { span { class: "tick", Icon { glyph: Glyph::Check } } }
                                }
                            }
                        }
                    }
                }
            } }
        }
    }
}
