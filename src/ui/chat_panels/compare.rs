//! Replies to the same question beside each other, and asking one more model.

use dioxus::prelude::*;

use crate::config::care_strings as text;
use crate::domain::Message;
use crate::online::{content, ran};
use crate::state::session::Nav;
use crate::ui::chat::thinking::ran::Said;
use crate::ui::components::forms::dropdown::Choice;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::SheetFrame;

/// Who wrote a reply, and how long it took.
fn head(m: &Message, choices: &[Choice]) -> (String, String) {
    let by = choices.iter().find(|c| Some(&c.0) == m.profile_id.as_ref());
    let name = by.map_or_else(|| text::A_MODEL.to_string(), |c| c.1.clone());
    let mut facts = Vec::new();
    facts.extend(
        m.total_ms
            .map(|ms| format!("{:.1} s", f64::from(ms) / 1000.0)),
    );
    facts.extend(m.tokens_out.map(|n| format!("{n} tokens")));
    (name, facts.join(" \u{b7} "))
}

#[component]
pub fn Compare(
    page: Nav,
    /// All replies to the question, oldest first.
    replies: Vec<Message>,
    /// The one the chat goes on from.
    shown: String,
    choices: Vec<Choice>,
    /// What the next one has written so far.
    writing: Option<String>,
    busy: bool,
    can_ask: bool,
    on_ask: EventHandler<String>,
    on_keep: EventHandler<String>,
) -> Element {
    let mut page = page;
    let mut asking = use_signal(|| false);
    let used: Vec<String> = replies
        .iter()
        .filter_map(|m| m.profile_id.clone())
        .collect();
    let fresh: Vec<Choice> = choices
        .iter()
        .filter(|c| !used.contains(&c.0))
        .cloned()
        .collect();
    rsx! {
        SheetFrame { page, title: text::COMPARE.to_string(), wide: true,
            div { class: "compare",
                if busy {
                    article { class: "compare-one", header { strong { "{text::WRITING}" } }
                        div { class: "compare-text", Said { content: writing.unwrap_or_default(), sources: Vec::new() } } }
                }
                // The newest first: it is the one just asked for.
                for m in replies.into_iter().rev() {
                    article { key: "{m.id}", class: if m.id == shown { "compare-one kept" } else { "compare-one" },
                        header { strong { "{head(&m, &choices).0}" } small { "{head(&m, &choices).1}" } }
                        div { class: "compare-text", Said { content: ran::answer(&content::view(&m.content).reply), sources: Vec::new(), message: m.id.clone(), busy: true } }
                        button { class: if m.id == shown { "outline" } else { "solid" }, disabled: busy, onclick: { let id = m.id.clone(); move |_| { on_keep.call(id.clone()); page.sheet.set(None); } },
                            if m.id == shown { Icon { glyph: Glyph::Check } "{text::KEPT}" } else { "{text::KEEP}" } }
                    }
                }
            }
            if can_ask && !fresh.is_empty() {
                button { class: "compare-ask", disabled: busy, "aria-expanded": "{asking()}", onclick: move |_| asking.toggle(), Icon { glyph: Glyph::Plus } "{text::ASK_ANOTHER}" }
                if asking() && !busy {
                    div { class: "drop-list",
                        for (id, name, aside) in fresh {
                            button { key: "{id}", class: "drop-row", onclick: move |_| { asking.set(false); on_ask.call(id.clone()); },
                                span { class: "drop-name", "{name}" if !aside.is_empty() { small { "{aside}" } } } }
                        }
                    }
                }
            }
        }
    }
}
