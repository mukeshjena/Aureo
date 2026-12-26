//! Every project with its sessions, and what this page shares with the one where coding starts.

pub mod card;

use dioxus::prelude::*;

use super::create::{is_workspace, listed, place};
use super::opening::{use_opening, Opening};
use super::row::{NewProject, ProjectMenu, ProjectRow};
use crate::agent::run;
use crate::config::{code_strings as text, strings, work_strings as words};
use crate::state::session::{Nav, Page, Sheet};
use crate::state::Ctx;
use crate::storage::repos::code::{self, Project};
use crate::ui::code::sheets::talks::SessionList;
use crate::ui::code::side::preview::forget_store;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::CodeIcon;
use crate::ui::sheets::SheetFrame;

/// The projects, the last used first, and the one for work without a project.
#[derive(Clone, Default, PartialEq)]
pub struct Shelf {
    pub projects: Vec<Project>,
    pub loose: Option<Project>,
}

impl Shelf {
    pub fn is_empty(&self) -> bool {
        self.projects.is_empty() && self.loose.is_none()
    }

    fn find(&self, id: &str) -> Option<Project> {
        let mut all = self.projects.iter().chain(&self.loose);
        all.find(|p| p.id == id).cloned()
    }
}

/// Read again only when something changed, so what falls to dust stays until then.
pub fn use_shelf(ctx: &Ctx, page: Nav) -> Memo<Shelf> {
    let ctx = ctx.clone();
    use_memo(move || {
        let _ = (page.version)();
        let all = code::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
        let all = listed(all, |id| {
            run::is_running(id) || code::has_entries(&ctx.db, &ctx.owner_id, id)
        });
        let (mut loose, projects): (Vec<_>, Vec<_>) =
            all.into_iter().partition(|p| is_workspace(&ctx, &p.id));
        // Without a session there is nothing to show of it.
        loose.retain(|p| code::has_entries(&ctx.db, &ctx.owner_id, &p.id));
        Shelf {
            projects,
            loose: loose.pop(),
        }
    })
}

/// Takes a project off the list. Its folder and files stay.
pub fn use_removal(ctx: &Ctx, page: Nav) -> Callback<String> {
    let (ctx, mut nav) = (ctx.clone(), page);
    use_callback(move |id: String| {
        run::stop_all(&id);
        crate::agent::jobs::forget_of(Some(&id));
        forget_store(&ctx, &id);
        if let Some(p) = code::get(&ctx.db, &ctx.owner_id, &id) {
            crate::terminal::copies::drop_of(&p.root);
        }
        nav.sheet.set(None);
        if let Err(e) = code::delete(&ctx.db, &ctx.owner_id, &id) {
            return crate::ui::toast(&e.to_string());
        }
        crate::ui::toast(words::REMOVED);
        crate::ui::dust(&format!("#proj-{id}"), move || nav.version += 1);
    })
}

/// The popups of both pages: a new project, what can be done with one, and removing it.
#[component]
pub fn Popups(ctx: Ctx, page: Nav, shelf: Memo<Shelf>, opening: Opening) -> Element {
    let mut nav = page;
    let sheet = (page.sheet)();
    let remove = use_removal(&ctx, page);
    let all = shelf.read();
    match sheet {
        Some(Sheet::NewProject) => {
            let every = all.projects.iter().chain(&all.loose);
            let taken: Vec<String> = every.map(|p| p.name.clone()).collect();
            rsx! { NewProject { ctx, page, taken, opening } }
        }
        Some(Sheet::Project(id)) => match all.find(&id) {
            Some(project) => {
                rsx! { ProjectMenu { key: "{project.id}", ctx, page, project, on_remove: move |id| remove.call(id) } }
            }
            None => rsx! {},
        },
        Some(Sheet::DropProject(id)) => match all.find(&id) {
            Some(p) => rsx! {
                SheetFrame { page, title: words::REMOVE, form: true,
                    div { class: "drop-ask",
                        strong { dir: "auto", "{p.name}" }
                        p { class: "muted", "{words::REMOVE_WHAT}" }
                        div {
                            button { class: "outline", onclick: move |_| nav.sheet.set(None), "{strings::CANCEL}" }
                            button { class: "danger-fill", onclick: move |_| remove.call(id.clone()), "{words::REMOVE_SHORT}" }
                        }
                    }
                }
            },
            None => rsx! {},
        },
        _ => rsx! {},
    }
}

