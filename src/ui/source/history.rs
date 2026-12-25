//! The commits of the current branch, and what each of them changed.

use dioxus::prelude::*;

use super::work::{Git, Order};
use crate::git::read::{Commit, Status, PAGE};
use crate::git::strings as text;
use crate::markdown::code_block::copy_to_clipboard;
use crate::state::now_secs;
use crate::state::session::{Nav, Sheet};
use crate::ui::code::session::entry::{Counts, DiffView, PathName};
use crate::ui::code::sheets::talks::ago;
use crate::ui::components::feedback::skeleton::{Shape, Skeleton};
use crate::ui::components::icon::{Glyph, Icon};

/// Files of a commit drawn at most.
const FILES: usize = 120;

/// The files of one commit.
#[component]
fn Opened(git: Git, commit: Commit, last: bool) -> Element {
    let mut open = use_signal(|| None::<String>);
    let hash = commit.hash.clone();
    let what = use_resource(move || {
        let (hash, repo) = (hash.clone(), (git.repo)());
        async move {
            match repo {
                Some(r) => r.commit_of(&hash).await,
                None => Err(text::NO_REPO.into()),
            }
        }
    });
    let (copy, back) = (commit.hash.clone(), commit.hash.clone());
    rsx! {
        div { class: "git-open",
            match what.read().as_ref() {
                None => rsx! { Skeleton { rows: 6, shape: Shape::Code } },
                Some(Err(e)) => rsx! { p { class: "muted", "{e}" } },
                Some(Ok((body, files))) => rsx! {
                    if !body.is_empty() { p { class: "git-body", "{body}" } }
                    for f in files.iter().take(FILES) {
                        {
                            let shown = open.read().as_deref() == Some(f.path.as_str());
                            let path = f.path.clone();
                            rsx! {
                                button { key: "{f.path}", class: "git-name", "aria-expanded": "{shown}", onclick: move |_| open.set((!shown).then(|| path.clone())),
                                    PathName { path: f.path.clone() }
                                    Counts { added: f.added as u64, removed: f.removed as u64 }
                                    Icon { glyph: Glyph::ChevronDown }
                                }
                                if shown {
                                    if f.text.is_empty() { p { class: "muted", "{text::NO_TEXT}" } } else { DiffView { diff: f.text.clone() } }
                                }
                            }
                        }
                    }
                },
            }
            div { class: "git-acts",
                button { class: "outline", onclick: move |_| { copy_to_clipboard(&copy); crate::ui::copied(); }, Icon { glyph: Glyph::Copy } "{text::COPY_HASH}" }
                button { class: "outline", disabled: (git.busy)(), onclick: move |_| git.order.call(Order::Revert(back.clone())), Icon { glyph: Glyph::RotateLeft } "{text::REVERT}" }
                if last { button { class: "outline", disabled: (git.busy)(), onclick: move |_| git.order.call(Order::Uncommit), Icon { glyph: Glyph::RotateLeft } "{text::UNCOMMIT}" } }
            }
        }
    }
}

