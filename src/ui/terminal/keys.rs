//! The keys a phone's keyboard lacks.

use dioxus::prelude::*;

use crate::config::terminal_strings as text;
use crate::ui::components::icon::{Glyph, Icon};

/// Which of Ctrl and Alt wait for the next letter: "c", "a", "ca" or nothing.
#[derive(Clone, Copy)]
pub struct Held(pub Signal<String>);

/// Name sent to the page, and what the key shows.
const FIRST: [(&str, &str); 4] = [
    ("esc", "ESC"),
    ("tab", "TAB"),
    ("ctrl", "CTRL"),
    ("alt", "ALT"),
];
const ARROWS: [(&str, &str, Glyph); 4] = [
    ("left", text::LEFT, Glyph::ArrowLeft),
    ("up", text::UP, Glyph::ArrowUp),
    ("down", text::DOWN, Glyph::ArrowDown),
    ("right", text::RIGHT, Glyph::ArrowRight),
];
const MORE: [(&str, &str); 9] = [
    ("stop", "^C"),
    ("/", "/"),
    ("-", "-"),
    ("|", "|"),
    ("~", "~"),
    ("home", "HOME"),
    ("end", "END"),
    ("pgup", "PGUP"),
    ("pgdn", "PGDN"),
];

pub fn press(key: &str) {
    let key = serde_json::to_string(key).unwrap_or_default();
    document::eval(&format!("window.aureoTerm && window.aureoTerm.key({key})"));
}

/// Opens an address printed in the terminal.
pub fn open_link(url: &str) {
    let here = crate::terminal::address::find(url).into_iter().next();
    let url = here.map_or_else(|| url.to_string(), |a| a.url);
    crate::ui::open_outside(&url);
}

#[component]
pub fn KeyRow() -> Element {
    let held = use_context::<Held>().0;
    let on = move |name: &str| match name {
        "ctrl" => held.read().contains('c'),
        "alt" => held.read().contains('a'),
        _ => false,
    };
    rsx! {
        div { class: "term-keys", role: "toolbar", "aria-label": text::EXTRA_KEYS,
            for (name, label) in FIRST {
                button { key: "{name}", class: if on(name) { "tkey on" } else { "tkey" }, "aria-pressed": "{on(name)}", onclick: move |_| press(name), "{label}" }
            }
            for (name, label, glyph) in ARROWS {
                button { key: "{name}", class: "tkey", "data-hold": name, "aria-label": label, onclick: move |_| press(name), Icon { glyph } }
            }
            for (name, label) in MORE {
                button { key: "{name}", class: "tkey", onclick: move |_| press(name), "{label}" }
            }
            button { class: "tkey", onclick: move |_| async move {
                if document::eval("return await window.aureoTerm.paste()").await.ok().and_then(|v| v.as_bool()) != Some(true) {
                    crate::ui::toast(text::PASTE_FAILED);
                }
            }, "{text::PASTE}" }
        }
    }
}