/// Whether a project is what the person looks for, by its name or its folder.
fn fits(p: &Project, typed: &str) -> bool {
    typed.is_empty()
        || p.name.to_lowercase().contains(typed)
        || place(&p.root).to_lowercase().contains(typed)
}

/// The page with every project.
#[component]
pub fn AllProjects(ctx: Ctx, page: Nav) -> Element {
    let mut nav = page;
    let opening = use_opening(&ctx, page);
    let shelf = use_shelf(&ctx, page);
    let mut find = use_signal(String::new);
    // Whatever opened a project here, it is shown on the page for code.
    use_effect(move || {
        if (page.project)().is_some() && page.get() == Page::Projects {
            nav.set(Page::Code);
        }
    });
    let all = shelf();
    let typed = find.read().trim().to_lowercase();
    let rows: Vec<Project> = all
        .projects
        .iter()
        .filter(|p| fits(p, &typed))
        .cloned()
        .collect();
    let none = rows.is_empty() && !typed.is_empty();
    let loose = all.loose.clone().filter(|_| typed.is_empty());
    rsx! {
        main { class: "main",
            header { class: "header more-head",
                button { class: "icon", "aria-label": strings::BACK, onclick: move |_| nav.back(), Icon { glyph: Glyph::ArrowLeft } }
                div { class: "title", "{text::PROJECTS}" }
                div { class: "spacer" }
                button { class: "head-new", onclick: move |_| nav.sheet.set(Some(Sheet::NewProject)), Icon { glyph: Glyph::Plus } "{words::NEW}" }
            }
            div { class: "page", div { class: "column",
                if let Some(e) = (opening.error)() { div { class: "error", role: "alert", span { "{e}" } } }
                if all.is_empty() { Hello {} }
                if !all.projects.is_empty() {
                    input { class: "proj-find", r#type: "search", "aria-label": words::FIND_PROJECT, placeholder: words::FIND_PROJECT, autocapitalize: "none", spellcheck: "false", value: "{find}", oninput: move |e| find.set(e.value()) }
                }
                if none { p { class: "muted center", role: "status", "{strings::NO_RESULTS}" } }
                div { class: "proj-list",
                    for p in rows { ProjectRow { key: "{p.id}", ctx: ctx.clone(), page, project: p } }
                }
                if let Some(p) = loose { LooseSessions { key: "{p.id}", ctx: ctx.clone(), page, id: p.id.clone() } }
            } }
            Popups { ctx: ctx.clone(), page, shelf, opening }
        }
    }
}

/// For somebody who has not built anything yet.
#[component]
pub fn Hello() -> Element {
    rsx! {
        div { class: "code-hello",
            CodeIcon {}
            h2 { "{text::HELLO_TITLE}" }
            p { class: "muted", "{text::INTRO}" }
        }
    }
}

/// The sessions started without a project.
#[component]
fn LooseSessions(ctx: Ctx, page: Nav, id: String) -> Element {
    let mut nav = page;
    let held = id.clone();
    rsx! {
        div { id: "proj-{id}", class: "proj-list loose",
            div { class: "section-title loose-title",
                span { class: "grow", "{text::LOOSE_TALKS}" }
                button { class: "icon", "aria-label": "{words::PROJECT_OPTIONS}: {text::LOOSE_TALKS}", title: words::PROJECT_OPTIONS, onclick: move |_| nav.sheet.set(Some(Sheet::Project(held.clone()))), Icon { glyph: Glyph::DotsUp } }
            }
            SessionList { ctx, id: id.clone(), page, paged: true, on_open: move |()| {} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_are_found_by_name_and_by_folder() {
        let p = Project {
            id: "a".into(),
            name: "Coffee Shop".into(),
            root: "/storage/emulated/0/Documents/Kaffee".into(),
            auto: false,
            plan: false,
            session: 0,
            profile_id: None,
            updated_at: 0,
        };
        for typed in ["", "shop", "documents/kaf"] {
            assert!(fits(&p, typed), "{typed}");
        }
        assert!(!fits(&p, "tea") && !fits(&p, "emulated"));
        let shelf = Shelf {
            projects: Vec::new(),
            loose: Some(p),
        };
        assert!(!shelf.is_empty() && shelf.find("a").is_some() && shelf.find("b").is_none());
    }
}
