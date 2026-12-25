//! Requests kept for using again.

use dioxus::prelude::*;

use super::SheetFrame;
use crate::config::strings;
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::ui::components::icon::{Glyph, Icon};

/// Setting that holds them, newest first.
const KEY: &str = "chat.prompts";
/// Kept at most.
const MOST: usize = 100;

fn load(ctx: &Ctx) -> Vec<String> {
    let saved = settings::get(&ctx.db, &ctx.owner_id, KEY).ok().flatten();
    saved
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn store(ctx: &Ctx, list: &[String]) {
    let text = serde_json::to_string(list).unwrap_or_default();
    let _ = settings::set(&ctx.db, &ctx.owner_id, KEY, &text);
}

/// Puts `words` first in `list`; the same words are kept once.
fn with(mut list: Vec<String>, words: &str) -> Vec<String> {
    let words = words.trim().to_string();
    if words.is_empty() {
        return list;
    }
    list.retain(|w| *w != words);
    list.insert(0, words);
    list.truncate(MOST);
    list
}

/// Keeps `words` for later.
pub fn keep(ctx: &Ctx, words: &str) {
    store(ctx, &with(load(ctx), words));
}

#[component]
pub fn PromptsSheet(ctx: Ctx, mut page: Nav) -> Element {
    let mut list = use_signal(|| load(&ctx));
    let mut draft = use_signal(String::new);
    let c_add = ctx.clone();
    let add = move |_| {
        keep(&c_add, &draft.peek());
        list.set(load(&c_add));
        draft.set(String::new());
    };
    let empty = list.read().is_empty();
    rsx! {
        SheetFrame { page, title: strings::PROMPTS.to_string(), form: true,
            div { class: "talks",
                div { class: "prompt-new",
                    textarea { rows: "2", "aria-label": strings::PROMPT_NEW, placeholder: strings::PROMPT_NEW, value: "{draft}", oninput: move |e| draft.set(e.value()) }
                    button { class: "primary", disabled: draft.read().trim().is_empty(), onclick: add, "{strings::SAVE}" }
                }
                if empty { p { class: "muted pad-in", "{strings::PROMPTS_EMPTY}" } }
                for (i, words) in list().into_iter().enumerate() {
                    {
                        let ctx = ctx.clone();
                        let put = serde_json::to_string(&words).unwrap_or_default();
                        rsx! {
                            div { key: "{words}", class: "talk",
                                button { class: "talk-main", title: "{words}", onclick: move |_| {
                                        page.sheet.set(None);
                                        document::eval(&format!("setTimeout(function(){{window.aureoPut({put})}},60)"));
                                    }, span { class: "prompt-text", "{words}" } }
                                button { class: "icon", "aria-label": "{strings::DELETE_PROFILE}", onclick: move |_| {
                                        list.write().remove(i);
                                        store(&ctx, &list.peek());
                                    }, Icon { glyph: Glyph::Trash } }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::with;

    #[test]
    fn a_prompt_is_kept_once_and_first() {
        let list = with(with(with(Vec::new(), "a"), " b "), "a");
        assert_eq!(list, ["a", "b"]);
        assert_eq!(with(list, "  ").len(), 2);
    }
}
