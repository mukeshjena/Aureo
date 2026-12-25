//! Services with free photos for the websites the coding agent builds.

use dioxus::prelude::*;

use super::card::{Drop, Told};
use super::{key::KeyPopup, strings as text};
use crate::online::photos::{self, Source};
use crate::online::web::engine::keys::end_of;
use crate::state::session::{Nav, Sheet};
use crate::state::Ctx;

fn about(source: Source) -> (&'static str, &'static str) {
    match source {
        Source::Pexels => (text::ABOUT_PEXELS, "https://www.pexels.com/api/"),
        Source::Pixabay => (text::ABOUT_PIXABAY, "https://pixabay.com/api/docs/"),
    }
}

#[component]
pub fn PhotoKey(ctx: Ctx, page: Nav, source: Source, turn: Signal<u32>) -> Element {
    rsx! {
        KeyPopup { page, name: source.name(), from: about(source).1, several: false, turn,
            on_key: move |(key, _): (String, bool)| if photos::set_key(&ctx, source, &key) { Ok(()) } else { Err(text::NOT_KEPT.to_string()) } }
    }
}

#[component]
pub fn PhotoCard(ctx: Ctx, page: Nav, source: Source, turn: Signal<u32>) -> Element {
    let (mut nav, mut turn) = (page, turn);
    let _ = turn();
    let mut told = use_signal(|| None::<Result<String, String>>);
    let mut busy = use_signal(|| false);
    let name = source.name();
    let key = photos::key_of(source);
    let has = key.is_some();
    let edit = if has { text::CHANGE } else { text::ADD_KEY };
    let try_it = move |_| {
        let Some(key) = photos::key_of(source) else {
            return;
        };
        busy.set(true);
        told.set(None);
        spawn(async move {
            let end = photos::test(source, &key).await;
            told.set(Some(end.map(|()| text::WORKS.to_string())));
            busy.set(false);
        });
    };
    rsx! {
        li { class: "finder", "aria-label": "{name}",
            div { class: "finder-head", strong { "{name}" } }
            p { class: "finder-about", "{about(source).0}" }
            p { class: if has { "finder-state good" } else { "finder-state off" }, i {}
                span { if let Some(key) = &key { "{text::KEY_SET}" em { " \u{b7} {end_of(key)}" } } else { "{text::NO_KEY}" } } }
            div { class: "finder-acts",
                button { class: "finder-btn", "aria-label": "{edit}: {name}", onclick: move |_| { told.set(None); nav.sheet.set(Some(Sheet::SearchKey(source.id().into()))); }, "{edit}" }
                if has {
                    Drop { name: name.to_string(), on_yes: move |()| {
                        told.set(None);
                        if !photos::set_key(&ctx, source, "") { crate::ui::toast(text::NOT_KEPT); }
                        turn += 1;
                    } }
                    button { class: "finder-btn", "aria-label": "{text::TEST}: {name}", disabled: busy(), onclick: try_it, if busy() { i { class: "finder-spin" } "{text::TESTING}" } else { "{text::TEST}" } }
                }
            }
            Told { end: told() }
        }
    }
}
