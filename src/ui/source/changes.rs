//! The message box with its button, and the files that differ from the last commit.

use std::collections::BTreeSet;

use dioxus::prelude::*;

use super::work::{words::write_message, Git, Order, Then};
use crate::agent::run;
use crate::git::read::{Change, Mark, Status};
use crate::git::strings as text;
use crate::state::session::{drafts, Nav, Page, Sheet};
use crate::state::Ctx;
use crate::storage::repos::code;
use crate::ui::code::session::entry::{DiffView, PathName};
use crate::ui::components::feedback::skeleton::{Shape, Skeleton};
use crate::ui::components::file_icon::FileIcon;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::Popup;

/// Files drawn at most; a commit still takes all of them.
const DRAWN: usize = 300;

/// Letter and class of a change.
fn mark(m: Mark) -> (&'static str, &'static str, &'static str) {
    match m {
        Mark::New => ("A", "new", "added"),
        Mark::Edited => ("M", "edited", "changed"),
        Mark::Deleted => ("D", "gone", "deleted"),
        Mark::Renamed => ("R", "edited", "renamed"),
        Mark::Conflict => ("!", "clash", "in conflict"),
    }
}

/// What changed in one file, and taking it back.
#[component]
fn Opened(git: Git, change: Change, fresh: bool) -> Element {
    let mut sure = use_signal(|| false);
    let c = change.clone();
    let diff = use_resource(move || {
        let (c, repo, _) = (c.clone(), (git.repo)(), (git.turn)());
        async move {
            match repo {
                Some(r) => r.diff(&c, fresh).await,
                None => Err(text::NO_REPO.into()),
            }
        }
    });
    rsx! {
        div { class: "git-open",
            match diff.read().as_ref() {
                None => rsx! { Skeleton { rows: 6, shape: Shape::Code } },
                Some(Err(e)) => rsx! { p { class: "muted", "{e}" } },
                Some(Ok(d)) if d.trim().is_empty() => rsx! { p { class: "muted", "{text::NO_TEXT}" } },
                Some(Ok(d)) => rsx! { DiffView { diff: d.clone() } },
            }
            div { class: "git-acts",
                if sure() {
                    span { class: "muted grow", "{text::DISCARD_ASK}" }
                    button { class: "outline", onclick: move |_| sure.set(false), "{text::KEEP}" }
                    button { class: "danger", disabled: (git.busy)(), onclick: move |_| { sure.set(false); git.order.call(Order::Discard(change.clone())); }, "{text::DISCARD_YES}" }
                } else {
                    button { class: "outline", onclick: move |_| sure.set(true), Icon { glyph: Glyph::RotateLeft } "{text::DISCARD}" }
                }
            }
        }
    }
}

