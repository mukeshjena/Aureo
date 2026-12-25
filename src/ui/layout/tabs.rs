//! The bottom bar on phones: Chat, Code and Pilot.

use dioxus::prelude::*;

use crate::config::{code_strings, pilot_strings, strings};
use crate::state::session::{Nav, Page};
use crate::ui::components::logo::{Area, Move, MovingSign, Sign};

/// `on_home` runs when Home is tapped while the chat is already showing.
#[component]
pub fn Tabs(mut page: Nav, on_home: Option<EventHandler<()>>) -> Element {
    let at = page.get();
    let class = move |p: Page| if at == p { "tab on" } else { "tab" };
    rsx! {
        div { class: "tabs", role: "tablist",
            button { class: class(Page::Chat), role: "tab", "aria-label": strings::HOME,
                onclick: move |_| if at != Page::Chat { page.set(Page::Chat) } else if let Some(h) = on_home { h.call(()) },
                TabSign { area: Area::Chat, on: at == Page::Chat } TabName { name: strings::HOME } }
            button { class: class(Page::Code), role: "tab", "aria-label": code_strings::CODE,
                onclick: move |_| page.set(Page::Code), TabSign { area: Area::Code, on: at == Page::Code } TabName { name: code_strings::CODE } }
            button { class: class(Page::Pilot), role: "tab", "aria-label": pilot_strings::PILOT,
                onclick: move |_| page.set(Page::Pilot), TabSign { area: Area::Pilot, on: at == Page::Pilot } TabName { name: pilot_strings::PILOT } }
        }
    }
}

/// The sign of a tab. That of the open one is drawn as it opens.
#[component]
fn TabSign(area: Area, on: bool) -> Element {
    rsx! {
        if on {
            MovingSign { area, how: Move::Draw }
        } else {
            Sign { area }
        }
    }
}

/// The name of a tab, over it while it is held down. Screen readers have it from the button.
#[component]
fn TabName(name: &'static str) -> Element {
    rsx! { span { class: "tab-name", "aria-hidden": "true", "{name}" } }
}
