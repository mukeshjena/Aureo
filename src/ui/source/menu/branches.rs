//! Branches: going to one, starting, merging and deleting them.

use dioxus::prelude::*;

use crate::git::read::{Branch, Status};
use crate::git::strings as text;
use crate::git::work::bad_branch;
use crate::state::now_secs;
use crate::ui::code::sheets::talks::ago;
use crate::ui::components::feedback::skeleton::Skeleton;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::source::work::{Git, Order};

#[component]
fn Row(git: Git, branch: Branch, current: String) -> Element {
    let mut more = use_signal(|| false);
    let b = branch;
    let (go, merge, del) = (b.name.clone(), b.name.clone(), b.name.clone());
    let busy = (git.busy)();
    rsx! {
        div { class: if b.current { "talk on" } else { "talk" },
            button { class: "talk-main", disabled: busy, "aria-current": "{b.current}", onclick: move |_| if !b.current { git.order.call(Order::Switch(go.clone(), b.remote)) },
                span { "{b.name}" } small { class: "muted", "{ago(b.when, now_secs())} \u{b7} {b.subject}" }
            }
            if b.current {
                span { class: "git-here", Icon { glyph: Glyph::Check } }
            } else {
                button { class: "icon", "aria-label": "{b.name}", "aria-expanded": "{more()}", onclick: move |_| more.set(!more()), Icon { glyph: Glyph::DotsUp } }
            }
        }
        if more() && !b.current {
            div { class: "git-acts",
                button { class: "outline", disabled: busy, onclick: move |_| { more.set(false); git.order.call(Order::Merge(merge.clone())); }, "{text::MERGE} {current}" }
                if !b.remote { button { class: "danger", disabled: busy, onclick: move |_| { more.set(false); git.order.call(Order::Drop(del.clone())); }, "{text::DELETE}" } }
            }
        }
    }
}

#[component]
pub fn Branches(git: Git, status: Status) -> Element {
    let mut name = use_signal(String::new);
    let list = use_resource(move || {
        let (repo, _) = ((git.repo)(), (git.turn)());
        async move {
            match repo {
                Some(r) => r.branches().await,
                None => Ok(Vec::new()),
            }
        }
    });
    let wanted = name.read().trim().to_string();
    let bad = !wanted.is_empty() && bad_branch(&wanted);
    let mut create = move || {
        let wanted = name.peek().trim().to_string();
        if !bad_branch(&wanted) && !*git.busy.peek() {
            name.set(String::new());
            git.order.call(Order::Branch(wanted));
        }
    };
    rsx! {
        div { class: "rename-row",
            input { "aria-label": text::NEW_BRANCH, placeholder: text::NEW_BRANCH, value: "{name}", maxlength: "100", autocapitalize: "none", spellcheck: "false",
                oninput: move |e| name.set(e.value()),
                onkeydown: move |e| if e.key() == Key::Enter { e.prevent_default(); create(); } }
            button { class: "solid", disabled: wanted.is_empty() || bad || (git.busy)(), onclick: move |_| create(), "{text::CREATE}" }
        }
        if bad { p { class: "muted git-pad", "{text::BAD_NAME}" } }
        match list.read().as_ref() {
            None => rsx! { Skeleton { rows: 4 } },
            Some(Err(e)) => rsx! { p { class: "muted center", "{e}" } },
            Some(Ok(all)) => {
                let (there, here): (Vec<Branch>, Vec<Branch>) = all.iter().cloned().partition(|b| b.remote);
                // A server's branch that also exists here is the same line of work.
                let there: Vec<Branch> = there.into_iter().filter(|t| {
                    let short = t.name.split_once('/').map_or(t.name.as_str(), |(_, n)| n);
                    !here.iter().any(|h| h.name == short)
                }).collect();
                rsx! {
                    if !here.is_empty() && !there.is_empty() { div { class: "sheet-title", "{text::HERE}" } }
                    for b in here { Row { key: "{b.name}", git, branch: b, current: status.branch.clone() } }
                    if !there.is_empty() {
                        div { class: "sheet-title", "{text::THERE}" }
                        for b in there { Row { key: "r-{b.name}", git, branch: b, current: status.branch.clone() } }
                    }
                }
            }
        }
    }
}
