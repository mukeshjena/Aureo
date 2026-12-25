//! Fields for a server of one's own, and for a key.

use dioxus::prelude::*;

use crate::config::code_strings as text;
use crate::mcp::Link;
use crate::ui::components::forms::secret::SecretField;

/// An address becomes a web server; anything else is a command for the terminal.
fn link_of(typed: &str) -> Option<Link> {
    let t = typed.trim();
    match t {
        "" => None,
        _ if t.starts_with("https://") || t.starts_with("http://") => Some(Link::Url(t.into())),
        _ => Some(Link::Command(t.into())),
    }
}

/// A name the model can use, made from what was typed.
fn name_of(typed: &str) -> String {
    let clean: String = typed
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    clean.trim_matches('-').chars().take(30).collect()
}

#[component]
pub fn AddForm(on_add: Callback<(String, Link, String)>) -> Element {
    let mut name = use_signal(String::new);
    let mut link = use_signal(String::new);
    let key = use_signal(String::new);
    let whole = !name_of(&name.read()).is_empty() && link_of(&link.read()).is_some();
    rsx! {
        div { class: "shelf-form",
            input { "aria-label": text::CONNECT_NAME, placeholder: text::CONNECT_NAME, value: "{name}", oninput: move |e| name.set(e.value()) }
            input { "aria-label": text::CONNECT_LINK, placeholder: text::CONNECT_LINK, autocapitalize: "off", autocomplete: "off", spellcheck: "false", value: "{link}", oninput: move |e| link.set(e.value()) }
            SecretField { label: text::CONNECT_KEY, place: text::CONNECT_KEY_MAYBE, value: key }
            button { class: "primary wide", disabled: !whole, onclick: move |_| {
                if let Some(l) = link_of(&link.peek()) { on_add.call((name_of(&name.peek()), l, key.peek().clone())); }
            }, "{text::CONNECT_ADD}" }
        }
    }
}

#[component]
pub fn KeyRow(has: bool, from: Option<String>, on_key: Callback<String>) -> Element {
    let mut key = use_signal(String::new);
    rsx! {
        div { class: "rename-row fits",
            SecretField { label: text::CONNECT_KEY, place: if has { text::CONNECT_KEY_SAVED } else { text::CONNECT_KEY }, value: key }
            button { class: "solid", disabled: key.read().trim().is_empty(), onclick: move |_| { on_key.call(key.peek().clone()); key.set(String::new()); }, "{text::CONNECT_SAVE}" }
        }
        if let Some(url) = from.filter(|_| !has) { button { class: "link-btn", onclick: move |_| crate::ui::open_outside(&url), "{text::CONNECT_GET_KEY}" } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_and_commands_are_told_apart() {
        assert_eq!(
            link_of(" https://a.b/mcp "),
            Some(Link::Url("https://a.b/mcp".into()))
        );
        assert_eq!(link_of("npx -y x"), Some(Link::Command("npx -y x".into())));
        assert_eq!(link_of("  "), None);
        assert_eq!(name_of(" My Server! "), "my-server");
    }
}
