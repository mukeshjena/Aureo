//! The popup for a search service of the person's own.

mod fields;

use std::time::Instant;

use dioxus::prelude::*;

use super::card::found;
use super::key::short;
use super::strings as text;
use crate::online::tools::Hit;
use crate::online::web::engine::keys::Door;
use crate::online::web::engine::own::ready::{Ready, READY};
use crate::online::web::engine::own::strings::NEED_KEY;
use crate::online::web::engine::own::{Own, Send};
use crate::online::web::engine::plan::{save_own, Setup};
use crate::online::web::engine::test;
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::ui::components::forms::dropdown::Dropdown;
use crate::ui::components::forms::secret::SecretField;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::SheetFrame;
use fields::{Line, OneOf};

const WAYS: [(Send, &str, &str); 4] = [
    (Send::None, "none", text::SEND_NONE),
    (Send::Bearer, "bearer", text::SEND_BEARER),
    (Send::Header, "header", text::SEND_HEADER),
    (Send::Address, "address", text::SEND_ADDRESS),
];
/// Results shown of a test.
const SHOWN: usize = 3;

/// What the form holds, ready to be asked or kept. An empty key field means the `kept` one.
fn whole(draft: &Own, typed: &str, kept: &str) -> Result<(Own, String), &'static str> {
    let (own, key) = draft.clone().tidy(typed);
    let key = if key.is_empty() {
        kept.to_string()
    } else {
        key
    };
    own.check()?;
    match own.needs_key() && key.is_empty() {
        true => Err(NEED_KEY),
        false => Ok((own, key)),
    }
}

