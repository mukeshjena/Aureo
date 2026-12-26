//! The pull request of the current branch: a line that makes one, or leads to it.

use dioxus::prelude::*;

use super::work::{Git, Order, SIGNED};
use crate::git::hub::pulls::{draft, state, Aim, State};
use crate::git::hub::{
    account::{current, token},
    hub_repo, lab,
};
use crate::git::read::Status;
use crate::git::strings as text;
use crate::state::session::{Nav, Sheet};
use crate::state::Ctx;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::Popup;

/// Names of main branches, for as long as GitHub cannot be asked.
const MAIN: [&str; 3] = ["main", "master", "trunk"];

#[component]
pub fn Pulls(ctx: Ctx, git: Git, status: Status, page: Nav) -> Element {
    let mut nav = page;
    let mut open = use_signal(|| None::<Aim>);
    let mut title = use_signal(String::new);
    let mut words = use_signal(String::new);
    // The branch the words were written for.
    let mut of = use_signal(String::new);
    let hub = (git.remote)().as_deref().and_then(hub_repo);
    let sent = status.upstream.is_some() && !status.detached && !status.fresh;
    let wanted = hub.filter(|_| sent).map(|r| (r, status.branch.clone()));
    let c_ask = ctx.clone();
    let known = use_resource(use_reactive((&wanted,), move |(wanted,)| {
        let _ = ((git.far)(), SIGNED());
        let ctx = c_ask.clone();
        async move {
            let (repo, branch) = wanted?;
            let key = current(&ctx).await;
            if key.is_empty() {
                return None;
            }
            let found = state(&key, &repo, &branch).await.ok()?;
            Some((branch, found))
        }
    }));
    // A made one is taken down here, and its words are not needed again.
    use_effect(move || {
        if (git.pull)().is_some() {
            open.set(None);
            title.set(String::new());
            words.set(String::new());
            of.set(String::new());
        }
    });
    let on_lab = (git.remote)().as_deref().and_then(lab::repo);
    if let Some(repo) = on_lab.filter(|_| sent && !MAIN.contains(&status.branch.as_str())) {
        let page = lab::request_page(&repo, &status.branch);
        return rsx! {
            button { class: "repo-on repo-pull", onclick: move |_| crate::ui::open_outside(&page),
                Icon { glyph: Glyph::Fork } strong { "{text::NEW_MERGE}" } Icon { glyph: Glyph::External } }
        };
    }
    let Some((_, branch)) = wanted else {
        return rsx! {};
    };
    let made = (git.pull)().filter(|(b, _)| *b == branch).map(|(_, p)| p);
    let locked = known.read().is_some() && token(&ctx).is_empty();
    let state = known.read().clone().flatten().filter(|(b, _)| *b == branch);
    let there = match (&state, made) {
        (Some((_, State::Open(p))), _) => Some(p.clone()),
        (_, made) => made,
    };
    if let Some(p) = there {
        return rsx! {
            button { class: "repo-on repo-pull", title: "{p.url}", onclick: move |_| crate::ui::open_outside(&p.url),
                Icon { glyph: Glyph::Fork }
                small { "{text::PULL_REQUEST} #{p.number}" }
                strong { "{p.title}" }
                Icon { glyph: Glyph::External }
            }
        };
    }
    let aim = match state {
        Some((_, State::None(aim))) => Some(aim),
        // Nobody can be asked: the sign-in comes first.
        None if locked && !MAIN.contains(&branch.as_str()) => None,
        _ => return rsx! {},
    };
    let own = branch.clone();
    let begin = move |_| {
        let Some(aim) = aim.clone() else {
            nav.sheet.set(Some(Sheet::Source));
            return;
        };
        let (branch, base) = (own.clone(), aim.base.clone());
        open.set(Some(aim));
        if *of.peek() == branch {
            return;
        }
        spawn(async move {
            let repo = git.repo.peek().clone();
            let commits = match repo {
                Some(r) => r.beyond(&base).await,
                None => Vec::new(),
            };
            let (t, w) = draft(&branch, &commits);
            title.set(t);
            words.set(w);
            of.set(branch);
        });
    };
    let busy = (git.busy)();
    let empty = title.read().trim().is_empty();
    rsx! {
        button { class: "repo-on repo-pull", onclick: begin,
            Icon { glyph: Glyph::Fork }
            strong { "{text::NEW_PULL}" }
            Icon { glyph: Glyph::Chevron }
        }
        if let Some(aim) = open() {
            Popup { title: text::NEW_PULL.to_string(), form: true, on_close: move |()| open.set(None),
                div { class: "git pull-form",
                    p { class: "pull-way", code { "{branch}" } " {text::PULL_INTO} " code { "{aim.base}" } small { class: "muted", "{aim.repo}" } }
                    if let Some(e) = (git.why)() { div { class: "error", role: "alert", span { "{e}" } } }
                    input { "aria-label": text::PULL_TITLE, placeholder: text::PULL_TITLE, value: "{title}", maxlength: "250", oninput: move |e| title.set(e.value()) }
                    textarea { "aria-label": text::PULL_WORDS, placeholder: text::PULL_WORDS, value: "{words}", rows: "5", oninput: move |e| words.set(e.value()) }
                    button { class: "primary", disabled: busy || empty, onclick: move |_| git.order.call(Order::Request(aim.clone(), title.peek().trim().to_string(), words.peek().trim().to_string())),
                        if busy { "{text::WORKING}" } else { "{text::NEW_PULL}" } }
                }
            }
        }
    }
}
