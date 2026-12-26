//! Source control: the repositories of the open project, or of every project, each with its
//! message box, its changes and its commits.

mod changes;
pub mod clone;
mod history;
mod hub;
pub mod menu;
mod pulls;
mod section;
pub mod work;

use std::path::PathBuf;

use dioxus::prelude::*;

use crate::config::strings;
use crate::git::{more::head_of, strings as text, Repo};
use crate::state::session::{Nav, Page, Sheet};
use crate::state::Ctx;
use crate::storage::repos::code;
use crate::terminal::machine;
use crate::ui::code::projects::create::listed;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::SourceIcon;
use crate::ui::layout::shell::PhoneView;
use crate::ui::sheets::{Group, SideFrame};
pub use work::{folder_of, use_git, GitLine};
use work::{BACK, SIGNED};

/// One repository on the page.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    /// The project it belongs to; work trees have none.
    project: Option<String>,
    name: String,
    root: String,
    branch: String,
}

fn places(ctx: &Ctx) -> Vec<Place> {
    let all = code::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    listed(all, |id| code::has_entries(&ctx.db, &ctx.owner_id, id))
        .into_iter()
        .map(|p| Place {
            branch: folder_of(&p.root)
                .and_then(|d| head_of(&d))
                .unwrap_or_default(),
            project: Some(p.id),
            name: p.name,
            root: p.root,
        })
        .collect()
}

/// Other folders the repository in `root` is checked out in.
async fn trees(root: String) -> Vec<Place> {
    let Some(dir) = folder_of(&root).filter(|_| machine::ready()) else {
        return Vec::new();
    };
    let Ok(Some(repo)) = Repo::open(&dir).await else {
        return Vec::new();
    };
    let same = |a: &PathBuf| a.canonicalize().ok() == dir.canonicalize().ok();
    let all = repo.trees().await.into_iter();
    all.filter(|(d, _)| d.is_dir() && !same(d))
        .map(|(d, branch)| Place {
            project: None,
            name: d
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            root: d.to_string_lossy().into_owned(),
            branch,
        })
        .collect()
}

#[component]
pub fn SourcePage(ctx: Ctx, view: Signal<PhoneView>, page: Nav) -> Element {
    let mut nav = page;
    // The folded ones show their branch too.
    let mut turn = use_signal(|| 0u32);
    let _ = ((page.version)(), turn(), BACK());
    let open = (page.project)();
    let all = places(&ctx);
    let (mine, others): (Vec<Place>, Vec<Place>) = all
        .into_iter()
        .partition(|p| open.is_some() && p.project == open);
    let root = mine.first().map(|p| p.root.clone()).unwrap_or_default();
    let more = use_resource(use_reactive((&root,), |(root,)| trees(root)));
    let trees = more.read().clone().unwrap_or_default();
    let nothing = mine.is_empty() && others.is_empty();
    let single = open.is_some() || others.len() == 1;
    rsx! {
        main { class: "main source",
            header { class: "header more-head",
                if open.is_some() {
                    button { class: "icon", "aria-label": strings::BACK, onclick: move |_| nav.back(), Icon { glyph: Glyph::ArrowLeft } }
                } else {
                    button { class: "icon menu-btn", "aria-label": strings::MENU, onclick: move |_| view.set(PhoneView::List), Icon { glyph: Glyph::Menu } }
                }
                div { class: "title", "{text::SOURCE_CONTROL}" }
                div { class: "spacer" }
                button { class: "icon", "aria-label": text::OPTIONS, title: text::OPTIONS, onclick: move |_| nav.sheet.set(Some(Sheet::Source)), Icon { glyph: Glyph::DotsUp } }
            }
            div { class: "page", "data-pull": "", div { class: "column",
                button { hidden: true, "data-refresh": "", onclick: move |_| turn += 1 }
                if nothing {
                    div { class: "code-hello",
                        SourceIcon {}
                        h2 { "{text::SOURCE_CONTROL}" }
                        p { class: "muted", "{text::NO_PROJECTS}" }
                        button { class: "primary", onclick: move |_| nav.set(Page::Code), "{crate::config::code_strings::NEW_PROJECT}" }
                    }
                }
                for p in mine.into_iter().chain(trees) {
                    section::RepoSection { key: "{p.root}", ctx: ctx.clone(), page, start_open: p.project.is_some(), project: p.project, name: p.name, root: p.root, branch: p.branch }
                }
                if !others.is_empty() {
                    if open.is_some() { div { class: "section-title", "{text::OTHER_PROJECTS}" } }
                    for p in others {
                        section::RepoSection { key: "{p.root}", ctx: ctx.clone(), page, start_open: single && open.is_none(), project: p.project, name: p.name, root: p.root, branch: p.branch }
                    }
                }
            } }
            if (page.sheet)() == Some(Sheet::Source) { PageMenu { ctx: ctx.clone(), page } }
        }
    }
}

/// The account, and what git said lately.
#[component]
fn PageMenu(ctx: Ctx, page: Nav) -> Element {
    let turn = use_signal(|| 0u32);
    let c_lab = ctx.clone();
    let _ = SIGNED();
    rsx! {
        SideFrame { page, title: text::SOURCE_CONTROL.to_string(),
            div { class: "git",
                Group { title: text::HUB.to_string(), glyph: Glyph::User, start_open: true, menu::server::Account { ctx, turn } }
                Group { title: "GitLab".to_string(), glyph: Glyph::User, start_open: false, menu::server::Lab { ctx: c_lab, turn } }
                Group { title: text::OUTPUT.to_string(), glyph: Glyph::Terminal, start_open: true, menu::Output {} }
            }
        }
    }
}
