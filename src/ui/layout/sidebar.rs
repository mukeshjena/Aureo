//! Sidebar: destinations and chats, with "New", search and settings floating over the list.
//! While the chats scroll up, the destinations glide into one row of icons at the top
//! (see assets/sidebar.js).

use dioxus::prelude::*;

use super::chat_list::ChatList;
use super::shell::PhoneView;
use crate::config::{code_strings, pilot_strings, strings, terminal_strings};
use crate::state::session::{Nav, Page};
use crate::state::Ctx;
use crate::ui::code::explorer::ProjectSide;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::{Area, Sign};
use crate::ui::terminal::side::TerminalSide;

/// Chat list and primary navigation.
#[component]
pub fn Sidebar(
    ctx: Ctx,
    view: Signal<PhoneView>,
    current: Signal<Option<String>>,
    reload: Signal<u32>,
    mut page: Nav,
) -> Element {
    // Going to the chat from here always means a new one.
    let mut go = move |p: Page| {
        if p == Page::Chat {
            current.set(None);
        }
        page.set(p);
        view.set(PhoneView::Chat);
    };
    let here = page.get();
    // Inside a project the sidebar belongs to it.
    let inside = (page.project)().filter(|_| matches!(here, Page::Code | Page::Source));
    // In the terminal it belongs to the sessions, once there are any.
    let shells = here == Page::Terminal && (page.terminal)().is_some();
    let places = [
        (Area::Chat, strings::HOME, Page::Chat),
        (Area::Pilot, pilot_strings::PILOT, Page::Pilot),
        (Area::Code, code_strings::CODE, Page::Code),
        (
            Area::Source,
            crate::git::strings::SOURCE_CONTROL,
            Page::Source,
        ),
        (Area::Terminal, terminal_strings::TERMINAL, Page::Terminal),
        (Area::More, strings::MORE, Page::More),
    ];
    let at = move |p: Page| match p {
        Page::Chat => here == p && current().is_none(),
        Page::Code => matches!(here, Page::Code | Page::Projects),
        p => here == p,
    };
    rsx! {
        nav { class: "sidebar", "aria-label": "Chats",
            if let Some(id) = inside {
                ProjectSide { key: "{id}", ctx: ctx.clone(), view, page, id }
            } else if shells {
                TerminalSide { view, page }
            } else {
            div { class: "side-scroll side-home",
                div { class: "side-pin",
                    div { class: "side-head" }
                    div { class: "side-nav",
                        for (i, (area, label, to)) in places.into_iter().enumerate() {
                            button { key: "{label}", class: "side-go", style: "--i: {i}", title: label, "aria-current": at(to).then_some("page"),
                                onclick: move |_| go(to),
                                span { class: "side-ico", Sign { area } }
                                span { class: "side-word", "{label}" }
                            }
                        }
                    }
                }
                div { class: "side-room" }
                ChatList { ctx: ctx.clone(), view, current, reload, page }
            }
            button { class: "new-fab", "aria-label": strings::NEW_CHAT_ICON, onclick: move |_| go(Page::Chat),
                Icon { glyph: Glyph::Compose } span { "{strings::NEW_SHORT}" } }
            div { class: "side-tools",
                button { class: "icon", "aria-label": strings::SEARCH_PLACEHOLDER, onclick: move |_| go(Page::Search), Icon { glyph: Glyph::Search } }
                button { class: "icon", "aria-label": strings::SETTINGS, onclick: move |_| go(Page::Settings), Icon { glyph: Glyph::Gear } }
            }
            }
        }
    }
}
