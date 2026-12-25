//! Everything that can be done with one repository, in groups, on the right side of the screen.

pub mod branches;
pub mod enter;
pub mod server;
mod shelf;

use dioxus::prelude::*;

use super::section::Wrong;
use super::work::{Git, Order};
use crate::git::read::Status;
use crate::git::strings as text;
use crate::state::session::{Nav, Page};
use crate::state::Ctx;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::{action, Group, SideFrame};
use shelf::{Stashes, Tags};

/// The commands that ran and what git said to them.
#[component]
pub fn Output() -> Element {
    let mut lines = use_signal(crate::git::printed);
    use_future(move || async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            let now = crate::git::printed();
            if *lines.peek() != now {
                lines.set(now);
            }
        }
    });
    let all = lines.read();
    rsx! {
        if all.is_empty() { p { class: "muted git-pad", "{text::NO_OUTPUT}" } } else {
            pre { class: "git-output", tabindex: "0", for (i, l) in all.iter().rev().take(120).enumerate() { span { key: "{i}", class: if l.starts_with('>') { "ran" } else { "" }, "{l}" } } }
        }
    }
}

/// A row that asks once more before it does something that cannot be undone.
#[component]
pub fn Sure(
    glyph: Glyph,
    label: String,
    sure: String,
    off: bool,
    on_yes: EventHandler<()>,
) -> Element {
    let mut asked = use_signal(|| false);
    rsx! {
        button { class: "sheet-row danger-row", disabled: off, onclick: move |_| if asked() { asked.set(false); on_yes.call(()); } else { asked.set(true) },
            Icon { glyph } span { if asked() { "{sure}" } else { "{label}" } } }
    }
}

/// A field for a name with its button.
#[component]
pub fn NameRow(
    label: String,
    button: String,
    off: bool,
    #[props(default)] any: bool,
    on_name: EventHandler<String>,
) -> Element {
    let mut name = use_signal(String::new);
    let typed = name.read().trim().to_string();
    let bad = !any && !typed.is_empty() && crate::git::work::bad_branch(&typed);
    rsx! {
        div { class: "rename-row",
            input { "aria-label": "{label}", placeholder: "{label}", value: "{name}", maxlength: "100", autocapitalize: "none", spellcheck: "false", oninput: move |e| name.set(e.value()) }
            button { class: "solid", disabled: off || bad || (typed.is_empty() && !any), onclick: move |_| { let n = name.peek().trim().to_string(); name.set(String::new()); on_name.call(n); }, "{button}" }
        }
        if bad { p { class: "muted git-pad", "{text::BAD_NAME}" } }
    }
}

#[component]
pub fn RepoMenu(
    ctx: Ctx,
    page: Nav,
    git: Git,
    status: Status,
    name: String,
    project: Option<String>,
    /// The group that is unfolded.
    first: &'static str,
) -> Element {
    let mut nav = page;
    let busy = (git.busy)();
    let far = (git.remote)().is_some();
    let up = status.upstream.is_some();
    let still = status.fresh || status.detached;
    let does = move |glyph: Glyph, label: &'static str, order: Order, off: bool| {
        rsx! {
            button { key: "{label}", class: "sheet-row", disabled: busy || off, onclick: move |_| git.order.call(order.clone()), Icon { glyph } span { "{label}" } }
        }
    };
    let s = status.clone();
    rsx! {
        SideFrame { page, title: name.clone(),
            div { class: "git",
                Wrong { ctx: ctx.clone(), git, page }
                if let Some(id) = project { {action(Glyph::Code, text::OPEN_CODE, move |_| { nav.sheet.set(None); nav.project.set(Some(id.clone())); nav.set(Page::Code); })} }
                Group { title: text::SERVER.to_string(), glyph: Glyph::Sync, start_open: first.is_empty(),
                    {does(Glyph::Sync, text::SYNC, Order::Sync, !far || still)}
                    {does(Glyph::ArrowDown, text::PULL, Order::Pull, !up)}
                    {does(Glyph::ArrowDown, text::PULL_REBASE, Order::PullRebase, !up)}
                    {does(Glyph::ArrowUp, text::PUSH, Order::Push, !far || still)}
                    {does(Glyph::CloudDown, text::FETCH, Order::Fetch, !far)}
                    Sure { glyph: Glyph::ArrowUp, label: text::PUSH_OVER, sure: text::PUSH_OVER_SURE, off: busy || !up, on_yes: move |()| git.order.call(Order::PushOver) }
                }
                Group { title: text::BRANCH.to_string(), glyph: Glyph::Branch, start_open: first == "branch",
                    branches::Branches { git, status: s.clone() }
                    if !still { NameRow { label: text::RENAME_BRANCH, button: text::SAVE, off: busy, on_name: move |n| git.order.call(Order::RenameBranch(n)) } }
                }
                Group { title: text::CHANGES.to_string(), glyph: Glyph::File, start_open: false,
                    {does(Glyph::RotateLeft, text::UNCOMMIT, Order::Uncommit, status.fresh || (up && status.ahead == 0))}
                    Sure { glyph: Glyph::Trash, label: text::DISCARD_ALL, sure: text::DISCARD_ALL_SURE, off: busy || status.files.is_empty(), on_yes: move |()| git.order.call(Order::DiscardAll) }
                }
                Group { title: text::STASH.to_string(), glyph: Glyph::Archive, start_open: false, Stashes { git, status: s.clone() } }
                Group { title: text::TAGS.to_string(), glyph: Glyph::Tag, start_open: false, Tags { git, status: s.clone() } }
                Group { title: text::REMOTE.to_string(), glyph: Glyph::Globe, start_open: first == "server",
                    server::Server { ctx: ctx.clone(), git, status: s.clone(), name: name.clone() }
                    if far { Sure { glyph: Glyph::Trash, label: text::DROP_REMOTE, sure: text::DROP_REMOTE_SURE, off: busy, on_yes: move |()| git.order.call(Order::DropRemote) } }
                }
                Group { title: text::OUTPUT.to_string(), glyph: Glyph::Terminal, start_open: false, Output {} }
            }
        }
    }
}
