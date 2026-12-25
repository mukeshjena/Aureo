//! What the page printed, asked for and keeps, under the preview.

use dioxus::prelude::*;

use super::bridge::{fix_request, note, order, Asked};
use crate::config::code_strings as text;
use crate::ui::code::desk::Desk;
use crate::ui::components::icon::{Glyph, Icon};

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Console,
    Network,
    Storage,
}

/// The kept values of a page, by name.
fn values(store: &str) -> Vec<(String, String)> {
    let all: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(store).unwrap_or_default();
    all.into_iter()
        .map(|(k, v)| (k, v.as_str().map_or_else(|| v.to_string(), str::to_string)))
        .collect()
}

#[component]
pub fn Tools(
    page: String,
    desk: Desk,
    requests: Signal<Vec<Asked>>,
    store: Signal<String>,
    open: Signal<bool>,
    on_fix: EventHandler<String>,
    /// Empties what the page keeps.
    on_clear: EventHandler<()>,
) -> Element {
    let (mut open, mut requests) = (open, requests);
    let mut part = use_signal(|| Part::Console);
    let mut code = use_signal(String::new);
    let mut printed = desk.lines;
    let lines = (desk.lines)();
    let errors = lines.iter().any(|l| l.level == "error");
    let busy = desk.live.read().running;
    let kept = values(&store.read());
    let asked = requests.read().clone();
    let parts = [
        (Part::Console, text::CONSOLE, lines.len()),
        (Part::Network, text::NETWORK, asked.len()),
        (Part::Storage, text::STORAGE, kept.len()),
    ];
    let mut run = move || {
        let typed = code.peek().trim().to_string();
        if !typed.is_empty() {
            note(&mut printed.write(), "in".into(), typed.clone());
            order("run", &typed);
            code.set(String::new());
        }
    };
    let some = match part() {
        Part::Console => !lines.is_empty(),
        Part::Network => !asked.is_empty(),
        Part::Storage => !kept.is_empty(),
    };
    rsx! {
        div { class: "console", role: "region", "aria-label": text::TOOLS,
            div { class: "console-head",
                div { class: "console-parts", role: "tablist",
                    for (p, name, n) in parts {
                        button { key: "{name}", class: if part() == p { "on" } else { "" }, role: "tab", "aria-selected": "{part() == p}", onclick: move |_| part.set(p), "{name}" if n > 0 { small { "{n}" } } }
                    }
                }
                if some { button { class: "icon", "aria-label": text::CLEAR, title: text::CLEAR, onclick: move |_| match part() {
                    Part::Console => printed.set(Vec::new()),
                    Part::Network => requests.set(Vec::new()),
                    Part::Storage => on_clear.call(()),
                }, Icon { glyph: Glyph::Erase } } }
                button { class: "icon", "aria-label": text::CLOSE, title: text::CLOSE, onclick: move |_| open.set(false), Icon { glyph: Glyph::ChevronDown } }
            }
            div { class: "console-lines", role: "log",
                match part() {
                    Part::Console => rsx! {
                        if lines.is_empty() { p { class: "muted", "{text::CONSOLE_EMPTY}" } }
                        for (i, l) in lines.iter().enumerate() {
                            div { key: "{i}", class: "line {l.level}", span { "{l.text}" } if l.times > 1 { b { "{l.times}" } } }
                        }
                        if errors { button { class: "primary fix-all", disabled: busy, onclick: move |_| on_fix.call(fix_request(&page, &desk.lines.peek())), Icon { glyph: Glyph::Sparkle } "{text::FIX_ERRORS}" } }
                    },
                    Part::Network => rsx! {
                        if asked.is_empty() { p { class: "muted", "{text::NETWORK_EMPTY}" } }
                        for (i, Asked(method, url, status, ms)) in asked.iter().enumerate() {
                            div { key: "{i}", class: if *status == 0 || *status >= 400 { "line error" } else { "line" },
                                b { class: "how", "{method}" } span { "{url}" } small { if *status == 0 { "{text::NO_ANSWER}" } else { "{status}" } " \u{b7} {ms} ms" } }
                        }
                    },
                    Part::Storage => rsx! {
                        if kept.is_empty() { p { class: "muted", "{text::STORAGE_EMPTY}" } }
                        for (k, v) in kept.iter() {
                            div { key: "{k}", class: "line kept", span { strong { "{k}" } " {v}" }
                                button { class: "icon", "aria-label": "{text::DELETE} {k}", title: text::DELETE, onclick: { let k = k.clone(); move |_| order("forget", &k) }, Icon { glyph: Glyph::Close } } }
                        }
                    },
                }
            }
            if part() == Part::Console {
                div { class: "console-ask",
                    span { "aria-hidden": "true", "\u{203a}" }
                    input { "aria-label": text::RUN_CODE, placeholder: text::RUN_CODE, value: "{code}", autocapitalize: "off", autocomplete: "off", spellcheck: "false", enterkeyhint: "go",
                        oninput: move |e| code.set(e.value()),
                        onkeydown: move |e| if e.key() == Key::Enter { e.prevent_default(); run(); } }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::values;

    #[test]
    fn kept_values_are_listed() {
        let v = values(r#"{"n":"3","x":4}"#);
        assert_eq!(v, [("n".into(), "3".into()), ("x".into(), "4".into())]);
        assert!(values("broken").is_empty());
    }
}
