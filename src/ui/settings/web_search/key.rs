//! The popup for one key.

use dioxus::prelude::*;

use super::strings as text;
use crate::state::session::Nav;
use crate::ui::components::forms::secret::SecretField;
use crate::ui::components::forms::toggle::Toggle;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::SheetFrame;

/// The site of a page as people read it: no more than three parts of its host.
pub fn short(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest
        .split('/')
        .next()
        .unwrap_or(rest)
        .trim_start_matches("www.");
    let dots = host.rmatch_indices('.').nth(2);
    dots.map_or(host, |(at, _)| &host[at + 1..])
}

#[component]
pub fn KeyPopup(
    page: Nav,
    /// Of the service.
    name: &'static str,
    /// Where a key is got.
    from: &'static str,
    /// It has a key already and could be asked with two.
    several: bool,
    turn: Signal<u32>,
    /// Keeps the key, beside the old one or in its place, or says why not.
    on_key: Callback<(String, bool), Result<(), String>>,
) -> Element {
    let (mut nav, mut turn) = (page, turn);
    let typed = use_signal(String::new);
    let mut both = use_signal(|| false);
    let mut bad = use_signal(|| None::<String>);
    let empty = typed.read().trim().is_empty();
    rsx! {
        SheetFrame { page, title: "{text::KEY_OF} {name}", narrow: true,
            form { class: "pop-form", onsubmit: move |e| {
                    e.prevent_default();
                    let key = typed.peek().trim().to_string();
                    if key.is_empty() { return; }
                    if let Err(why) = on_key.call((key, both())) { bad.set(Some(why)); return; }
                    crate::ui::toast(text::SAVED);
                    turn += 1;
                    nav.sheet.set(None);
                },
                p { class: "muted", "{text::KEY_HINT}" }
                SecretField { label: text::KEY_FIELD, value: typed, focus: true }
                if let Some(why) = bad() { p { class: "form-bad", role: "alert", "{why}" } }
                if several { Toggle { label: text::KEEP_OLD.to_string(), hint: text::KEEP_OLD_HINT.to_string(), value: both(), on_change: move |v| both.set(v) } }
                button { class: "link-btn form-link", r#type: "button", onclick: move |_| crate::ui::open_outside(from), Icon { glyph: Glyph::External } "{text::GET_KEY} {short(from)}" }
                div { class: "form-acts",
                    button { class: "outline", r#type: "button", onclick: move |_| nav.sheet.set(None), "{text::CANCEL}" }
                    button { class: "primary", r#type: "submit", disabled: empty, "{text::SAVE}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_address_is_shown_by_its_site() {
        assert_eq!(
            super::short("https://app.tavily.com/home"),
            "app.tavily.com"
        );
    }
}
