//! Popups. Back, a tap beside them and any action close them.

pub mod attach;
pub mod chat;
mod folder;
pub mod message;
pub mod prompts;
pub mod sources;
pub mod voice;

pub use attach::AttachSheet;
pub use chat::ChatSheets;
pub use message::MessageSheet;
pub use sources::SourcesSheet;
pub use voice::VoiceMode;

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::Nav;
use crate::ui::components::icon::{Glyph, Icon};

/// A panel that opens next to what was pressed. A `title` adds a bar with a close button,
/// `form` suits fields, `wide` is for reading and stands in the middle, `narrow` stands there too
/// and is for a form with several fields.
#[component]
pub fn Popup(
    #[props(default)] title: String,
    #[props(default)] label: String,
    #[props(default)] form: bool,
    #[props(default)] wide: bool,
    #[props(default)] narrow: bool,
    on_close: EventHandler<()>,
    children: Element,
) -> Element {
    use_drop(|| {
        document::eval("window.aureoPopGone && window.aureoPopGone()");
    });
    let name = if label.is_empty() { &title } else { &label };
    let class = match (wide || narrow, form) {
        _ if narrow => "popover pop wide narrow",
        (true, _) => "popover pop wide",
        (_, true) => "popover pop form",
        _ => "popover pop",
    };
    rsx! {
        div { class: if wide || narrow { "pop-scrim dim" } else { "pop-scrim" }, onclick: move |_| on_close.call(()) }
        div { class, role: "dialog", "aria-label": "{name}", tabindex: "-1",
            onmounted: move |_| { document::eval("window.aureoPop && window.aureoPop()"); },
            if !title.is_empty() {
                div { class: "pop-head",
                    strong { "{title}" }
                    button { class: "icon", "aria-label": strings::SHEET_CLOSE, onclick: move |_| on_close.call(()), Icon { glyph: Glyph::Close } }
                }
            }
            {children}
        }
    }
}

/// A popup that belongs to the page's open sheet.
#[component]
pub fn SheetFrame(
    mut page: Nav,
    #[props(default)] title: String,
    #[props(default)] label: String,
    #[props(default)] form: bool,
    #[props(default)] wide: bool,
    #[props(default)] narrow: bool,
    children: Element,
) -> Element {
    rsx! {
        Popup { title, label, form, wide, narrow, on_close: move |_| page.sheet.set(None), {children} }
    }
}

/// A panel that slides in from the right, for everything that has more than a few choices; on a
/// phone it is as wide as the screen, like the sidebar on the left.
/// A tap beside it, a swipe to the right and Back close it.
#[component]
pub fn SideFrame(mut page: Nav, title: String, children: Element) -> Element {
    rsx! {
        div { class: "side-scrim", onclick: move |_| page.sheet.set(None) }
        aside { class: "side-right", role: "dialog", "aria-label": "{title}", tabindex: "-1",
            header { class: "side-right-head",
                button { class: "icon page-back", "aria-label": strings::BACK, onclick: move |_| page.sheet.set(None), Icon { glyph: Glyph::ArrowLeft } }
                strong { "{title}" }
                button { class: "icon side-shut", "aria-label": strings::SHEET_CLOSE, onclick: move |_| page.sheet.set(None), Icon { glyph: Glyph::Close } }
            }
            div { class: "side-right-body", {children} }
        }
    }
}

/// A part of such a panel that folds.
#[component]
pub fn Group(title: String, glyph: Glyph, start_open: bool, children: Element) -> Element {
    let mut open = use_signal(|| start_open);
    rsx! {
        section { class: "side-group",
            button { class: "side-group-head", "aria-expanded": "{open()}", onclick: move |_| open.toggle(), Icon { glyph } span { "{title}" } span { class: "fold", Icon { glyph: Glyph::ChevronDown } } }
            if open() { div { class: "side-group-body", {children} } }
        }
    }
}

/// One tappable row in a popup.
pub fn action(glyph: Glyph, label: &str, on: impl FnMut(MouseEvent) + 'static) -> Element {
    rsx! {
        button { class: "sheet-row", onclick: on, Icon { glyph } span { "{label}" } }
    }
}
