//! Full-screen search: on-device full-text index (SQLite FTS5) with prefix matching, relevance
//! ranking (BM25) and highlighted snippets, plus title matches.

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::{Nav, Page};
use crate::state::Ctx;
use crate::storage::extras::search::{self, HL_END, HL_START};
use crate::storage::repos::chats;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::layout::shell::PhoneView;

/// Splits a snippet into (text, is_match) runs.
fn runs(snippet: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut hit = false;
    let mut buf = String::new();
    for c in snippet.chars() {
        if matches!(c, '*' | '#' | '`') {
            continue;
        }
        let s = c.to_string();
        if s == HL_START || s == HL_END {
            if !buf.is_empty() {
                out.push((std::mem::take(&mut buf), hit));
            }
            hit = s == HL_START;
        } else {
            buf.push(c);
        }
    }
    if !buf.is_empty() {
        out.push((buf, hit));
    }
    out
}

/// Search page.
#[component]
pub fn SearchPage(
    ctx: Ctx,
    mut page: Nav,
    mut current: Signal<Option<String>>,
    view: Signal<PhoneView>,
) -> Element {
    let mut query = use_signal(String::new);
    use_effect(|| {
        document::eval("setTimeout(() => document.querySelector('.searchbox input')?.focus(), 80)");
    });
    let results = use_memo({
        let ctx = ctx.clone();
        move || {
            let q = query();
            let needle = q.trim().to_lowercase();
            if needle.is_empty() {
                return (Vec::new(), Vec::new());
            }
            let titles: Vec<_> = chats::list(&ctx.db, &ctx.owner_id)
                .unwrap_or_default()
                .into_iter()
                .filter(|c| c.title.to_lowercase().contains(&needle))
                .collect();
            let hits = search::search(&ctx.db, &ctx.owner_id, &q).unwrap_or_default();
            (titles, hits)
        }
    });
    let mut open = move |id: String| {
        current.set(Some(id));
        page.set(Page::Chat);
    };
    let (titles, hits) = results();
    let searching = !query().trim().is_empty();
    rsx! {
        main { class: "main search-page",
            header { class: "header search-head",
                button { class: "icon", "aria-label": strings::BACK, onclick: move |_| page.back(), Icon { glyph: Glyph::ArrowLeft } }
                div { class: "searchbox",
                    Icon { glyph: Glyph::Search }
                    input { r#type: "search", autofocus: true, placeholder: "{strings::SEARCH_PLACEHOLDER}", value: "{query}", oninput: move |e| query.set(e.value()) }
                }
            }
            div { class: "page", div { class: "column",
                if searching && titles.is_empty() && hits.is_empty() { p { class: "muted center", "{strings::NO_RESULTS}" } }
                if !searching { p { class: "muted center", "{strings::SEARCH_HINT}" } }
                if !titles.is_empty() {
                    div { class: "section-title", "{strings::SEARCH_TITLES}" }
                    div { class: "card-list",
                        for c in titles {
                            { let id = c.id.clone(); rsx! { button { key: "{c.id}", class: "item link", onclick: move |_| open(id.clone()), span { class: "grow", "{c.title}" } Icon { glyph: Glyph::Chevron } } } }
                        }
                    }
                }
                if !hits.is_empty() {
                    div { class: "section-title", "{strings::SEARCH_MESSAGES}" }
                    div { class: "card-list",
                        for h in hits {
                            { let id = h.chat_id.clone(); rsx! {
                                button { key: "{h.message_id}", class: "item stack hit", onclick: move |_| open(id.clone()),
                                    span { class: "hit-title", "{h.chat_title}" }
                                    span { class: "snip",
                                        for (i, (t, m)) in runs(&h.snippet).into_iter().enumerate() {
                                            if m { mark { key: "{i}", "{t}" } } else { span { key: "{i}", "{t}" } }
                                        }
                                    }
                                }
                            } }
                        }
                    }
                }
            } }
        }
    }
}
