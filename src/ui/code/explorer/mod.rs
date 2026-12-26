//! The sidebar while a project is open: its sessions, its files as a tree, and the way to
//! source control and back to the other projects.

mod menu;
mod replace;
mod tree;

use std::collections::BTreeSet;
use std::time::Duration;

use dioxus::prelude::*;

use crate::agent::run;
use crate::agent::workspace::Workspace;
use crate::config::{care_strings as care, code_strings, strings, work_strings as text};
use crate::git::strings as git_text;
use crate::state::session::{Cover, Nav, Page, Sheet};
use crate::state::Ctx;
use crate::storage::repos::code;
use crate::ui::code::sheets::talks::SessionList;
use crate::ui::components::feedback::skeleton::Skeleton;
use crate::ui::components::file_icon::FileIcon;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::{Area, Sign};
use crate::ui::layout::shell::PhoneView;
use crate::ui::source::work::BACK;
use menu::{FileMenu, NewEntry};
use tree::{found, load, shown, Folders};

/// Files looked through by a search.
const SEARCHED: usize = 3000;
/// Matches shown.
const MATCHES: usize = 200;

/// How many changes the agent made, so the tree can follow them.
fn use_news(id: &str) -> Signal<(usize, bool)> {
    let mut news = use_signal(|| (0, false));
    let id = id.to_string();
    use_future(move || {
        let id = id.clone();
        async move {
            loop {
                let live = run::snapshot(&id).unwrap_or_default();
                let now = (live.changed, live.running);
                if *news.peek() != now {
                    news.set(now);
                }
                tokio::time::sleep(Duration::from_millis(1200)).await;
            }
        }
    });
    news
}

#[component]
pub fn ProjectSide(ctx: Ctx, view: Signal<PhoneView>, page: Nav, id: String) -> Element {
    let mut nav = page;
    let mut talks = use_signal(|| true);
    let _ = (page.version)();
    let Some(project) = code::get(&ctx.db, &ctx.owner_id, &id) else {
        return rsx! {};
    };
    let mut go = move |p: Page| {
        nav.cover.set(None);
        nav.set(p);
        view.set(PhoneView::Chat);
    };
    rsx! {
        div { class: "side-scroll project-side", "data-pull": "",
            div { class: "side-row",
                button { class: "icon", "aria-label": strings::HOME, title: strings::HOME, onclick: move |_| go(Page::Chat), Sign { area: Area::Chat } }
                button { class: "icon", "aria-label": crate::config::terminal_strings::TERMINAL, title: crate::config::terminal_strings::TERMINAL, onclick: move |_| go(Page::Terminal), Sign { area: Area::Terminal } }
                button { class: "icon", "aria-label": git_text::SOURCE_CONTROL, title: git_text::SOURCE_CONTROL, onclick: move |_| go(Page::Source), Sign { area: Area::Source } }
                button { class: "icon", "aria-label": strings::MORE, title: strings::MORE, onclick: move |_| go(Page::More), Sign { area: Area::More } }
            }
            button { class: "side-back", onclick: move |_| { nav.cover.set(None); nav.preview.set(None); nav.leave_project(); view.set(PhoneView::Chat); },
                Icon { glyph: Glyph::Back } "{text::ALL_PROJECTS}" }
            button { class: "side-part", "aria-expanded": "{talks()}", onclick: move |_| talks.toggle(),
                span { "{code_strings::TALKS}" }
                Icon { glyph: if talks() { Glyph::ChevronDown } else { Glyph::Chevron } }
            }
            if talks() {
                // One of a list, so another project gets a list of its own.
                for pid in [id.clone()] {
                    SessionList { key: "{pid}", ctx: ctx.clone(), id: pid.clone(), page, on_open: move |()| { nav.set(Page::Code); view.set(PhoneView::Chat); } }
                }
            }
            Explorer { key: "{project.root}", view, page, id: id.clone(), name: project.name.clone(), root: project.root.clone() }
        }
    }
}

