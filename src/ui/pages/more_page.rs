//! "More": every other destination as a card, with search at the bottom.

use dioxus::prelude::*;

use crate::config::{code_strings, strings, terminal_strings};
use crate::state::session::{Nav, Page, Tool};
use crate::state::Ctx;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::{Area, Sign};
use crate::ui::layout::shell::PhoneView;
use crate::ui::layout::tabs::Tabs;

#[component]
pub fn MorePage(
    ctx: Ctx,
    view: Signal<PhoneView>,
    current: Signal<Option<String>>,
    mut page: Nav,
) -> Element {
    let mut start = move |tool: Tool| {
        current.set(None);
        page.tool.set(tool);
        page.set(Page::Chat);
    };
    let pages = [
        (
            terminal_strings::TERMINAL,
            Glyph::Terminal,
            "teal",
            Page::Terminal,
        ),
        (
            crate::git::strings::SOURCE_CONTROL,
            Glyph::Branch,
            "violet",
            Page::Source,
        ),
        (terminal_strings::MARKET, Glyph::Apps, "blue", Page::Market),
        (
            code_strings::CONNECTIONS,
            Glyph::Bolt,
            "amber",
            Page::Connections,
        ),
        (
            strings::MODELS_APIS,
            Glyph::Models,
            "violet",
            Page::Providers,
        ),
        (strings::MEMORY, Glyph::Memory, "amber", Page::Memory),
        (
            crate::config::care_strings::REVIEW,
            Glyph::Bulb,
            "teal",
            Page::Review,
        ),
        (strings::USAGE, Glyph::Usage, "blue", Page::Usage),
        (
            strings::ARCHIVED_CHATS,
            Glyph::Archive,
            "teal",
            Page::Archived,
        ),
        (
            strings::INSTRUCTIONS_CARD,
            Glyph::Edit,
            "amber",
            Page::Instructions,
        ),
    ];
    rsx! {
        main { class: "main",
            header { class: "header more-head",
                button { class: "icon menu-btn", "aria-label": strings::MENU, onclick: move |_| view.set(PhoneView::List), Icon { glyph: Glyph::Menu } }
                div { class: "title", "{strings::MORE}" }
                div { class: "spacer" }
                button { class: "icon", "aria-label": strings::SETTINGS, onclick: move |_| page.set(Page::Settings), Icon { glyph: Glyph::Gear } }
            }
            div { class: "cards",
                button { class: "card", onclick: move |_| start(Tool::Search), span { "{strings::WEB_CARD}" } span { class: "mark teal", Icon { glyph: Glyph::Globe } } }
                for (label, glyph, tint, to) in pages {
                    button { key: "{label}", class: "card", onclick: move |_| page.set(to),
                        span { "{label}" }
                        span { class: "mark {tint}",
                            match to {
                                Page::Terminal => rsx! { Sign { area: Area::Terminal } },
                                Page::Source => rsx! { Sign { area: Area::Source } },
                                _ => rsx! { Icon { glyph } },
                            }
                        }
                    }
                }
            }
            button { class: "more-search", onclick: move |_| page.set(Page::Search), Icon { glyph: Glyph::Search } span { "{strings::SEARCH_PLACEHOLDER}" } }
            Tabs { page }
        }
    }
}
