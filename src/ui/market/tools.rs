//! Languages and tools for the terminal, and the packages of its system.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use dioxus::prelude::*;

use super::{Heading, Tile};
use crate::config::{care_strings as care, terminal_strings as text};
use crate::state::session::{Nav, Page};
use crate::terminal::machine::{self, What};
use crate::terminal::session::{self, Row};
use crate::terminal::setup::{self, tools, State};
use crate::terminal::{spawn, RUNTIME};
use crate::ui::components::feedback::skeleton::Skeleton;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::terminal::use_sessions;

/// Packages listed at most.
const LISTED: usize = 30;
/// What is added as soon as the terminal is set up.
static WAITING: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn waiting() -> Vec<String> {
    let w = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    w.clone()
}

fn size_of(bytes: u64) -> String {
    match bytes / 1_000_000 {
        mb @ 0..1000 => format!("{mb} MB"),
        mb => format!("{:.1} GB", mb as f64 / 1000.0),
    }
}

/// How it stands with one entry, from the sessions that add and remove.
#[derive(Clone, Copy, PartialEq)]
enum Now {
    Absent,
    Adding(u64),
    Removing(u64),
    Failed(u64),
    There,
}

fn stands(rows: &[Row], name: &str, there: bool) -> Now {
    let of = |what: &str| {
        rows.iter()
            .rfind(|r| r.title == format!("aureo {what} {name}"))
    };
    match (of("add"), of("remove")) {
        (Some(r), _) if r.alive => Now::Adding(r.id),
        (_, Some(r)) if r.alive => Now::Removing(r.id),
        (Some(r), _) if r.code != Some(0) && !there => Now::Failed(r.id),
        (_, Some(r)) if r.code != Some(0) && there => Now::Failed(r.id),
        _ if there => Now::There,
        _ => Now::Absent,
    }
}

/// Sets the terminal up first when it is missing, then adds everything that was asked for.
fn after_set_up(name: &str) {
    let mut w = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    if !w.iter().any(|n| n == name) {
        w.push(name.to_string());
    }
    if w.len() > 1 {
        return;
    }
    drop(w);
    RUNTIME.spawn(async {
        let done = setup::wait(|_| {}).await;
        let names = std::mem::take(&mut *WAITING.lock().unwrap_or_else(PoisonError::into_inner));
        match done {
            Ok(()) => names.iter().for_each(|n| order("add", n)),
            Err(e) => crate::ui::toast(&e),
        }
    });
}

/// Adds a tool, after setting the terminal up when that is still to be done.
pub fn add(name: &str) {
    order("add", name);
}

/// Runs a line of the `aureo` command in a session of its own.
fn order(what: &str, name: &str) {
    if !tools::is_name(name) {
        return;
    }
    if !machine::ready() {
        return after_set_up(name);
    }
    let line = format!("aureo {what} {name}");
    // An earlier try leaves the list, so that the new one speaks for the entry.
    let old = session::rows();
    old.iter()
        .filter(|r| {
            !r.alive && r.title.starts_with("aureo ") && r.title.ends_with(&format!(" {name}"))
        })
        .for_each(|r| session::close(r.id));
    if let Err(e) = session::open(&machine::home(), &line, None, What::Line(&line)) {
        crate::ui::toast(&e);
    }
}

/// Brings everything in the terminal up to date, in a session that can be watched.
fn update_all() {
    if !machine::ready() {
        return;
    }
    const LINE: &str = "aureo update";
    if session::rows().iter().any(|r| r.alive && r.title == LINE) {
        return;
    }
    match session::open(&machine::home(), LINE, None, What::Line(LINE)) {
        Ok(_) => crate::ui::toast(care::UPDATING),
        Err(e) => crate::ui::toast(&e),
    }
}

/// How adding and removing goes, kept up to date while the page is open.
#[derive(Clone, Copy, PartialEq)]
pub struct Adding {
    rows: Signal<Vec<Row>>,
    waiting: Signal<Vec<String>>,
    /// Counts what was added or removed, so that lists look again at what is there.
    turn: Signal<u32>,
}