/// The big button: committing in several ways, or bringing the server in step when there is
/// nothing to commit.
#[component]
fn Act(
    git: Git,
    status: Status,
    /// What a commit still needs; `None` when it can go.
    missing: Option<&'static str>,
    on_commit: EventHandler<(bool, Then)>,
    on_publish: EventHandler<()>,
) -> Element {
    let mut open = use_signal(|| false);
    let busy = (git.busy)();
    let s = status;
    if s.files.is_empty() && !s.fresh && !s.detached && !s.merging {
        if s.upstream.is_none() {
            let known = (git.remote)().is_some();
            return rsx! {
                button { class: "primary repo-act", disabled: busy, onclick: move |_| if known { git.order.call(Order::Push) } else { on_publish.call(()) }, Icon { glyph: Glyph::CloudUp } "{text::PUBLISH_BRANCH}" }
            };
        }
        if s.ahead + s.behind > 0 {
            return rsx! {
                button { class: "primary repo-act", disabled: busy, onclick: move |_| git.order.call(Order::Sync), Icon { glyph: Glyph::Sync } "{text::SYNC}"
                    if s.behind > 0 { " {s.behind}\u{2193}" } if s.ahead > 0 { " {s.ahead}\u{2191}" } }
            };
        }
    }
    let ways = [
        (text::COMMIT, "", Glyph::Check, false, Then::Stay, true),
        (
            text::COMMIT_PUSH,
            "",
            Glyph::ArrowUp,
            false,
            Then::Push,
            !s.detached,
        ),
        (
            text::COMMIT_SYNC,
            text::SYNC_HINT,
            Glyph::Sync,
            false,
            Then::Sync,
            s.upstream.is_some(),
        ),
        (
            text::AMEND,
            text::AMEND_HINT,
            Glyph::Edit,
            true,
            Then::Stay,
            !s.fresh,
        ),
    ];
    // A press always leads somewhere: to the commit, or to what it still needs.
    let commit = move |amend: bool, then: Then| match missing {
        // An amended commit keeps its old message.
        Some(what) if !(amend && what == text::NEED_MESSAGE) => crate::ui::toast(what),
        _ => on_commit.call((amend, then)),
    };
    rsx! {
        div { class: if busy || missing.is_some() { "repo-split off" } else { "repo-split" },
            button { class: "repo-act", disabled: busy, onclick: move |_| commit(false, Then::Stay), Icon { glyph: Glyph::Check } "{text::COMMIT}" }
            button { class: "repo-more", disabled: busy, "aria-label": text::HOW, title: text::HOW, "aria-expanded": "{open()}", onclick: move |_| open.toggle(), Icon { glyph: Glyph::ChevronDown } }
        }
        if open() {
            Popup { label: text::HOW, on_close: move |()| open.set(false),
                for (label, hint, glyph, amend, then, may) in ways {
                    button { key: "{label}", class: "menu-row", disabled: !may, onclick: move |_| { open.set(false); commit(amend, then); },
                        Icon { glyph } span { class: "grow", strong { "{label}" } if !hint.is_empty() { small { "{hint}" } } } }
                }
            }
        }
    }
}

