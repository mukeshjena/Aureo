//! The services web searches are asked at: their order, their keys, and those the person adds.

mod card;
mod key;
mod own;
mod photos;
pub mod strings;

use dioxus::prelude::*;

use crate::online::photos::Source;
use crate::online::web::engine::keys::{Service, FREE};
use crate::online::web::engine::plan::{apply, set_key, MOST};
use crate::state::session::{Nav, Sheet};
use crate::state::Ctx;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::page_header::PageHeader;
use card::Card;
use strings as text;

/// What is wrong with a key for this service, if anything.
fn wrong(service: Service, key: &str) -> Option<String> {
    match Service::of(key) {
        Some(s) if s == service => None,
        Some(other) => Some(format!("{} {}.", text::OTHER_KEY, other.name())),
        None => Some(format!("{} {}.", text::NOT_ITS_KEY, service.name())),
    }
}

/// What a known service offers, and where its key is got.
fn about(service: Service) -> (&'static str, &'static str) {
    match service {
        Service::Keenable => (text::ABOUT_KEENABLE, "https://app.keenable.ai/console"),
        Service::TinyFish => (text::ABOUT_TINYFISH, "https://agent.tinyfish.ai/api-keys"),
        Service::Tavily => (text::ABOUT_TAVILY, "https://app.tavily.com/home"),
        Service::Brave => (
            text::ABOUT_BRAVE,
            "https://api-dashboard.search.brave.com/app/keys",
        ),
        Service::Own | Service::Open | Service::Duck => ("", ""),
    }
}

#[component]
pub fn WebSearchPage(ctx: Ctx, mut page: Nav) -> Element {
    // Raised by every change; the other one once in a while, so that a rest is seen to end.
    let turn = use_signal(|| 0u32);
    let mut tick = use_signal(|| 0u32);
    use_future(move || async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
            tick += 1;
        }
    });
    let c_setup = ctx.clone();
    let setup = use_memo(move || {
        let _ = turn();
        apply(&c_setup)
    });
    let setup = setup();
    let (ready, rest) = setup.parts();
    let last = ready.len().saturating_sub(1);
    let full = setup.plan.own.len() >= MOST;
    let sheet = (page.sheet)();
    rsx! {
        main { class: "main",
            PageHeader { title: text::TITLE.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column finders",
                p { class: "muted", "{text::HOW}" }
                div { class: "section-title", "{text::IN_USE}" }
                ol { class: "finder-list",
                    for (n, id) in ready.iter().cloned().enumerate() {
                        Card { key: "{id}", ctx: ctx.clone(), page, setup: setup.clone(), id, first: n == 0, last: n == last, turn, tick }
                    }
                    Card { key: "{FREE}", ctx: ctx.clone(), page, setup: setup.clone(), id: FREE, first: true, last: true, turn, tick }
                }
                if !rest.is_empty() {
                    div { class: "section-title", "{text::MORE}" }
                    ul { class: "finder-more",
                        for service in rest {
                            li { key: "{service.id()}",
                                span { class: "finder-text", strong { "{service.name()}" } small { "{about(service).0}" } }
                                button { class: "finder-btn", "aria-label": "{text::ADD_KEY}: {service.name()}", onclick: move |_| page.sheet.set(Some(Sheet::SearchKey(service.id().into()))), "{text::ADD_KEY}" }
                            }
                        }
                    }
                }
                button { class: "finder-add", onclick: move |_| if full { crate::ui::toast(text::TOO_MANY) } else { page.sheet.set(Some(Sheet::SearchOwn(String::new()))) },
                    Icon { glyph: Glyph::Plus }
                    span { class: "finder-text", strong { "{text::ADD_OWN}" } small { "{text::ADD_OWN_HINT}" } }
                }
                div { class: "section-title finder-next", "{text::PHOTOS}" }
                p { class: "muted", "{text::PHOTOS_HOW}" }
                ul { class: "finder-list",
                    for source in Source::ALL { photos::PhotoCard { key: "{source.id()}", ctx: ctx.clone(), page, source, turn } }
                }
            } }
            match sheet {
                Some(Sheet::SearchKey(id)) => match (Service::named(&id), Source::named(&id)) {
                    (Some(service), _) => {
                        let ctx = ctx.clone();
                        let several = !setup.doors_of(&id).is_empty();
                        rsx! { key::KeyPopup { key: "{id}", page, name: service.name(), from: about(service).1, several, turn,
                            on_key: move |(key, add): (String, bool)| match wrong(service, &key) {
                                Some(why) => Err(why),
                                None if set_key(&ctx, service, &key, add) => Ok(()),
                                None => Err(text::NOT_KEPT.to_string()),
                            } } }
                    }
                    (_, Some(source)) => rsx! { photos::PhotoKey { key: "{id}", ctx: ctx.clone(), page, source, turn } },
                    _ => rsx! {},
                },
                Some(Sheet::SearchOwn(id)) => rsx! { own::OwnPopup { key: "{id}", ctx: ctx.clone(), page, setup: setup.clone(), id, turn } },
                _ => rsx! {},
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_of_another_service_is_told() {
        assert_eq!(wrong(Service::Tavily, " tvly-0123456789 "), None);
        let other = wrong(Service::Tavily, "BSA0123456789abc").unwrap();
        assert!(other.contains("Brave Search") && !other.contains("BSA"));
        assert!(wrong(Service::Tavily, "hello").unwrap().contains("Tavily"));
    }
}