#[component]
fn Explorer(view: Signal<PhoneView>, page: Nav, id: String, name: String, root: String) -> Element {
    let mut nav = page;
    let news = use_news(&id);
    let mut open = use_signal(BTreeSet::<String>::new);
    let mut turn = use_signal(|| 0u32);
    let mut words = use_signal(String::new);
    let mut finding = use_signal(|| false);
    let mut replacing = use_signal(|| false);
    // Where a new file or folder is being named: the folder it goes into, and which of both.
    let mut naming = use_signal(|| None::<(String, bool)>);
    let place = root.clone();
    let folders = use_resource(move || {
        let (ws, dirs, _) = (Workspace::open(&place), open(), (turn(), news(), BACK()));
        async move {
            let read = tokio::task::spawn_blocking(move || load(&ws, &dirs));
            read.await.unwrap_or_else(|e| Err(e.to_string()))
        }
    });
    let reading = *folders.state().read() == UseResourceState::Pending;
    let place = root.clone();
    let hits = use_resource(move || {
        let (ws, typed) = (Workspace::open(&place), words.read().trim().to_lowercase());
        async move {
            if typed.is_empty() {
                return Vec::new();
            }
            let look = move || found(&ws.files(SEARCHED).unwrap_or_default(), &typed, MATCHES);
            tokio::task::spawn_blocking(look).await.unwrap_or_default()
        }
    });
    let here = match (nav.cover)() {
        Some(Cover::File(p)) => p,
        _ => String::new(),
    };
    let searching = !words.read().trim().is_empty();
    let list = if searching {
        hits.read().clone()
    } else {
        match folders.read().as_ref() {
            Some(Ok(f)) => Some(shown(f, &open.read())),
            _ => None,
        }
    };
    let trouble = match folders.read().as_ref() {
        Some(Err(e)) => Some(e.clone()),
        _ => None,
    };
    let empty = matches!(folders.read().as_ref(), Some(Ok(f)) if none(f)) && !searching;
    let picked = match (nav.sheet)() {
        Some(Sheet::File(p, dir)) => Some((p, dir)),
        _ => None,
    };
    let mut show = move |path: String| {
        nav.lay_over(Cover::File(path));
        nav.set(Page::Code);
        view.set(PhoneView::Chat);
    };
    rsx! {
        div { class: "explorer",
            div { class: "explorer-head",
                strong { title: "{root}", "{name}" }
                button { class: "icon", "aria-label": text::NEW_FILE, title: text::NEW_FILE, onclick: move |_| naming.set(Some((String::new(), false))), Icon { glyph: Glyph::NewFile } }
                button { class: "icon", "aria-label": text::NEW_FOLDER, title: text::NEW_FOLDER, onclick: move |_| naming.set(Some((String::new(), true))), Icon { glyph: Glyph::NewFolder } }
                button { class: "icon by-mouse", "data-refresh": "", "aria-busy": "{reading}", "aria-label": text::REFRESH, title: text::REFRESH, onclick: move |_| turn += 1, Icon { glyph: Glyph::Rotate } }
                button { class: "icon", "aria-label": text::COLLAPSE, title: text::COLLAPSE, onclick: move |_| open.write().clear(), Icon { glyph: Glyph::Collapse } }
                button { class: if finding() { "icon on" } else { "icon" }, "aria-label": code_strings::FIND_FILE, title: code_strings::FIND_FILE, onclick: move |_| { finding.toggle(); words.set(String::new()); }, Icon { glyph: Glyph::Search } }
            }
            if replacing() {
                replace::Replace { root: root.clone(), start: words.peek().clone(), on_open: move |p: String| { replacing.set(false); show(p); }, on_done: move |()| { turn += 1; nav.version += 1; }, on_close: move |()| replacing.set(false) }
            }
            if finding() {
                input { class: "explorer-find", r#type: "search", autofocus: true, autocapitalize: "off", spellcheck: "false", "aria-label": code_strings::FIND_FILE, placeholder: code_strings::FIND_FILE, value: "{words}", oninput: move |e| words.set(e.value()) }
                button { class: "link-btn explorer-all", onclick: move |_| replacing.set(true), Icon { glyph: Glyph::Search } "{care::FIND_ALL}" }
            }
            if let Some((into, dir)) = naming() {
                NewEntry { key: "{into}{dir}", root: root.clone(), into: into.clone(), dir, on_done: move |made: Option<String>| {
                    naming.set(None);
                    turn += 1;
                    if let Some(path) = made {
                        if !into.is_empty() { open.write().insert(into.clone()); }
                        if dir { open.write().insert(path); } else { show(path); }
                    }
                } }
            }
            if let Some(e) = trouble { p { class: "muted explorer-none", "{e}" } }
            if empty && naming().is_none() { p { class: "muted explorer-none", "{code_strings::NO_FILES}" } }
            match list {
                None => rsx! { Skeleton { rows: 6 } },
                Some(l) if l.is_empty() && searching => rsx! { p { class: "muted explorer-none", "{code_strings::NO_MATCH}" } },
                Some(l) => rsx! {
                    div { class: "explorer-tree", role: "tree",
                        for r in l {
                            {
                                let (path, held, dir) = (r.path.clone(), r.path.clone(), r.dir);
                                let class = match (r.path == here, r.quiet) {
                                    (true, _) => "leaf here",
                                    (_, true) => "leaf quiet",
                                    _ => "leaf",
                                };
                                rsx! {
                                    button { key: "{r.dir}{r.path}", class, role: "treeitem", "aria-expanded": if dir { Some(r.open.to_string()) } else { None }, style: "--depth: {r.depth}", title: "{r.path}",
                                        oncontextmenu: move |e| { e.prevent_default(); nav.sheet.set(Some(Sheet::File(held.clone(), dir))); },
                                        onclick: move |_| {
                                            if !dir {
                                                show(path.clone());
                                            } else if !open.write().remove(&path) {
                                                open.write().insert(path.clone());
                                            }
                                        },
                                        for d in 0..r.depth { i { key: "{d}", class: "rail", style: "--at: {d}" } }
                                        span { class: if r.open { "twist open" } else { "twist" }, if dir { Icon { glyph: Glyph::Chevron } } }
                                        FileIcon { name: r.name.clone(), dir, open: r.open }
                                        span { class: "name", "{r.name}" }
                                        if !r.under.is_empty() { small { "{r.under}" } }
                                    }
                                }
                            }
                        }
                    }
                },
            }
            if let Some((path, dir)) = picked {
                FileMenu { key: "{path}", page, root: root.clone(), path: path.clone(), dir,
                    on_new: move |folder: bool| { naming.set(Some((path.clone(), folder))); },
                    on_done: move |()| { turn += 1; nav.version += 1; } }
            }
        }
    }
}

fn none(f: &Folders) -> bool {
    f.get("").is_none_or(Vec::is_empty)
}
