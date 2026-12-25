//! The sidebar while the terminal is open: its sessions, a button for a new one, and the way to the
//! other places. Also what can be done with one session.

use dioxus::prelude::*;

use crate::config::{code_strings, strings, terminal_strings as text};
use crate::git::strings as git_text;
use crate::markdown::code_block::copy_to_clipboard;
use crate::state::session::{Nav, Page, Sheet};
use crate::terminal::machine;
use crate::terminal::session;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::{Area, Sign};
use crate::ui::layout::shell::PhoneView;
use crate::ui::sheets::{action, SheetFrame};

/// All sessions with their numbers. A tap shows one; the button at its end opens its options.
#[component]
pub fn TerminalSide(view: Signal<PhoneView>, mut page: Nav) -> Element {
    let rows = super::use_sessions();
    let shown = (page.terminal)();
    let mut go = move |p: Page| {
        page.set(p);
        view.set(PhoneView::Chat);
    };
    let places = [
        (Area::Chat, strings::HOME, Page::Chat),
        (Area::Code, code_strings::CODE, Page::Code),
        (Area::Source, git_text::SOURCE_CONTROL, Page::Source),
        (Area::More, strings::MORE, Page::More),
    ];
    rsx! {
        div { class: "side-scroll project-side",
            div { class: "side-row",
                for (area, name, to) in places {
                    button { key: "{name}", class: "icon", "aria-label": name, title: name, onclick: move |_| go(to), Sign { area } }
                }
            }
            button { class: "side-back", onclick: move |_| { view.set(PhoneView::Chat); page.back(); }, Icon { glyph: Glyph::Back } "{strings::BACK}" }
            div { class: "side-part", span { "{text::OPEN_SHELLS}" } }
            div { class: "shells",
                for (i, r) in rows.read().iter().cloned().enumerate() {
                    {
                        let (id, on) = (r.id, Some(r.id) == shown);
                        rsx! {
                            div { key: "{id}", class: if on { "shell-row on" } else { "shell-row" },
                                button { class: "shell-main", "aria-current": on.then_some("true"), title: "{r.name}",
                                    onclick: move |_| { page.terminal.set(Some(id)); view.set(PhoneView::Chat); },
                                    i { class: if r.alive { "live" } }
                                    b { "{i + 1}" }
                                    span { "{r.name}" }
                                    if !r.alive { small { "{text::ENDED}" } }
                                }
                                button { class: "icon", "aria-label": "{text::OPTIONS}: {r.name}", title: text::OPTIONS, onclick: move |_| page.sheet.set(Some(Sheet::Shell(id))), Icon { glyph: Glyph::DotsUp } }
                            }
                        }
                    }
                }
            }
        }
        button { class: "new-fab", onclick: move |_| { super::new_shell(page, &machine::home(), text::SHELL, None); view.set(PhoneView::Chat); },
            Icon { glyph: Glyph::Plus } span { "{text::NEW_SHELL}" } }
    }
}

#[component]
pub fn SessionPopup(view: Signal<PhoneView>, mut page: Nav, id: u64) -> Element {
    let row = session::rows().into_iter().find(|r| r.id == id);
    let mut name = use_signal(|| row.map(|r| r.name).unwrap_or_default());
    let mut keep = move || {
        session::rename(id, &name.peek());
        page.sheet.set(None);
    };
    let others = session::rows().len() > 1;
    rsx! {
        SheetFrame { page, label: text::SESSION.to_string(),
            div { class: "rename-row",
                input { "aria-label": text::NAME, value: "{name}", maxlength: "40", oninput: move |e| name.set(e.value()), onkeydown: move |e| if e.key() == Key::Enter { keep() } }
                button { class: "solid", onclick: move |_| keep(), "{text::SAVE}" }
            }
            // Only the shown one is drawn, so only its words can be copied.
            if (page.terminal)() == Some(id) { {action(Glyph::Copy, text::COPY_ALL, move |_| { spawn(async move {
                let words = document::eval("return window.aureoTerm && window.aureoTerm.now() ? window.aureoTerm.now().text() : ''").await;
                copy_to_clipboard(words.ok().as_ref().and_then(|v| v.as_str()).unwrap_or_default());
                crate::ui::copied();
                page.sheet.set(None);
            }); })} }
            if others {
                {action(Glyph::Erase, text::CLOSE_OTHERS, move |_| {
                    session::rows().into_iter().filter(|r| r.id != id).for_each(|r| session::close(r.id));
                    page.sheet.set(None);
                })}
            }
            {action(Glyph::Close, text::CLOSE, move |_| {
                page.sheet.set(None);
                if !others { page.terminal.set(None); }
                session::close(id);
                if !others {
                    view.set(PhoneView::Chat);
                    page.back();
                }
            })}
        }
    }
}
