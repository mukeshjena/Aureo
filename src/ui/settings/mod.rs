//! Settings pages.

pub mod account;
pub mod add_provider;
pub mod prefs;
pub mod provider_models;
pub mod providers_page;
pub mod web_search;

pub use account::{about, data_controls, profile_page};
pub use prefs::{appearance, behaviour, instructions, permissions};

use dioxus::prelude::*;

use crate::config::{pilot_strings as text, strings};
use crate::state::session::{Nav, Page, ProfileStore};
use crate::state::Ctx;
use crate::ui::components::avatar::Avatar;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::page_header::PageHeader;

type Entry = (Glyph, &'static str, Page);

/// The cards of the settings index, below the account row.
const GROUPS: [&[Entry]; 3] = [
    &[
        (Glyph::Models, strings::MODELS_APIS, Page::Providers),
        (Glyph::Globe, web_search::strings::TITLE, Page::WebSearch),
    ],
    &[
        (Glyph::Memory, strings::MEMORY, Page::Memory),
        (Glyph::Edit, strings::INSTRUCTIONS, Page::Instructions),
    ],
    &[
        (Glyph::Sun, strings::APPEARANCE, Page::Appearance),
        (Glyph::Sliders, strings::BEHAVIOUR, Page::Behaviour),
        (Glyph::Shield, text::PERMISSIONS, Page::Permissions),
        (Glyph::Usage, strings::USAGE, Page::Usage),
        (Glyph::Archive, strings::ARCHIVED_CHATS, Page::Archived),
        (Glyph::Database, strings::DATA_CONTROLS, Page::DataControls),
    ],
];

/// Whether an entry makes sense here: only a phone hands out permissions.
fn here(entry: &Entry) -> bool {
    entry.2 != Page::Permissions || cfg!(target_os = "android")
}

/// Entries whose title contains the typed text, ignoring case.
fn matching(query: &str) -> Vec<Entry> {
    let query = query.trim().to_lowercase();
    GROUPS
        .concat()
        .into_iter()
        .filter(here)
        .filter(|(_, title, _)| title.to_lowercase().contains(&query))
        .collect()
}

/// Settings index.
#[component]
pub fn SettingsPage(ctx: Ctx, mut page: Nav, profile: ProfileStore) -> Element {
    let mut query = use_signal(String::new);
    let me = profile.get();
    let name = me.name.clone();
    let groups: Vec<Vec<Entry>> = if query().trim().is_empty() {
        GROUPS
            .iter()
            .map(|g| g.iter().copied().filter(here).collect())
            .collect()
    } else {
        vec![matching(&query())]
    };
    rsx! {
        main { class: "main",
            PageHeader { title: strings::SETTINGS.to_string(), on_back: move |()| page.back(),
                button { class: "icon", "aria-label": strings::ABOUT, onclick: move |_| page.set(Page::About), Icon { glyph: Glyph::Info } }
            }
            div { class: "page", div { class: "column",
                if query().trim().is_empty() {
                    div { class: "card-list",
                        button { class: "item link account-row", onclick: move |_| page.set(Page::Profile),
                            span { class: "face", Avatar { profile: me } }
                            span { class: "grow", "{strings::ACCOUNT}" }
                            span { class: "value", "{name}" }
                            Icon { glyph: Glyph::Chevron }
                        }
                    }
                }
                for (i, group) in groups.into_iter().enumerate() {
                    if group.is_empty() {
                        p { key: "{i}", class: "muted center", "{strings::NO_SETTINGS_MATCH}" }
                    } else {
                        div { key: "{i}", class: "card-list",
                            for (glyph, title, to) in group {
                                button { key: "{title}", class: "item link", onclick: move |_| page.set(to),
                                    Icon { glyph }
                                    span { class: "grow", "{title}" }
                                    Icon { glyph: Glyph::Chevron }
                                }
                            }
                        }
                    }
                }
            } }
            label { class: "settings-search",
                Icon { glyph: Glyph::Search }
                input { r#type: "search", placeholder: strings::SEARCH_SETTINGS, "aria-label": strings::SEARCH_SETTINGS,
                    value: "{query}", oninput: move |e| query.set(e.value()) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::matching;

    #[test]
    fn search_ignores_case() {
        let titles: Vec<&str> = matching(" MEMO ").iter().map(|e| e.1).collect();
        assert_eq!(titles, ["Memory"]);
        assert_eq!(matching("web").len(), 1);
        assert!(matching("zzz").is_empty());
    }
}