/// The line over the commits, with what is done with the server.
#[component]
fn Head(
    git: Git,
    status: Status,
    name: String,
    open: Signal<bool>,
    on_branch: EventHandler<()>,
) -> Element {
    let mut open = open;
    let busy = (git.busy)();
    let far = (git.remote)().is_some();
    let up = status.upstream.is_some();
    rsx! {
        div { class: "repo-line",
            button { class: "repo-fold", "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                span { class: if open() { "twist open" } else { "twist" }, Icon { glyph: Glyph::Chevron } } "{text::GRAPH}" small { class: "muted", "{name}" } }
            if open() {
                button { class: "icon", "aria-label": text::BRANCHES, title: text::BRANCHES, onclick: move |_| on_branch.call(()), Icon { glyph: Glyph::Branch } }
                if far {
                    button { class: "icon", disabled: busy, "aria-label": text::FETCH, title: text::FETCH, onclick: move |_| git.order.call(Order::Fetch), Icon { glyph: Glyph::CloudDown } }
                    button { class: "icon", disabled: busy || !up, "aria-label": text::PULL, title: text::PULL, onclick: move |_| git.order.call(Order::Pull), Icon { glyph: Glyph::ArrowDown } }
                    button { class: "icon", disabled: busy || status.fresh || status.detached, "aria-label": text::PUSH, title: text::PUSH, onclick: move |_| git.order.call(Order::Push), Icon { glyph: Glyph::ArrowUp } }
                }
            }
        }
    }
}

#[component]
pub fn Graph(git: Git, status: Status, name: String, root: String, page: Nav) -> Element {
    let mut nav = page;
    let shown = use_signal(|| true);
    let mut pages = use_signal(|| 1usize);
    let mut open = use_signal(|| None::<String>);
    let list = use_resource(move || {
        let (repo, _, n) = ((git.repo)(), (git.turn)(), pages());
        let fresh = git.status.peek().as_ref().is_none_or(|s| s.fresh);
        async move {
            let mut all = Vec::new();
            let Some(r) = repo.filter(|_| !fresh) else {
                return Ok(all);
            };
            for i in 0..n {
                let next = r.commits(i * PAGE).await?;
                let end = next.len() < PAGE;
                all.extend(next);
                if end {
                    break;
                }
            }
            Ok::<_, String>(all)
        }
    });
    let now = now_secs();
    // Only a commit nobody else has yet, and that is not the first, is taken back.
    let own = status.upstream.is_none() || status.ahead > 0;
    rsx! {
        Head { git, status: status.clone(), name, open: shown, on_branch: move |()| nav.sheet.set(Some(Sheet::Repo(root.clone(), "branch"))) }
        if shown() {
            match list.read().as_ref() {
                None => rsx! { Skeleton { rows: 5 } },
                Some(Err(e)) => rsx! { p { class: "muted center", "{e}" } },
                Some(Ok(all)) if all.is_empty() => rsx! { p { class: "muted git-pad", "{text::NO_COMMITS}" } },
                Some(Ok(all)) => rsx! {
                    div { class: "git-log",
                        for (i, c) in all.iter().enumerate() {
                            {
                                let unfolded = open.read().as_deref() == Some(c.hash.as_str());
                                let hash = c.hash.clone();
                                let waits = status.upstream.is_some() && i < status.ahead as usize;
                                rsx! {
                                    div { key: "{c.hash}", class: match (i, waits) { (0, _) => "git-commit head", (_, true) => "git-commit waits", _ => "git-commit" },
                                        button { class: "git-row", "aria-expanded": "{unfolded}", title: "{c.subject}\n{c.author}, {ago(c.when, now)}, {c.short}", onclick: move |_| open.set((!unfolded).then(|| hash.clone())),
                                            span { class: "git-dot" }
                                            span { class: "git-subject", "{c.subject}" }
                                            for r in c.refs.iter().take(3) {
                                                RefMark { key: "{r}", name: r.clone() }
                                            }
                                            small { class: "muted", "{c.author}" }
                                        }
                                        if unfolded {
                                            p { class: "git-when muted", "{c.author} \u{b7} {ago(c.when, now)} \u{b7} " code { "{c.short}" } }
                                            Opened { git, commit: c.clone(), last: i == 0 && own && all.len() > 1 }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if all.len() == pages() * PAGE { button { class: "link-btn", onclick: move |_| pages += 1, "{text::MORE}" } }
                },
            }
        }
    }
}

/// A branch or tag that stands at a commit.
#[component]
fn RefMark(name: String) -> Element {
    let tag = name.strip_prefix("tag: ");
    let far = name.strip_prefix("origin/");
    let glyph = match (tag, far) {
        (Some(_), _) => Glyph::Tag,
        (_, Some(_)) => Glyph::Cloud,
        _ => Glyph::Branch,
    };
    let class = if tag.is_some() || name.contains('/') {
        "git-ref far"
    } else {
        "git-ref"
    };
    let shown = tag.or(far).unwrap_or(&name).to_string();
    rsx! { span { class, Icon { glyph } span { "{shown}" } } }
}
