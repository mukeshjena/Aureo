//! The sessions of a project: opening, starting, naming and deleting them.

pub mod gone;

use std::time::Duration;

use dioxus::prelude::*;

use crate::agent::run;
use crate::config::{code_strings as text, strings};
use crate::state::session::Nav;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{self, Place, Talk};
use crate::ui::code::desk::Desk;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::SheetFrame;
use gone::{delete, BACK};

/// Sessions listed before the rest are asked for.
const NEWEST: usize = 5;
/// The same on the page with every project, and how many each "Show more" adds.
const PART: usize = 10;
/// How often the list looks which of them run.
const LOOK: Duration = Duration::from_millis(800);

/// "just now", "5 min ago", "3 h ago", "2 days ago".
pub fn ago(then: i64, now: i64) -> String {
    let secs = (now - then).max(0);
    match secs {
        0..60 => text::JUST_NOW.to_string(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86_400 => format!("{} h ago", secs / 3600),
        86_400..172_800 => text::YESTERDAY.to_string(),
        _ => format!("{} days ago", secs / 86_400),
    }
}

/// Opens an empty session; an empty one that is already open stays.
pub fn start_new(ctx: &Ctx, id: &str) {
    let (db, me) = (&ctx.db, &ctx.owner_id);
    let list = code::talks(db, me, id).unwrap_or_default();
    let used = code::get(db, me, id).is_some_and(|p| list.iter().any(|t| t.session == p.session));
    if used {
        if let Ok(next) = code::fresh(db, id) {
            let _ = code::open(db, me, id, next);
        }
    }
}

/// Shows the project with the session that is open in it now.
fn show(mut page: Nav, id: &str) {
    page.cover.set(None);
    if page.preview.peek().is_some() {
        page.preview.set(None);
    }
    page.project.set(Some(id.to_string()));
    page.version += 1;
}

/// Opens a new session of a project and shows it.
pub fn new_session(ctx: &Ctx, page: Nav, id: &str) {
    start_new(ctx, id);
    show(page, id);
}

/// Opens one session of a project and shows it.
pub fn open_session(ctx: &Ctx, page: Nav, id: &str, session: i64) {
    let _ = code::open(&ctx.db, &ctx.owner_id, id, session);
    show(page, id);
}

/// The sessions of a project that run, and whether each waits for the person.
pub fn use_active(id: &str) -> Signal<Vec<(i64, bool)>> {
    let id = id.to_string();
    let mut active = use_signal({
        let id = id.clone();
        move || run::active(&id)
    });
    use_future(move || {
        let id = id.clone();
        async move {
            loop {
                let now = run::active(&id);
                if *active.peek() != now {
                    active.set(now);
                }
                tokio::time::sleep(LOOK).await;
            }
        }
    });
    active
}

pub fn title_of(talk: &Talk) -> String {
    match talk.title.trim() {
        "" => text::UNTITLED.to_string(),
        title => title.chars().take(120).collect(),
    }
}

/// One session: a tap opens it; it can be renamed, and deleted after asking once.
#[component]
fn TalkRow(
    ctx: Ctx,
    page: Nav,
    id: String,
    talk: Talk,
    open: bool,
    /// Set while it runs: whether it waits for the person.
    running: Option<bool>,
    /// Its buttons come out by a swipe, where there is no mouse.
    slides: bool,
    on_open: EventHandler<()>,
) -> Element {
    let mut naming = use_signal(|| None::<String>);
    let mut sure = use_signal(|| false);
    let mut nav = page;
    let at = Place::new(&id, talk.session);
    let title = title_of(&talk);
    let save = use_callback({
        let (ctx, at) = (ctx.clone(), at.clone());
        move |()| {
            let Some(name) = naming.peek().clone() else {
                return;
            };
            if let Err(e) = code::rename(&ctx.db, &ctx.owner_id, &at, &name) {
                crate::ui::toast(&e.to_string());
            }
            naming.set(None);
            nav.version += 1;
        }
    });
    if let Some(name) = naming() {
        return rsx! {
            div { class: "talk naming",
                input { class: "field", "aria-label": text::SESSION_NAME, value: "{name}", maxlength: "80",
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    oninput: move |e| naming.set(Some(e.value())),
                    onkeydown: move |e| match e.key() {
                        Key::Enter if !e.is_composing() => { e.prevent_default(); save.call(()); }
                        Key::Escape => { e.prevent_default(); e.stop_propagation(); naming.set(None); }
                        _ => {}
                    } }
                button { class: "icon", "aria-label": strings::SAVE, title: strings::SAVE, onclick: move |_| save.call(()), Icon { glyph: Glyph::Check } }
                button { class: "icon", "aria-label": text::CLOSE, title: text::CLOSE, onclick: move |_| naming.set(None), Icon { glyph: Glyph::Close } }
            }
        };
    }
    let (opening, deleting) = (ctx.clone(), ctx.clone());
    let (project, session, gone) = (id.clone(), talk.session, at.clone());
    let held = title.clone();
    let row = format!("talk-{id}-{session}");
    let which = format!("#{row}");
    // What a conversation on screen was must not stay there while its row falls to dust.
    let on_screen = open && (page.project)().as_ref() == Some(&id);
    let buttons = rsx! {
        if sure() {
            button { class: "danger", onclick: move |_| {
                    sure.set(false);
                    if !delete(&deleting, &gone) {
                        return;
                    }
                    if on_screen {
                        nav.version += 1;
                    } else {
                        crate::ui::dust(&which, move || nav.version += 1);
                    }
                }, "{text::DELETE}" }
            button { class: "icon", "aria-label": text::CLOSE, title: text::CLOSE, onclick: move |_| sure.set(false), Icon { glyph: Glyph::Close } }
        } else {
            button { class: "icon", "aria-label": "{text::RENAME_TALK} {title}", title: text::RENAME_TALK, onclick: move |_| naming.set(Some(held.clone())), Icon { glyph: Glyph::Edit } }
            button { class: "icon trash", "aria-label": "{text::DELETE} {title}", title: text::DELETE, disabled: running.is_some(), onclick: move |_| sure.set(true), Icon { glyph: Glyph::Trash } }
        }
    };
    let main = rsx! {
        button { class: "talk-main", "aria-current": "{open}", onclick: move |_| {
                open_session(&opening, page, &project, session);
                on_open.call(());
            },
            span { dir: "auto",
                if running.is_some() { i { class: "pulse", role: "img", "aria-label": text::RUNNING } }
                if talk.forked { i { class: "fork", title: strings::FORK_MARK, "aria-label": strings::FORK_MARK, Icon { glyph: Glyph::Fork } } }
                "{title}"
            }
            small { class: "muted",
                if running == Some(true) { "{text::NEEDS_YOU}" } else { "{ago(talk.updated_at, now_secs())}" }
            }
        }
    };
    if slides {
        return rsx! {
            div { id: "{row}", class: "swipe",
                div { class: "talk", {main} }
                div { class: "swipe-actions talk", {buttons} }
            }
        };
    }
    rsx! {
        div { id: "{row}", class: if open { "talk on" } else { "talk" }, {main} {buttons} }
    }
}

/// The sessions of a project, the way to a new one first. `on_open` runs when one was opened.
/// `paged` is for a page of its own: more of them, a part at a time.
#[component]
pub fn SessionList(
    ctx: Ctx,
    id: String,
    page: Nav,
    #[props(default)] paged: bool,
    on_open: EventHandler<()>,
) -> Element {
    let mut most = use_signal(|| if paged { PART } else { NEWEST });
    let active = use_active(&id);
    let reader = ctx.clone();
    // Read again only when something changed, so a row that is falling to dust stays until then.
    let list = use_memo(use_reactive((&id,), move |(id,)| {
        let _ = ((page.version)(), active());
        code::talks(&reader.db, &reader.owner_id, &id).unwrap_or_default()
    }));
    let _ = (page.version)();
    let Some(project) = code::get(&ctx.db, &ctx.owner_id, &id) else {
        return rsx! {};
    };
    let list = list();
    let count = list.len();
    let listed = list.iter().any(|t| t.session == project.session);
    let empty = list.is_empty();
    // The open one and those at work are in view even when they are old.
    let running = active();
    let shown: Vec<(Talk, Option<bool>)> = list
        .into_iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let busy = running.iter().find(|r| r.0 == t.session).map(|r| r.1);
            let here = t.session == project.session && !paged;
            (i < most() || here || busy.is_some()).then_some((t, busy))
        })
        .collect();
    let hidden = count - shown.len();
    let (c_new, id_new) = (ctx.clone(), id.clone());
    rsx! {
        div { class: "talk-list",
            button { class: if listed || paged { "new-talk" } else { "new-talk on" }, onclick: move |_| {
                    new_session(&c_new, page, &id_new);
                    on_open.call(());
                }, Icon { glyph: Glyph::Compose } span { "{text::NEW_TALK}" } }
            if empty { p { class: "muted pad-in", "{text::NO_TALKS}" } }
            for (talk, busy) in shown {
                TalkRow { key: "{talk.session}-{BACK}", ctx: ctx.clone(), page, id: id.clone(), open: talk.session == project.session, talk, running: busy, slides: paged, on_open }
            }
            if hidden > 0 && paged {
                button { class: "link-btn show-talks", onclick: move |_| most += PART, "{text::SHOW_MORE}" }
            } else if hidden > 0 {
                button { class: "link-btn show-talks", onclick: move |_| most.set(usize::MAX), "{text::SHOW_ALL} ({count})" }
            }
        }
    }
}

#[component]
pub fn TalksSheet(ctx: Ctx, desk: Desk, id: String) -> Element {
    let mut page = desk.page;
    rsx! {
        SheetFrame { page, title: text::TALKS.to_string(), form: true,
            div { class: "talks",
                SessionList { ctx, id, page, on_open: move |()| page.sheet.set(None) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ago;

    #[test]
    fn times_read_like_people_say_them() {
        assert_eq!(ago(100, 100), "just now");
        assert_eq!(ago(200, 100), "just now");
        assert_eq!(ago(0, 300), "5 min ago");
        assert_eq!(ago(0, 90_000), "yesterday");
        assert_eq!(ago(0, 260_000), "3 days ago");
    }
}
