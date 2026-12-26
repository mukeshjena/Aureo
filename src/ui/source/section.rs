//! One repository: its line with the quick buttons, and under it the message box, the changes
//! and the commits.

use dioxus::prelude::*;

use super::changes::Changes;
use super::history::Graph;
use super::hub::OnHub;
use super::menu::RepoMenu;
use super::pulls::Pulls;
use super::work::{stays, use_git, Git, Help, Order, SIGNED};
use crate::agent::run;
use crate::git::hub::{account::token, browser};
use crate::git::read::Status;
use crate::git::strings as text;
use crate::state::session::{Nav, Sheet};
use crate::state::Ctx;
use crate::terminal::machine;
use crate::ui::components::feedback::skeleton::Skeleton;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::market::tools;

#[component]
pub fn RepoSection(
    ctx: Ctx,
    page: Nav,
    project: Option<String>,
    name: String,
    root: String,
    /// Read without git, so a closed section costs nothing.
    branch: String,
    start_open: bool,
) -> Element {
    let mut open = use_signal(|| start_open);
    let known = !branch.is_empty();
    let state = if known {
        branch.clone()
    } else {
        text::NOT_YET.to_string()
    };
    rsx! {
        section { class: if open() { "repo open" } else { "repo" },
            if open() {
                Opened { ctx, page, project, name, root, on_close: move |()| open.set(false) }
            } else {
                div { class: "repo-head",
                    button { class: "repo-main", "aria-expanded": "false", onclick: move |_| open.set(true),
                        span { class: "twist", Icon { glyph: Glyph::Chevron } }
                        Icon { glyph: Glyph::Database }
                        strong { "{name}" }
                        span { class: "repo-branch muted", if known { Icon { glyph: Glyph::Branch } } span { "{state}" } }
                    }
                }
            }
        }
    }
}

/// The section while it is open: only then git is asked.
#[component]
fn Opened(
    ctx: Ctx,
    page: Nav,
    project: Option<String>,
    name: String,
    root: String,
    on_close: EventHandler<()>,
) -> Element {
    let mut nav = page;
    // The agent may be changing files while this is on screen.
    let mut news = use_signal(|| (false, 0usize));
    let watched = project.clone();
    use_future(move || {
        let id = watched.clone().unwrap_or_default();
        async move {
            loop {
                let live = run::snapshot(&id).unwrap_or_default();
                if *news.peek() != (live.running, live.changed) {
                    news.set((live.running, live.changed));
                }
                tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
            }
        }
    });
    let git = use_git(&ctx, &root, news.into());
    let status = (git.status)();
    let menu = match (page.sheet)() {
        Some(Sheet::Repo(r, first)) if r == root => Some(first),
        _ => None,
    };
    // What waited for the sign-in goes on once there is one.
    let c_signed = ctx.clone();
    use_effect(move || {
        let _ = SIGNED();
        let waits = git.help.peek().clone();
        if let Some(Help::SignIn(order)) = waits {
            if !token(&c_signed).is_empty() {
                nav.sheet.set(None);
                git.order.call(order);
            }
        }
    });
    let mut show = {
        let root = root.clone();
        move |group: &'static str| nav.sheet.set(Some(Sheet::Repo(root.clone(), group)))
    };
    let (mut to_branch, mut to_all) = (show.clone(), show.clone());
    rsx! {
        div { class: "repo-head",
            button { class: "repo-main", "aria-expanded": "true", onclick: move |_| on_close.call(()),
                span { class: "twist open", Icon { glyph: Glyph::Chevron } }
                Icon { glyph: Glyph::Database }
                strong { "{name}" }
            }
            if let Some(s) = &status {
                Quick { git, status: s.clone(), on_publish: move |()| show("server") }
            }
            button { class: if (git.looking)() { "icon by-mouse turning" } else { "icon by-mouse" }, "data-refresh": "", "aria-busy": "{(git.looking)()}", "aria-label": text::CHECK, title: text::CHECK, onclick: move |_| if !*git.looking.peek() { git.order.call(Order::Refresh) }, Icon { glyph: Glyph::Rotate } }
            if status.is_some() { button { class: "icon", "aria-label": text::OPTIONS, title: text::OPTIONS, onclick: move |_| to_all(""), Icon { glyph: Glyph::DotsUp } } }
        }
        if let Some(s) = &status {
            button { class: "repo-on", "aria-label": "{text::ON_BRANCH} {s.branch}", title: text::BRANCHES, onclick: move |_| to_branch("branch"),
                Icon { glyph: Glyph::Branch }
                small { "{text::ON_BRANCH}" }
                strong { if s.branch.is_empty() { "{text::NOT_ON_BRANCH}" } else { "{s.branch}" } }
                Icon { glyph: Glyph::ChevronDown }
            }
        }
        if (git.busy)() { div { class: "repo-busy", role: "status", "aria-label": text::WORKING } }
        // An open merge says so itself, next to what can be done about it.
        if !(status.as_ref().is_some_and(|s| s.merging) && (git.why)().as_deref() == Some(text::CONFLICTS)) { Wrong { ctx: ctx.clone(), git, page } }
        if let Some(s) = status {
            Pulls { ctx: ctx.clone(), git, status: s.clone(), page }
            OnHub { ctx: ctx.clone(), git, status: s.clone(), page, project: project.clone(), root: root.clone() }
            div { class: "repo-body",
                Changes { ctx: ctx.clone(), git, status: s.clone(), page, project: project.clone(), root: root.clone() }
                Graph { git, status: s.clone(), name: name.clone(), root: root.clone(), page }
            }
            if let Some(first) = menu { RepoMenu { ctx, page, git, status: s, name, project, first } }
        } else if (git.looked)() {
            Nothing { git }
        } else {
            Skeleton { rows: 4 }
        }
    }
}