pub fn use_adding(mut turn: Signal<u32>) -> Adding {
    let rows = use_sessions();
    let mut later = use_signal(waiting);
    use_future(move || async move {
        loop {
            let now = waiting();
            if *later.peek() != now {
                later.set(now);
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    });
    // What went well needs no session any more.
    use_effect(move || {
        for r in rows.read().iter().filter(|r| !r.alive && r.code == Some(0)) {
            if let Some(name) = r.title.strip_prefix("aureo add ") {
                crate::ui::toast(&format!("{name} {}", text::IS_READY));
            } else if !r.title.starts_with("aureo remove ") {
                continue;
            }
            session::close(r.id);
            turn += 1;
        }
    });
    Adding {
        rows,
        waiting: later,
        turn,
    }
}

/// The set-up of the terminal, while something waits for it.
#[component]
pub fn Preparing() -> Element {
    let state = crate::ui::terminal::setup::use_set_up();
    match state() {
        State::Busy { done, line, .. } => rsx! {
            div { class: "shelf-prep", role: "status",
                strong { "{text::SETTING_UP} \u{b7} {(done * 100.0).floor()}%" }
                div { class: "gauge", i { style: "transform: scaleX({done})" } }
                small { class: "muted", if line.is_empty() { "\u{a0}" } else { "{line}" } }
            }
        },
        _ => rsx! {},
    }
}

/// Entries as (name for the command, name, what it is, whether it is there).
#[component]
pub fn Tools(page: Nav, state: Adding, list: Vec<(String, String, String, bool)>) -> Element {
    let rows = state.rows.read();
    let later = state.waiting.read();
    rsx! {
        div { class: "shelf-list",
            for (id, name, about, there) in list {
                Entry { key: "{id}", page, now: stands(&rows, &id, there), waits: later.contains(&id), id: id.clone(), name, about }
            }
        }
    }
}

#[component]
fn Entry(page: Nav, id: String, name: String, about: String, now: Now, waits: bool) -> Element {
    let mut sure = use_signal(|| false);
    let mut tight = use_signal(|| false);
    let size = tools::takes(&id)
        .map(u64::from)
        .filter(|_| !matches!(now, Now::There));
    let mut nav = page;
    let mut show = move |id: u64| {
        nav.terminal.set(Some(id));
        nav.set(Page::Terminal);
    };
    let (add, gone) = (id.clone(), id.clone());
    rsx! {
        div { class: "shelf-row",
            Tile { id, name: name.clone() }
            span { class: "shelf-text", strong { "{name}" } small { "{about}" if let Some(mb) = size { " \u{b7} {care::ABOUT_SIZE} {size_of(mb * 1_000_000)}" } } }
            match now {
                Now::Absent if waits => rsx! { span { class: "shelf-btn busy", i { class: "spin" } "{text::WAITING}" } },
                Now::Absent => rsx! { button { class: "shelf-btn", "aria-label": "{text::ADD} {name}", onclick: move |_| {
                    // Room for the tool and for unpacking it.
                    let short = size.zip(setup::free()).is_some_and(|(mb, free)| free < mb * 1_500_000 + 300_000_000);
                    if short && !tight() { tight.set(true); crate::ui::toast(care::TIGHT); return; }
                    order("add", &add);
                }, if tight() { "{care::ANYWAY}" } else { "{text::ADD}" } } },
                Now::Adding(id) => rsx! { button { class: "shelf-btn busy", onclick: move |_| show(id), i { class: "spin" } "{text::ADDING}" } },
                Now::Removing(id) => rsx! { button { class: "shelf-btn busy", onclick: move |_| show(id), i { class: "spin" } "{text::REMOVING_ONE}" } },
                Now::Failed(id) => rsx! { button { class: "shelf-btn bad", onclick: move |_| show(id), "{text::FAILED}" } },
                Now::There => rsx! {
                    button { class: if sure() { "shelf-btn bad" } else { "icon" }, "aria-label": "{text::REMOVE} {name}", onclick: move |_| {
                            if sure() { order("remove", &gone); sure.set(false); } else { sure.set(true); }
                        },
                        if sure() { "{text::REMOVE_SURE}" } else { Icon { glyph: Glyph::Trash } }
                    }
                },
            }
        }
    }
}

/// Packages whose names hold the words, asked for a moment after the typing ends.
fn use_packages(words: Signal<String>) -> Resource<Vec<(String, String)>> {
    use_resource(move || async move {
        let word = words.read().trim().to_lowercase();
        if word.len() < 2 || !tools::is_name(&word) || !machine::ready() {
            return Vec::new();
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
        let task = RUNTIME.spawn(async move {
            let mut c = spawn::piped(&machine::home(), &format!("aureo find {word}")).ok()?;
            c.stdin(std::process::Stdio::null()).kill_on_drop(true);
            let out = tokio::time::timeout(Duration::from_secs(60), c.output()).await;
            let out = out.ok()?.ok()?;
            let mut list = tools::found(&String::from_utf8_lossy(&out.stdout));
            // What is called just like the words comes first.
            list.sort_by_key(|(n, _)| (*n != word, !n.starts_with(&word), n.len()));
            list.truncate(LISTED);
            Some(list)
        });
        task.await.ok().flatten().unwrap_or_default()
    })
}

/// Other packages whose names hold the words that were typed.
#[component]
pub fn Packages(page: Nav, state: Adding, words: Signal<String>) -> Element {
    let packages = use_packages(words);
    if words.read().trim().len() < 2 || !machine::ready() {
        return rsx! {};
    }
    let _ = (state.turn)();
    let more = packages.read().clone();
    match more {
        None => rsx! { Heading { label: text::PACKAGES } Skeleton { rows: 4 } },
        Some(l) if l.is_empty() => rsx! {},
        Some(l) => rsx! {
            Heading { label: text::PACKAGES }
            Tools { page, state, list: l.into_iter().map(|(n, a)| (n.clone(), n.clone(), a, tools::has_package(&n))).collect::<Vec<_>>() }
        },
    }
}

/// The room the terminal takes, and giving it back.
#[component]
pub fn Storage(state: Adding) -> Element {
    let mut sure = use_signal(|| false);
    let taken = use_resource(move || {
        let _ = state.rows.read().len();
        async {
            let read = tokio::task::spawn_blocking(setup::size);
            read.await.ok().flatten()
        }
    });
    let mut back = use_signal(|| false);
    let copy = setup::saved();
    let free = setup::free().map(size_of).unwrap_or_default();
    let Some(Some(n)) = taken() else {
        return rsx! {};
    };
    rsx! {
        Heading { label: text::TERMINAL }
        div { class: "shelf-list",
            div { class: "shelf-row",
                span { class: "shelf-text", strong { "{text::STORAGE}: {size_of(n)}" } small { "{care::FREE} {free}. {text::STORAGE_HINT}" } }
                button { class: "shelf-btn bad", onclick: move |_| {
                    if sure() { setup::remove(); sure.set(false); } else { sure.set(true); }
                }, if sure() { "{text::REMOVE_SURE}" } else { "{text::REMOVE}" } }
            }
        }
        div { class: "shelf-list",
            div { class: "shelf-row",
                span { class: "shelf-text", strong { "{care::UPDATE_ALL}" } small { "{care::UPDATE_ALL_HINT}" } }
                button { class: "shelf-btn", onclick: move |_| update_all(), "{care::UPDATE}" }
            }
            div { class: "shelf-row",
                span { class: "shelf-text", strong { "{care::LINUX_COPY}" }
                    small { if let Some((_, size)) = &copy { "{care::LINUX_THERE} {size_of(*size)}. " } "{care::LINUX_COPY_HINT}" } }
                button { class: "shelf-btn", onclick: move |_| { setup::save(); crate::ui::toast(care::SAVING_LINUX); }, "{care::BACK_UP}" }
            }
            if copy.is_some() {
                div { class: "shelf-row",
                    span { class: "shelf-text", strong { "{care::LINUX_BACK}" } small { "{care::LINUX_BACK_HINT}" } }
                    button { class: "shelf-btn bad", onclick: move |_| if back() { setup::restore(); back.set(false); } else { back.set(true); }, if back() { "{care::SURE}" } else { "{care::RESTORE}" } }
                }
            }
        }
        p { class: "muted shelf-hint", "{text::BY_HAND} " code { "aureo add go" } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_well() {
        assert_eq!(size_of(551_000_000), "551 MB");
        assert_eq!(size_of(1_940_000_000), "1.9 GB");
    }

    #[test]
    fn entries_follow_their_sessions() {
        let row = |title: &str, alive, code| Row {
            id: 7,
            title: title.into(),
            name: title.into(),
            project: None,
            typed: true,
            alive,
            code,
        };
        assert!(stands(&[], "go", false) == Now::Absent && stands(&[], "go", true) == Now::There);
        assert!(stands(&[row("aureo add go", true, None)], "go", false) == Now::Adding(7));
        assert!(stands(&[row("aureo add go", false, Some(1))], "go", false) == Now::Failed(7));
        assert!(stands(&[row("aureo add go", false, Some(0))], "go", true) == Now::There);
        assert!(stands(&[row("aureo add gopher", true, None)], "go", false) == Now::Absent);
    }
}
