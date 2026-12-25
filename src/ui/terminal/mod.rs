//! The Terminal: sessions side by side, among them commands the agent left running, the set-up
//! on a phone.

pub mod keys;
pub mod setup;
pub mod side;
mod view;

use dioxus::prelude::*;

use crate::config::{strings, terminal_strings as text};
use crate::state::session::{Nav, Page, Sheet};
use crate::state::Ctx;
use crate::terminal::machine::{self, What};
use crate::terminal::session::{self, Row};
use crate::terminal::setup::State;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::layout::shell::PhoneView;
use crate::ui::source::work::use_shared_sign_in;
use keys::KeyRow;
use setup::{use_set_up, SetUpCard};
use side::SessionPopup;
use view::TermView;

/// The sessions as they are, kept up to date.
pub fn use_sessions() -> Signal<Vec<Row>> {
    let mut rows = use_signal(session::rows);
    use_future(move || async move {
        let mut changes = session::changes();
        loop {
            let now = session::rows();
            if *rows.peek() != now {
                rows.set(now);
            }
            if changes.changed().await.is_err() {
                break;
            }
        }
    });
    rows
}

/// Opens a shell and shows it.
pub fn new_shell(mut page: Nav, dir: &std::path::Path, title: &str, project: Option<&str>) {
    match session::open(dir, title, project, What::Shell) {
        Ok(s) => page.terminal.set(Some(s.id)),
        Err(e) => crate::ui::toast(&e),
    }
}

/// Types `line` into the open shell, or a new one, and leaves pressing Enter to the person.
pub fn type_line(mut page: Nav, line: &str) {
    if !machine::ready() {
        return;
    }
    let rows = session::rows();
    let shell = |r: &&Row| r.typed && r.alive;
    let open = rows
        .iter()
        .filter(shell)
        .find(|r| Some(r.id) == *page.terminal.peek())
        .or(rows.iter().rfind(shell));
    match open {
        Some(r) => page.terminal.set(Some(r.id)),
        None => new_shell(page, &machine::home(), text::SHELL, None),
    }
    if let Some(s) = page.terminal.peek().and_then(session::get) {
        s.write(line.as_bytes());
    }
}

/// Says that the phone's files are out of reach, until they are not.
#[component]
fn FilesLine() -> Element {
    let mut sees = use_signal(machine::sees_files);
    let mut gone = use_signal(|| false);
    use_future(move || async move {
        while !*sees.peek() {
            tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
            if machine::sees_files() {
                sees.set(true);
                crate::ui::toast(text::FILES_ON);
            }
        }
    });
    if sees() || gone() {
        return rsx! {};
    }
    rsx! {
        div { class: "term-over", role: "status",
            span { class: "grow", "{text::NO_FILES}" }
            button { class: "outline", onclick: move |_| { crate::platform::files_access(); }, "{text::ALLOW}" }
            button { class: "icon", "aria-label": text::CLOSE, onclick: move |_| gone.set(true), Icon { glyph: Glyph::Close } }
        }
    }
}

#[component]
pub fn TerminalPage(ctx: Ctx, view: Signal<PhoneView>, mut page: Nav) -> Element {
    let set_up = use_set_up();
    // A sign-in made in the app is known here, and one made here is known to the app.
    use_shared_sign_in(&ctx);
    let rows = use_sessions();
    let mut at = page.terminal;
    let ready = use_memo(move || set_up() == State::Ready);
    // There is always something to type into: the first visit opens a shell.
    use_effect(move || {
        if !ready() {
            return;
        }
        let list = rows.read();
        let known = at().is_some_and(|id| list.iter().any(|r| r.id == id));
        if known {
            return;
        }
        match list.last() {
            Some(r) => at.set(Some(r.id)),
            None => new_shell(page, &machine::home(), text::SHELL, None),
        }
    });
    let shown = at();
    let current = rows.read().iter().find(|r| Some(r.id) == shown).cloned();
    let several = rows.read().len() > 1;
    let number = rows.read().iter().position(|r| Some(r.id) == shown);
    let number = number.filter(|_| several).map(|i| i + 1);
    rsx! {
        main { class: "main term-main",
            header { class: "term-head",
                if ready() {
                    button { class: "icon phone-only menu-btn", "aria-label": text::OPEN_SHELLS, title: text::OPEN_SHELLS,
                        onclick: move |_| { document::eval("document.activeElement?.blur()"); view.set(PhoneView::List); },
                        Icon { glyph: Glyph::Menu } }
                    div { class: "term-title",
                        if let Some(row) = &current {
                            {
                                let id = row.id;
                                rsx! {
                                    button { title: text::OPTIONS, onclick: move |_| page.sheet.set(Some(Sheet::Shell(id))),
                                        if let Some(n) = number { b { "{n}" } }
                                        span { "{row.name}" }
                                        Icon { glyph: Glyph::ChevronDown }
                                    }
                                }
                            }
                        }
                    }
                    if cfg!(target_os = "android") || cfg!(debug_assertions) {
                        button { class: "icon", "aria-label": text::MARKET, title: text::MARKET, onclick: move |_| page.set(Page::Market), Icon { glyph: Glyph::Apps } }
                    }
                } else {
                    button { class: "icon", "aria-label": strings::BACK, onclick: move |_| page.back(), Icon { glyph: Glyph::ArrowLeft } }
                    div { class: "title", "{text::TERMINAL}" }
                }
            }
            if ready() {
                FilesLine {}
                if let Some(row) = current {
                    TermView { key: "{row.id}", ctx: ctx.clone(), page, row }
                } else {
                    div { class: "term-box" }
                }
                KeyRow {}
            } else {
                div { class: "page", div { class: "column", SetUpCard { set_up } } }
            }
            if let Some(Sheet::Shell(id)) = (page.sheet)() { SessionPopup { key: "{id}", view, page, id } }
        }
    }
}
