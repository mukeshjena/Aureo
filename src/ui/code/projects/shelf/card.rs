//! One project where coding starts: where it is, its latest session, and the way to a new one.

use dioxus::prelude::*;

use super::super::create::split_place;
use crate::config::{code_strings as text, work_strings as words};
use crate::git::more::head_of;
use crate::state::session::{Nav, Sheet};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{self, Project, Talk};
use crate::ui::code::sheets::talks::{ago, new_session, open_session, title_of, use_active};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::source::folder_of;

/// Where a project is. Without enough room the middle goes, never the name of the folder.
#[component]
pub fn PathLine(root: String, #[props(default)] before: String) -> Element {
    let (front, last) = split_place(&root);
    rsx! {
        small { class: "proj-path muted", title: "{front}{last}",
            if !before.is_empty() { span { class: "path-when", "{before} \u{b7}\u{a0}" } }
            span { class: "path-front", "{front}" }
            span { class: "path-last", "{last}" }
        }
    }
}

/// The session to go on with: the one that waits for the person, else one at work, else the
/// newest. `list` comes newest first.
fn latest(list: Vec<Talk>, running: &[(i64, bool)]) -> Option<Talk> {
    let of = |t: &Talk| running.iter().find(|r| r.0 == t.session).map(|r| r.1);
    let urgency = |t: &Talk| match of(t) {
        Some(true) => 0,
        Some(false) => 1,
        None => 2,
    };
    list.into_iter().min_by_key(urgency)
}

/// The latest session of a project as a row that opens it.
#[component]
pub fn LatestTalk(ctx: Ctx, page: Nav, id: String) -> Element {
    let active = use_active(&id);
    let reader = ctx.clone();
    let list = use_memo(use_reactive((&id,), move |(id,)| {
        let _ = ((page.version)(), active());
        code::talks(&reader.db, &reader.owner_id, &id).unwrap_or_default()
    }));
    let running = active();
    let Some(talk) = latest(list(), &running) else {
        return rsx! {};
    };
    let session = talk.session;
    let busy = running.iter().find(|r| r.0 == session).map(|r| r.1);
    rsx! {
        button { class: "card-row", title: "{title_of(&talk)}", onclick: move |_| open_session(&ctx, page, &id, session),
            if busy.is_some() { span { class: "card-mark", i { class: "pulse" } } } else { Icon { glyph: Glyph::Clock } }
            span { class: "grow", dir: "auto", "{title_of(&talk)}" }
            small { class: if busy == Some(true) { "needs" } else { "muted" },
                match busy {
                    Some(true) => text::NEEDS_YOU.to_string(),
                    Some(false) => text::RUNNING.to_string(),
                    None => ago(talk.updated_at, now_secs()),
                }
            }
        }
    }
}

#[component]
pub fn Card(ctx: Ctx, page: Nav, project: Project) -> Element {
    let mut nav = page;
    let p = project;
    let root = p.root.clone();
    // Read from a small file; git itself is not started for it.
    let branch = use_memo(use_reactive((&root,), move |(root,)| {
        let _ = (page.version)();
        folder_of(&root).and_then(|dir| head_of(&dir))
    }));
    let mut options = {
        let id = p.id.clone();
        move || nav.sheet.set(Some(Sheet::Project(id.clone())))
    };
    let mut options_too = options.clone();
    let (c_new, id_new, id_open) = (ctx.clone(), p.id.clone(), p.id.clone());
    rsx! {
        div { id: "proj-{p.id}", class: "work-card", oncontextmenu: move |e| { e.prevent_default(); options(); },
            div { class: "work-head",
                button { class: "work-open", title: "{p.name}", onclick: move |_| nav.project.set(Some(id_open.clone())),
                    strong { dir: "auto", "{p.name}" }
                    PathLine { root: p.root.clone() }
                    if let Some(branch) = branch() { small { class: "work-branch muted", Icon { glyph: Glyph::Branch } span { "{branch}" } } }
                }
                button { class: "icon", "aria-label": "{text::NEW_TALK}: {p.name}", title: text::NEW_TALK, onclick: move |_| new_session(&c_new, page, &id_new), Icon { glyph: Glyph::Compose } }
                button { class: "icon", "aria-label": "{words::PROJECT_OPTIONS}: {p.name}", title: words::PROJECT_OPTIONS, onclick: move |_| options_too(), Icon { glyph: Glyph::DotsUp } }
            }
            LatestTalk { ctx, page, id: p.id.clone() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_that_needs_the_person_comes_first() {
        let list = || {
            let talk = |session| Talk {
                session,
                title: String::new(),
                updated_at: 0,
                forked: false,
            };
            vec![talk(3), talk(2), talk(1)]
        };
        let pick = |running: &[(i64, bool)]| latest(list(), running).map(|t| t.session);
        assert_eq!(pick(&[]), Some(3));
        assert_eq!(pick(&[(2, false)]), Some(2));
        assert_eq!(pick(&[(1, true), (2, false)]), Some(1));
        assert_eq!(latest(Vec::new(), &[(1, true)]), None);
    }
}
