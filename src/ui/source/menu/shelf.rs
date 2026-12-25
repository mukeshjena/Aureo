//! Changes that were put aside, and tags.

use dioxus::prelude::*;

use super::NameRow;
use crate::git::read::Status;
use crate::git::strings as text;
use crate::ui::components::feedback::skeleton::Skeleton;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::source::work::{Git, Order};

#[component]
pub fn Stashes(git: Git, status: Status) -> Element {
    let mut sure = use_signal(|| None::<usize>);
    let list = use_resource(move || {
        let (repo, _) = ((git.repo)(), (git.turn)());
        async move {
            match repo {
                Some(r) => r.stashes().await,
                None => Ok(Vec::new()),
            }
        }
    });
    let busy = (git.busy)();
    rsx! {
        if !status.files.is_empty() && !status.fresh { NameRow { label: text::STASH_WORDS, button: text::STASH, off: busy, any: true, on_name: move |n| git.order.call(Order::Stash(n)) } }
        match list.read().as_ref() {
            None => rsx! { Skeleton { rows: 2 } },
            Some(Err(e)) => rsx! { p { class: "muted git-pad", "{e}" } },
            Some(Ok(all)) if all.is_empty() => rsx! { p { class: "muted git-pad", "{text::NO_STASH}" } },
            Some(Ok(all)) => rsx! {
                for s in all.iter() {
                    {
                        let at = s.at;
                        rsx! {
                            div { key: "{at}{s.words}", class: "shelf-stash",
                                strong { "{s.words}" }
                                div { class: "git-acts",
                                    button { class: "solid", disabled: busy, onclick: move |_| git.order.call(Order::StashDo("pop", at)), "{text::POP}" }
                                    button { class: "outline", disabled: busy, onclick: move |_| git.order.call(Order::StashDo("apply", at)), "{text::APPLY}" }
                                    button { class: if sure() == Some(at) { "danger" } else { "outline" }, disabled: busy, onclick: move |_| if sure() == Some(at) { sure.set(None); git.order.call(Order::StashDo("drop", at)); } else { sure.set(Some(at)) }, "{text::DROP}" if sure() == Some(at) { "?" } }
                                }
                            }
                        }
                    }
                }
            },
        }
    }
}

#[component]
pub fn Tags(git: Git, status: Status) -> Element {
    let mut sure = use_signal(|| None::<String>);
    let list = use_resource(move || {
        let (repo, _) = ((git.repo)(), (git.turn)());
        async move {
            match repo {
                Some(r) => r.tags().await,
                None => Ok(Vec::new()),
            }
        }
    });
    let busy = (git.busy)();
    let far = (git.remote)().is_some();
    rsx! {
        if !status.fresh { NameRow { label: text::NEW_TAG, button: text::CREATE, off: busy, on_name: move |n| git.order.call(Order::Tag(n)) } }
        match list.read().as_ref() {
            None => rsx! { Skeleton { rows: 2 } },
            Some(Err(e)) => rsx! { p { class: "muted git-pad", "{e}" } },
            Some(Ok(all)) if all.is_empty() => rsx! { p { class: "muted git-pad", "{text::NO_TAGS}" } },
            Some(Ok(all)) => rsx! {
                if far { button { class: "sheet-row", disabled: busy, onclick: move |_| git.order.call(Order::PushTags), Icon { glyph: Glyph::ArrowUp } span { "{text::PUSH_TAGS}" } } }
                for name in all.iter().take(60).cloned() {
                    {
                        let asked = sure.read().as_ref() == Some(&name);
                        let own = name.clone();
                        rsx! {
                            div { key: "{name}", class: "talk",
                                span { class: "talk-main", span { "{name}" } }
                                button { class: if asked { "danger" } else { "icon" }, disabled: busy, "aria-label": "{text::DROP} {name}", onclick: move |_| if asked { git.order.call(Order::DropTag(own.clone())) } else { sure.set(Some(own.clone())) },
                                    if asked { "{text::DROP}" } else { Icon { glyph: Glyph::Trash } } }
                            }
                        }
                    }
                }
            },
        }
    }
}