/// What went wrong last, with the way out of it.
#[component]
pub fn Wrong(ctx: Ctx, git: Git, page: Nav) -> Element {
    let mut nav = page;
    let why = (git.why)().filter(|w| w != text::NEEDS_FOLDER && w != text::NOT_INSTALLED);
    let Some(why) = why else {
        return rsx! {};
    };
    let busy = (git.busy)();
    let first = why == text::SIGN_IN_FIRST;
    rsx! {
        div { class: if first { "repo-note" } else { "error repo-wrong" }, role: "alert",
            if first { Icon { glyph: Glyph::User } }
            span { class: "grow", if first { strong { "{why}" } small { "{text::SIGN_IN_WHY}" } } else { "{why}" } }
            match (git.help)() {
                Some(Help::SignIn(order)) => rsx! {
                    button { class: "link-btn", onclick: move |_| { browser::begin(&ctx); nav.sheet.set(Some(Sheet::Source)); }, "{text::SIGN_IN}" }
                    if first && stays(&order) { button { class: "link-btn quiet", disabled: busy, onclick: move |_| git.order.call(Order::Alone(Box::new(order.clone()))), "{text::WITHOUT_HUB}" } }
                },
                Some(Help::Behind) => rsx! { button { class: "outline", disabled: busy, onclick: move |_| git.order.call(Order::Sync), Icon { glyph: Glyph::Sync } "{text::PULL_PUSH}" } },
                None => rsx! {},
            }
        }
    }
}

/// Publishing or bringing both sides together, whichever fits.
#[component]
fn Quick(git: Git, status: Status, on_publish: EventHandler<()>) -> Element {
    let s = status;
    if s.fresh || s.detached {
        return rsx! {};
    }
    let far = match (s.behind, s.ahead) {
        (0, 0) => String::new(),
        (b, 0) => format!("{b}\u{2193}"),
        (0, a) => format!("{a}\u{2191}"),
        (b, a) => format!("{b}\u{2193} {a}\u{2191}"),
    };
    let known = (git.remote)().is_some();
    rsx! {
        if s.upstream.is_some() {
            button { class: "icon repo-sync", disabled: (git.busy)(), "aria-label": text::SYNC, title: "{text::SYNC}: {text::SYNC_HINT}", onclick: move |_| git.order.call(Order::Sync),
                Icon { glyph: Glyph::Sync } if !far.is_empty() { small { "{far}" } } }
        } else {
            button { class: "icon", disabled: (git.busy)(), "aria-label": text::PUBLISH_BRANCH, title: text::PUBLISH_BRANCH, onclick: move |_| if known { git.order.call(Order::Push) } else { on_publish.call(()) }, Icon { glyph: Glyph::CloudUp } }
        }
    }
}

/// No repository yet, or no git.
#[component]
fn Nothing(git: Git) -> Element {
    let ready = machine::ready();
    let why = (git.why)();
    let folder = why.as_deref() != Some(text::NEEDS_FOLDER);
    let missing = !ready || why.as_deref() == Some(text::NOT_INSTALLED);
    rsx! {
        div { class: "git-none",
            if !folder {
                p { class: "muted", "{text::NEEDS_FOLDER}" }
            } else if missing {
                AddGit { on_look: move |()| git.order.call(Order::Look) }
            } else {
                p { class: "muted", "{text::NO_REPO_HINT}" }
                button { class: "primary", disabled: (git.busy)(), onclick: move |_| git.order.call(Order::Start), Icon { glyph: Glyph::Branch } "{text::START}" }
            }
        }
    }
}

/// Adds git to the app's terminal; `on_look` runs now and then until it is there.
#[component]
pub fn AddGit(on_look: EventHandler<()>) -> Element {
    let mut adding = use_signal(|| false);
    use_future(move || async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            if adding() && machine::ready() {
                on_look.call(());
            }
        }
    });
    rsx! {
        if adding() {
            p { class: "muted", role: "status", "{text::INSTALLING}" }
            tools::Preparing {}
        } else if cfg!(target_os = "android") && machine::possible() {
            p { class: "muted", "{text::INSTALL_HINT}" }
            button { class: "primary", onclick: move |_| { adding.set(true); tools::add("git"); }, Icon { glyph: Glyph::Download } "{text::INSTALL}" }
        } else {
            p { class: "muted", "{text::NOT_INSTALLED}" }
            button { class: "outline", onclick: move |_| crate::ui::open_outside(text::GIT_LINK), "{text::INSTALL}" }
        }
    }
}
