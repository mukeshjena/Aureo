//! One project of the list with its side panel, and the popup for a new one.

use dioxus::prelude::*;

use super::create::{create, folder_name, free_name, home, place};
use super::opening::{Opening, Wish};
use super::shelf::card::PathLine;
use crate::config::{code_strings as text, strings, terminal_strings, work_strings as words};
use crate::state::session::{Nav, Page, Sheet};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{self, Project};
use crate::terminal::machine;
use crate::ui::code::moves::shell_here;
use crate::ui::code::sheets::talks::{ago, new_session, use_active, SessionList};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::{action, SheetFrame, SideFrame};
use crate::ui::source::menu::Sure;

/// A colour that stays with a name.
fn hue(name: &str) -> u32 {
    name.bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into()))
        % 360
}

/// A project of the page with all of them; its sessions unfold below it. A swipe to the left
/// shows the way to take it off the list.
#[component]
pub fn ProjectRow(ctx: Ctx, page: Nav, project: Project) -> Element {
    let mut nav = page;
    let p = project;
    let active = use_active(&p.id);
    let first: String = p
        .name
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .collect();
    let mut unfolded = use_signal(|| false);
    let (open, more, held, drop) = (p.id.clone(), p.id.clone(), p.id.clone(), p.id.clone());
    rsx! {
        div { id: "proj-{p.id}", class: "proj-item",
            div { class: "swipe",
                div { class: "proj", oncontextmenu: move |e| { e.prevent_default(); nav.sheet.set(Some(Sheet::Project(held.clone()))); },
                    button { class: "icon unfold", "aria-label": "{text::SHOW_TALKS} {p.name}", title: "{text::SHOW_TALKS} {p.name}", "aria-expanded": "{unfolded()}", onclick: move |_| unfolded.toggle(),
                        Icon { glyph: if unfolded() { Glyph::ChevronDown } else { Glyph::Chevron } } }
                    button { class: "proj-main", title: "{p.name}", onclick: move |_| nav.project.set(Some(open.clone())),
                        span { class: "tile", style: "--h: {hue(&p.name)}", "{first}" }
                        span { class: "grow", strong { dir: "auto", "{p.name}" } PathLine { root: p.root.clone(), before: ago(p.updated_at, now_secs()) } }
                        if !active.read().is_empty() { span { class: "run-pill", span { class: "pulse" } span { "{text::RUNNING}" } } }
                    }
                    button { class: "icon", "aria-label": "{words::PROJECT_OPTIONS}: {p.name}", title: words::PROJECT_OPTIONS, onclick: move |_| nav.sheet.set(Some(Sheet::Project(more.clone()))), Icon { glyph: Glyph::DotsUp } }
                }
                div { class: "swipe-actions",
                    button { class: "act danger", "aria-label": "{words::REMOVE}: {p.name}", onclick: move |_| nav.sheet.set(Some(Sheet::DropProject(drop.clone()))), Icon { glyph: Glyph::Trash } "{words::REMOVE_SHORT}" }
                }
            }
            if unfolded() { SessionList { ctx: ctx.clone(), id: p.id.clone(), page, paged: true, on_open: move |()| {} } }
        }
    }
}

/// Everything that can be done with a project without opening it.
#[component]
pub fn ProjectMenu(
    ctx: Ctx,
    page: Nav,
    project: Project,
    on_remove: EventHandler<String>,
) -> Element {
    let mut nav = page;
    let p = project;
    let mut name = use_signal(|| p.name.clone());
    let renamed = !name.read().trim().is_empty() && name.read().trim() != p.name;
    let (c_name, c_shell, c_new) = (ctx.clone(), ctx.clone(), ctx.clone());
    let id_new = p.id.clone();
    let (id_open, id_git, id_shell, id_out) =
        (p.id.clone(), p.id.clone(), p.id.clone(), p.id.clone());
    let old = p.clone();
    rsx! {
        SideFrame { page, title: p.name.clone(),
            div { class: "rename-row",
                input { "aria-label": text::PROJECT_NAME, value: "{name}", maxlength: "60", oninput: move |e| name.set(e.value()) }
                if renamed {
                    button { class: "solid", onclick: move |_| {
                        let next = Project { name: name.peek().trim().to_string(), ..old.clone() };
                        let _ = code::update(&c_name.db, &c_name.owner_id, &next);
                        nav.version += 1;
                    }, "{strings::SAVE}" }
                }
            }
            p { class: "muted where", "{place(&p.root)}" }
            div { class: "side-block",
                {action(Glyph::Compose, text::NEW_TALK, move |_| { nav.sheet.set(None); new_session(&c_new, nav, &id_new); })}
                {action(Glyph::Code, words::OPEN, move |_| { nav.sheet.set(None); nav.project.set(Some(id_open.clone())); })}
                {action(Glyph::Branch, crate::git::strings::SOURCE_CONTROL, move |_| { nav.sheet.set(None); nav.project.set(Some(id_git.clone())); nav.set(Page::Source); })}
                {action(Glyph::Terminal, terminal_strings::TERMINAL, move |_| { nav.sheet.set(None); shell_here(&c_shell, &id_shell, nav); })}
            }
            div { class: "side-block",
                Sure { glyph: Glyph::Close, label: words::REMOVE, sure: words::REMOVE_SURE, off: false, on_yes: move |()| on_remove.call(id_out.clone()) }
            }
        }
    }
}

/// The name of a new project, and where it goes.
#[component]
pub fn NewProject(ctx: Ctx, page: Nav, taken: Vec<String>, opening: Opening) -> Element {
    let mut nav = page;
    let _ = (opening.allowed)();
    let mut name = use_signal(String::new);
    let mut wrong = use_signal(|| None::<String>);
    let free = free_name(&taken);
    let dir = home(&ctx);
    let shared = !cfg!(target_os = "android") || machine::sees_files();
    let shown = match (cfg!(target_os = "android"), shared) {
        (true, false) => words::IN_APP.to_string(),
        _ => place(&dir.to_string_lossy()),
    };
    let hint = free.clone();
    let make = use_callback(move |()| {
        let typed = folder_name(&name.peek());
        let title = if typed.is_empty() {
            free.clone()
        } else {
            typed
        };
        match create(&ctx, &home(&ctx).to_string_lossy(), &title, true) {
            Ok(id) => {
                nav.sheet.set(None);
                nav.project.set(Some(id));
            }
            Err(e) => wrong.set(Some(e)),
        }
    });
    rsx! {
        SheetFrame { page, title: text::NEW_PROJECT.to_string(), form: true,
            div { class: "new-project",
                input { class: "field", "aria-label": text::PROJECT_NAME, placeholder: "{hint}", value: "{name}", maxlength: "60",
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    oninput: move |e| name.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { e.prevent_default(); make.call(()); } }
                p { class: "muted", "{words::WHERE} " b { "{shown}" } }
                if !shared {
                    p { class: "muted", "{words::IN_APP_HINT} " button { class: "link-btn", onclick: move |_| opening.choose.call(Wish::Access), "{words::ALLOW_FILES}" } }
                }
                if let Some(e) = wrong() { div { class: "error", role: "alert", span { "{e}" } } }
                button { class: "primary", onclick: move |_| make.call(()), "{words::CREATE}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::hue;

    #[test]
    fn a_name_keeps_its_colour() {
        assert_eq!(hue("Shop"), hue("Shop"));
        assert!(hue("Shop") < 360 && hue("Shop") != hue("Notes"));
    }
}
