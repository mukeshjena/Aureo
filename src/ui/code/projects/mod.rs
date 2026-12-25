//! Where coding starts: a message box that needs no project, the ways to a new one, and the
//! projects used last. The others are a page further.

mod browser;
pub mod create;
mod opening;
mod row;
pub mod shelf;

use std::path::PathBuf;

use dioxus::prelude::*;

use crate::agent::run;
use crate::config::{code_strings as text, strings, terminal_strings, work_strings as words};
use crate::state::session::{drafts, Nav, Page, Sheet};
use crate::state::Ctx;
use crate::ui::chat::dictation::Dictation;
use crate::ui::code::sheets::talks::start_new;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::layout::shell::PhoneView;
use crate::ui::layout::tabs::Tabs;
use crate::ui::source::clone::ClonePopup;
use browser::Browser;
use create::workspace;
use opening::{use_opening, Wish};
use shelf::card::{Card, LatestTalk};
use shelf::{use_shelf, Hello, Popups};

/// Projects shown here; the page with all of them has the rest.
const NEWEST: usize = 2;
/// Where the words of the message box are kept.
const DRAFT: &str = "code-start";

fn name_of(dir: &std::path::Path) -> String {
    let name = dir.file_name().map(|f| f.to_string_lossy().into_owned());
    name.unwrap_or_else(|| dir.to_string_lossy().into_owned())
}

/// Starts working at once, in the folder for everything without a project.
#[component]
fn StartBox(ctx: Ctx, page: Nav) -> Element {
    let mut nav = page;
    let mut draft = use_signal(|| drafts::get(DRAFT));
    let mut recording = use_signal(|| false);
    use_effect(move || drafts::set(DRAFT, &draft.read()));
    let send = use_callback(move |()| {
        let message = draft.peek().trim().to_string();
        if message.is_empty() {
            return;
        }
        match workspace(&ctx) {
            // Every start here is a session of its own, so others may still be at work.
            Ok(id) => {
                draft.set(String::new());
                drafts::set(DRAFT, "");
                start_new(&ctx, &id);
                crate::platform::ask_notify_permission();
                run::send(&ctx, &id, &message);
                nav.project.set(Some(id));
                nav.version += 1;
            }
            Err(e) => crate::ui::toast(&e),
        }
    });
    let typed = !draft.read().trim().is_empty();
    rsx! {
        div { class: "start-box",
            if recording() {
                Dictation { on_end: move |(said, now): (String, bool)| {
                    recording.set(false);
                    if !said.is_empty() {
                        let before = draft.peek().trim_end().to_string();
                        draft.set(if before.is_empty() { said } else { format!("{before} {said}") });
                        if now { send.call(()); }
                    }
                } }
            } else {
                textarea { "aria-label": words::START_BOX, placeholder: words::START_BOX, rows: "1", value: "{draft}",
                    oninput: move |e| draft.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter && !cfg!(target_os = "android") && !e.modifiers().shift() && !e.is_composing() { e.prevent_default(); send.call(()); } }
                if !typed { button { class: "round-btn quiet", "aria-label": strings::VOICE_INPUT, title: strings::VOICE_INPUT, onclick: move |_| recording.set(true), Icon { glyph: Glyph::Mic } } }
            }
            if typed || recording() { button { class: "round-btn send", disabled: !typed, "aria-label": strings::SEND_LABEL, onclick: move |_| send.call(()), Icon { glyph: Glyph::Send } } }
        }
    }
}

/// Back closes the folder list before it leaves the page.
fn use_browser_back(page: Nav, mut browse: Signal<Option<PathBuf>>) {
    let mut open = page.popover;
    use_effect(move || {
        let now = browse.read().is_some();
        if *open.peek() != now {
            open.set(now);
        }
    });
    use_effect(move || {
        if !open() && browse.peek().is_some() {
            browse.set(None);
        }
    });
    use_drop(move || {
        if *open.peek() {
            open.set(false);
        }
    });
}

#[component]
pub fn Projects(ctx: Ctx, view: Signal<PhoneView>, mut page: Nav) -> Element {
    let opening = use_opening(&ctx, page);
    let (mut browse, mut cloning) = (opening.browse, opening.cloning);
    use_browser_back(page, browse);
    let shelf = use_shelf(&ctx, page);
    let all = shelf();
    let newest: Vec<_> = all.projects.iter().take(NEWEST).cloned().collect();
    let mut starters = move || {
        crate::ui::market::open_at(terminal_strings::STARTERS);
        page.set(Page::Market);
    };
    rsx! {
        main { class: "main",
            header { class: "header more-head",
                button { class: "icon menu-btn", "aria-label": strings::MENU, onclick: move |_| view.set(PhoneView::List), Icon { glyph: Glyph::Menu } }
                div { class: "title", "{text::CODE}" }
            }
            div { class: "page", div { class: "column code-start",
                if let Some(e) = (opening.error)() { div { class: "error", role: "alert", span { "{e}" } } }
                if browse().is_some() {
                    Browser { root: (opening.storage)(), at: browse, on_pick: move |dir: PathBuf| {
                        browse.set(None);
                        opening.open.call((dir.to_string_lossy().into_owned(), name_of(&dir)));
                    } }
                } else {
                    if all.is_empty() { Hello {} }
                    div { class: "begin",
                        button { class: "begin-main", onclick: move |_| opening.choose.call(Wish::Folder), Icon { glyph: Glyph::Folder } "{words::OPEN_FOLDER}" }
                        button { class: "begin-next", onclick: move |_| opening.choose.call(Wish::Clone), Icon { glyph: Glyph::Branch } "{words::CLONE_REPO}" }
                        div { class: "begin-small",
                            button { onclick: move |_| page.sheet.set(Some(Sheet::NewProject)), Icon { glyph: Glyph::Plus } "{text::NEW_PROJECT}" }
                            button { onclick: move |_| starters(), Icon { glyph: Glyph::Sparkle } "{terminal_strings::STARTERS}" }
                        }
                    }
                    if !newest.is_empty() { h2 { class: "start-title", "{text::PROJECTS}" } }
                    for p in newest { Card { key: "{p.id}", ctx: ctx.clone(), page, project: p } }
                    if let Some(p) = &all.loose {
                        h2 { class: "start-title", "{text::LOOSE_TALKS}" }
                        div { class: "work-card", LatestTalk { ctx: ctx.clone(), page, id: p.id.clone() } }
                    }
                    if !all.is_empty() { button { class: "start-more", onclick: move |_| page.set(Page::Projects), "{text::SHOW_MORE}" } }
                }
            } }
            if let Some(parent) = cloning() {
                ClonePopup { ctx: ctx.clone(), parent, on_close: move |()| cloning.set(None), on_done: move |dir: PathBuf| {
                    cloning.set(None);
                    opening.open.call((dir.to_string_lossy().into_owned(), name_of(&dir)));
                } }
            }
            Popups { ctx: ctx.clone(), page, shelf, opening }
            if browse().is_none() { StartBox { ctx: ctx.clone(), page } }
            Tabs { page }
        }
    }
}
