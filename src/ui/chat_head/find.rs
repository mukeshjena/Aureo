//! Finding words in the open conversation.

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::Nav;
use crate::ui::components::icon::{Glyph, Icon};

/// The bar over the conversation while `page.finding` is set.
#[component]
pub fn FindBar(mut page: Nav) -> Element {
    let mut words = use_signal(String::new);
    // The hit shown, and how many there are.
    let mut at = use_signal(|| (0usize, 0usize));
    // Only the newest question may set the count: answers can come late.
    let mut asked = use_signal(|| 0u32);
    let mut ask = move |js: String| {
        let turn = *asked.peek() + 1;
        asked.set(turn);
        let mut answer = document::eval(&format!("dioxus.send({js})"));
        spawn(async move {
            if let Ok(a) = answer.recv::<(usize, usize)>().await {
                if *asked.peek() == turn {
                    at.set(a);
                }
            }
        });
    };
    let mut step = move |d: i32| ask(format!("window.aureoStep({d})"));
    use_drop(|| {
        document::eval("window.aureoFound && window.aureoFound()");
    });
    let (n, all) = at();
    rsx! {
        div { class: "find-bar", role: "search",
            Icon { glyph: Glyph::Search }
            input { "aria-label": strings::FIND_IN_CHAT, placeholder: strings::FIND_IN_CHAT, value: "{words}", autocomplete: "off",
                onmounted: move |e| { spawn(async move { let _ = e.set_focus(true).await; }); },
                oninput: move |e| {
                    words.set(e.value());
                    let q = serde_json::to_string(e.value().trim()).unwrap_or_default();
                    ask(format!("window.aureoFind({q})"));
                },
                onkeydown: move |e| if e.key() == Key::Enter {
                    e.prevent_default();
                    step(if e.modifiers().shift() { 1 } else { -1 });
                } }
            span { class: "find-count", role: "status", if !words.read().trim().is_empty() { "{n}/{all}" } }
            button { class: "icon", "aria-label": strings::FIND_UP, disabled: all < 2, onclick: move |_| step(-1), Icon { glyph: Glyph::ArrowUp } }
            button { class: "icon", "aria-label": strings::FIND_DOWN, disabled: all < 2, onclick: move |_| step(1), Icon { glyph: Glyph::ArrowDown } }
            button { class: "icon", "aria-label": strings::SHEET_CLOSE, onclick: move |_| page.finding.set(false), Icon { glyph: Glyph::Close } }
        }
    }
}