#[component]
pub fn OwnPopup(ctx: Ctx, page: Nav, setup: Setup, id: String, turn: Signal<u32>) -> Element {
    let (mut nav, mut turn) = (page, turn);
    let old = setup.plan.own.iter().find(|o| o.id == id).cloned();
    let new = old.is_none();
    let kept = setup.own_key(&id).to_string();
    let has = !kept.is_empty();
    let mut draft = use_signal(|| {
        old.unwrap_or_else(|| Own {
            id: uuid::Uuid::new_v4().to_string(),
            ..Own::default()
        })
    });
    let typed = use_signal(String::new);
    let mut note = use_signal(|| "");
    let mut bad = use_signal(|| None::<String>);
    let mut good = use_signal(|| None::<(String, Vec<Hit>)>);
    let mut busy = use_signal(|| false);
    let mut more = use_signal(|| {
        let d = draft.peek();
        [&d.list, &d.title, &d.link, &d.words]
            .iter()
            .any(|t| !t.is_empty())
    });
    let k_test = kept.clone();
    let try_it = move |_| {
        good.set(None);
        let (own, key) = match whole(&draft.peek(), &typed.peek(), &k_test) {
            Ok(both) => both,
            Err(why) => return bad.set(Some(why.into())),
        };
        bad.set(None);
        busy.set(true);
        spawn(async move {
            let since = Instant::now();
            // Under no name: a draft leaves no mark on the one that is in use.
            let own = Own {
                id: String::new(),
                ..own
            };
            match test(&[Door::own(own, &key)], text::PROBE).await {
                Ok(hits) => {
                    let line = found(&hits, since.elapsed().as_secs_f32());
                    good.set(Some((line, hits)));
                }
                Err(why) => bad.set(Some(why)),
            }
            busy.set(false);
        });
    };
    let save = move |e: FormEvent| {
        e.prevent_default();
        match whole(&draft.peek(), &typed.peek(), &kept) {
            Err(why) => bad.set(Some(why.into())),
            Ok((own, key)) if save_own(&ctx, own.clone(), &key) => {
                crate::ui::toast(text::SAVED);
                turn += 1;
                nav.sheet.set(None);
            }
            Ok(_) => bad.set(Some(text::NOT_KEPT.into())),
        }
    };
    let d = draft();
    let way = WAYS.iter().find(|w| w.0 == d.send).map_or("none", |w| w.1);
    let choice = |w: &(Send, &str, &str)| (w.1.to_string(), w.2.to_string(), String::new());
    let from = Ready::of(&d).and_then(|r| r.key);
    rsx! {
        SheetFrame { page, title: if new { text::NEW_OWN } else { d.name.as_str() }, narrow: true,
            form { class: "pop-form", onsubmit: save,
                if new {
                    div { class: "form-line",
                        span { class: "form-name", "{text::START_FROM}" }
                        div { class: "form-chips",
                            for r in READY.iter() {
                                button { key: "{r.name}", class: "chip", r#type: "button", onclick: move |_| {
                                    let own = r.own(&draft.peek().id);
                                    draft.set(own); note.set(r.note); bad.set(None); good.set(None);
                                }, "{r.name}" }
                            }
                        }
                    }
                }
                Line { label: text::NAME, id: "own-name", value: d.name.clone(), on_text: move |t| draft.write().name = t }
                Line { label: text::ADDRESS, id: "own-url", place: text::ADDRESS_PLACE, hint: if note().is_empty() { text::ADDRESS_HINT } else { note() }, mono: true, value: d.url.clone(), on_text: move |t| draft.write().url = t }
                div { class: "form-line",
                    span { class: "form-name", "{text::SEND}" }
                    Dropdown { label: text::SEND, value: way, choices: WAYS.iter().map(choice).collect::<Vec<_>>(), class: "form-drop",
                        on_pick: move |v: String| if let Some(w) = WAYS.iter().find(|w| w.1 == v) { draft.write().send = w.0 } }
                }
                if d.send == Send::Header { Line { label: text::HEADER, id: "own-header", place: text::HEADER_PLACE, mono: true, value: d.header.clone(), on_text: move |t| draft.write().header = t } }
                if d.needs_key() {
                    div { class: "form-line",
                        label { r#for: "own-key", "{text::KEY_LABEL}" }
                        SecretField { label: text::KEY_LABEL, id: "own-key", place: if has { text::KEY_KEPT } else { text::KEY_FIELD }, value: typed }
                        if let Some(url) = from { button { class: "link-btn form-link", r#type: "button", onclick: move |_| crate::ui::open_outside(url), Icon { glyph: Glyph::External } "{text::GET_KEY} {short(url)}" } }
                    }
                }
                OneOf { label: text::METHOD, names: vec!["GET", "POST"], picked: usize::from(d.post), on_pick: move |n| draft.write().post = n == 1 }
                if d.post { Line { label: text::BODY, id: "own-body", place: text::BODY_PLACE, mono: true, tall: true, value: d.body.clone(), on_text: move |t| draft.write().body = t } }
                button { class: "form-fold", r#type: "button", "aria-expanded": "{more()}", onclick: move |_| more.toggle(), span { "{text::WHERE}" } Icon { glyph: Glyph::ChevronDown } }
                if more() {
                    p { class: "muted", "{text::WHERE_HINT}" }
                    div { class: "form-two",
                        Line { label: text::LIST, id: "own-list", place: text::LIST_PLACE, mono: true, value: d.list.clone(), on_text: move |t| draft.write().list = t }
                        Line { label: text::FIELD_TITLE, id: "own-title", place: "title", mono: true, value: d.title.clone(), on_text: move |t| draft.write().title = t }
                        Line { label: text::FIELD_LINK, id: "own-link", place: "url", mono: true, value: d.link.clone(), on_text: move |t| draft.write().link = t }
                        Line { label: text::FIELD_WORDS, id: "own-words", place: "snippet", mono: true, value: d.words.clone(), on_text: move |t| draft.write().words = t }
                    }
                }
                div { class: "form-foot",
                    if let Some(why) = bad() { p { class: "form-bad", role: "alert", "{why}" } }
                    if let Some((line, hits)) = good() {
                        div { class: "form-good", role: "status",
                            strong { "{line}" }
                            for (n, (title, url, _)) in hits.into_iter().take(SHOWN).enumerate() { p { key: "{n}", "{title}" small { " {short(&url)}" } } }
                        }
                    }
                    div { class: "form-acts three",
                        button { class: "outline", r#type: "button", disabled: busy(), onclick: try_it, if busy() { i { class: "finder-spin" } "{text::TESTING}" } else { "{text::TEST}" } }
                        button { class: "outline", r#type: "button", onclick: move |_| nav.sheet.set(None), "{text::CANCEL}" }
                        button { class: "primary", r#type: "submit", "{text::SAVE}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_is_whole_with_a_new_key_or_the_kept_one() {
        let own = READY[0].own("i");
        assert_eq!(whole(&own, " ", ""), Err(NEED_KEY));
        let (_, key) = whole(&own, "", "kept-key-01").unwrap();
        assert_eq!(key, "kept-key-01");
        let (_, key) = whole(&own, "new-key-01", "kept-key-01").unwrap();
        assert_eq!(key, "new-key-01");
        assert!(whole(&READY[1].own("i"), "", "").is_ok());
        assert!(whole(&Own::default(), "", "").is_err());
    }
}
