//! Chat header: menu, model switcher, context usage, voice and chat options.

pub mod brought;
pub mod context;
pub mod deck;
pub mod empty;
pub mod find;

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::{Nav, Page, Sheet};
use crate::state::Ctx;
use crate::ui::chat_panels::model_panel::ModelPanel;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::layout::shell::PhoneView;

/// From how much on the header shows how full the chat is.
const NOTED: u32 = 50;

#[component]
pub fn ChatHead(
    ctx: Ctx,
    view: Signal<PhoneView>,
    current: Signal<Option<String>>,
    mut page: Nav,
    has_key: bool,
    model_name: String,
    percent: u32,
    selected: Option<String>,
    on_pick: EventHandler<String>,
    version: Signal<u32>,
) -> Element {
    let mut panel_open = page.popover;
    rsx! {
        header { class: "header",
            button { class: "icon phone-only menu-btn", "aria-label": strings::MENU, onclick: move |_| view.set(PhoneView::List), Icon { glyph: Glyph::Menu } }
            if has_key {
                div { class: "model-wrap",
                    button { class: "model-btn", "aria-expanded": "{panel_open()}", title: "{model_name}", onclick: move |_| panel_open.set(!panel_open()),
                        span { "{model_name}" } Icon { glyph: Glyph::ChevronDown } }
                    if panel_open() {
                        div { class: "backdrop", onclick: move |_| panel_open.set(false) }
                        div { class: "popover", role: "dialog",
                            ModelPanel { ctx: ctx.clone(), selected, on_pick: move |id| on_pick.call(id), version,
                                on_manage: move |_| { panel_open.set(false); page.set(Page::AddProvider); } }
                        }
                    }
                }
            }
            div { class: "grow" }
            // Only worth a place once it begins to matter; the chat options always show it.
            if percent >= NOTED { button { class: "usage-chip", "aria-label": "{strings::CONTEXT_USED}: {percent}%", title: strings::CONTEXT_USED, onclick: move |_| page.sheet.set(Some(Sheet::ChatContext)), "{percent}%" } }
            if has_key {
                div { class: "head-pill",
                    if current().is_none() {
                        button { class: if (page.temporary)() { "icon temp on" } else { "icon temp" }, "aria-label": strings::TEMPORARY_CHAT, "aria-pressed": "{(page.temporary)()}",
                            onclick: move |_| { let on = !(page.temporary)(); page.temporary.set(on); }, Icon { glyph: Glyph::Temporary } }
                    }
                    button { class: "icon", "aria-label": strings::VOICE_MODE, onclick: move |_| page.sheet.set(Some(Sheet::Voice)), Icon { glyph: Glyph::Waveform } }
                    if current().is_some() {
                        button { class: "icon", "aria-label": strings::CHAT_OPTIONS, onclick: move |_| page.sheet.set(Some(Sheet::ChatMenu)), Icon { glyph: Glyph::DotsUp } }
                    }
                }
            }
        }
    }
}