#[component]
pub fn Changes(
    ctx: Ctx,
    git: Git,
    status: Status,
    page: Nav,
    project: Option<String>,
    root: String,
) -> Element {
    let mut nav = page;
    // Files left out of the commit; a new file is in it by itself.
    let mut left = use_signal(BTreeSet::<String>::new);
    let mut open = use_signal(|| None::<String>);
    let mut shown = use_signal(|| true);
    let place = format!("git:{root}");
    let mut message = use_signal(|| drafts::get(&place));
    use_effect(move || drafts::set(&place, &message.read()));
    let mut writing = use_signal(|| false);
    let mut stop = use_signal(|| false);
    // The message has done its work once it is in a commit, also when the push after it failed.
    use_effect(move || {
        let mut sent = git.sent;
        if let Some(words) = sent() {
            if message.peek().trim() == words {
                message.set(String::new());
            }
            sent.set(None);
        }
    });
    let files = status.files.clone();
    let picked: Vec<Change> = files
        .iter()
        .filter(|f| !left.read().contains(&f.path))
        .cloned()
        .collect();
    let all = picked.len() == files.len();
    let clash = files.iter().any(|f| f.mark == Mark::Conflict);
    // A merge is finished with everything in it, and brings its own message.
    let merging = status.merging;
    let missing = if merging {
        None
    } else if files.is_empty() {
        Some(text::NEED_CHANGES)
    } else if picked.is_empty() {
        Some(text::NEED_FILES)
    } else if message.read().trim().is_empty() {
        Some(text::NEED_MESSAGE)
    } else {
        None
    };
    let every = files.clone();
    let model = {
        let own = project
            .as_ref()
            .and_then(|id| code::get(&ctx.db, &ctx.owner_id, id));
        ctx.project_model(own.and_then(|p| p.profile_id).as_ref())
    };
    let (c_write, none) = (ctx.clone(), files.is_empty());
    let write = move |_| {
        let (ctx, model) = (c_write.clone(), model.clone());
        writing.set(true);
        spawn(async move {
            match write_message(&ctx, git, model).await {
                Ok(words) => message.set(words),
                Err(e) => crate::ui::toast(&e),
            }
            writing.set(false);
        });
    };
    let solve = project.clone();
    let count = files.len();
    rsx! {
        div { class: "git-form",
            if merging {
                div { class: "repo-note",
                    Icon { glyph: Glyph::Fork }
                    span { class: "grow", if clash { "{text::CONFLICTS}" } else { "{text::MERGING}" } }
                    button { class: if stop() { "danger" } else { "outline" }, disabled: (git.busy)(), onclick: move |_| if stop() { stop.set(false); git.order.call(Order::StopMerge); } else { stop.set(true) }, if stop() { "{text::STOP_MERGE_SURE}" } else { "{text::STOP_MERGE}" } }
                }
            }
            if clash {
                if let Some(id) = solve {
                    button { class: "primary", onclick: move |_| {
                        run::send(&ctx, &id, text::SOLVE_PROMPT);
                        nav.project.set(Some(id.clone()));
                        nav.set(Page::Code);
                    }, Icon { glyph: Glyph::Bolt } "{text::SOLVE}" }
                }
            }
            div { class: "repo-message",
                textarea { "aria-label": text::MESSAGE, placeholder: "{text::MESSAGE} ({text::COMMIT_ON} \"{status.branch}\")", rows: "1", value: "{message}", oninput: move |e| message.set(e.value()) }
                button { class: "repo-write", disabled: writing() || none, "aria-label": text::GENERATE, title: text::GENERATE, onclick: write,
                    span { if writing() { "{text::GENERATING}" } else { "{text::GENERATE}" } } Icon { glyph: Glyph::Sparkle } }
            }
            Act { git, status: status.clone(), missing,
                on_publish: move |()| nav.sheet.set(Some(Sheet::Repo(root.clone(), "server"))),
                on_commit: move |(amend, then): (bool, Then)| {
                    git.order.call(Order::Commit { files: picked.clone(), message: message.peek().trim().to_string(), amend, then });
                } }
        }
        if count > 0 {
            div { class: "repo-line",
                button { class: "repo-fold", "aria-expanded": "{shown()}", onclick: move |_| shown.toggle(),
                    span { class: if shown() { "twist open" } else { "twist" }, Icon { glyph: Glyph::Chevron } } "{text::CHANGES}" span { class: "git-n", "{count}" } }
                if shown() && count > 1 {
                    button { class: "git-all", role: "checkbox", "aria-checked": "{all}", onclick: move |_| {
                            let mut l = left.write();
                            if all { l.extend(every.iter().map(|f| f.path.clone())); } else { l.clear(); }
                        },
                        span { "{text::PICK_ALL}" }
                        span { class: if all { "git-box on" } else { "git-box" }, Icon { glyph: Glyph::Check } }
                    }
                }
            }
        }
        if count == 0 && !status.fresh && !merging {
            p { class: "repo-clean muted", Icon { glyph: Glyph::Check } "{text::CLEAN}" }
        }
        if shown() {
            div { class: "git-files",
                for c in files.into_iter().take(DRAWN) {
                    {
                        let (letter, class, said) = mark(c.mark);
                        let on = !left.read().contains(&c.path);
                        let unfolded = open.read().as_deref() == Some(c.path.as_str());
                        let (p1, p2) = (c.path.clone(), c.path.clone());
                        rsx! {
                            div { key: "{c.path}", class: if unfolded { "git-file open" } else { "git-file" },
                                div { class: "git-row",
                                    button { class: "git-name", "aria-expanded": "{unfolded}", onclick: move |_| open.set((!unfolded).then(|| p2.clone())),
                                        FileIcon { name: c.path.clone(), dir: c.path.ends_with('/') }
                                        PathName { path: c.path.clone() }
                                        span { class: "git-mark {class}", title: "{said}", "aria-label": "{said}", "{letter}" }
                                    }
                                    button { class: "git-tick", role: "checkbox", "aria-checked": "{on}", "aria-label": "{c.path}", onclick: move |_| {
                                            let mut l = left.write();
                                            if !l.remove(&p1) { l.insert(p1.clone()); }
                                        },
                                        span { class: if on { "git-box on" } else { "git-box" }, Icon { glyph: Glyph::Check } }
                                    }
                                }
                                if unfolded { Opened { git, change: c.clone(), fresh: status.fresh } }
                            }
                        }
                    }
                }
            }
        }
    }
}
