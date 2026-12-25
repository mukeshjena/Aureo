//! A question of the model as a card: options to tap, an answer in one's own words, or
//! leaving the choice to it.

use dioxus::prelude::*;

use crate::agent::protocol::ask::{self, Question};
use crate::config::code_strings as text;
use crate::ui::components::icon::{Glyph, Icon};

/// Without `on_answer` the card only shows what was `marked`. An answer of `None` skips.
#[component]
pub fn AskCard(
    question: Question,
    #[props(default)] marked: Vec<usize>,
    on_answer: Option<EventHandler<Option<String>>>,
) -> Element {
    let mut checked = use_signal(Vec::<usize>::new);
    let mut writing = use_signal(|| false);
    let mut own = use_signal(String::new);
    let open = on_answer.is_some();
    let multi = question.multi;
    // An open question has nothing to tap, so its field is there at once.
    let field = open && (writing() || question.options.is_empty());
    let titles: Vec<String> = question.options.iter().map(|c| c.title.clone()).collect();
    let send = use_callback(move |()| {
        let mut said: Vec<String> = checked
            .peek()
            .iter()
            .filter_map(|i| titles.get(*i).cloned())
            .collect();
        let typed = own.peek().trim().to_string();
        if !typed.is_empty() {
            said.push(typed);
        }
        if let (false, Some(answer)) = (said.is_empty(), on_answer) {
            answer.call(Some(said.join(", ")));
        }
    });
    let ready = !own.read().trim().is_empty() || !checked.read().is_empty();
    rsx! {
        div { class: if open { "ask-card open" } else { "ask-card" }, role: "group", "aria-label": "{question.question}",
            p { class: "ask-question", "{question.question}" }
            if open && multi && !question.options.is_empty() { small { class: "muted", "{text::ASK_PICK}" } }
            for (i, c) in question.options.iter().enumerate() {
                {
                    let on = marked.contains(&i) || checked.read().contains(&i);
                    let title = c.title.clone();
                    rsx! {
                        button { key: "{i}", class: if on { "ask-row on" } else { "ask-row" }, disabled: !open,
                            role: if multi { "checkbox" } else { "button" },
                            "aria-checked": if multi { Some(on.to_string()) } else { None },
                            "aria-current": if !multi && on { Some("true") } else { None },
                            onclick: move |_| {
                                if multi {
                                    let mut list = checked.write();
                                    match list.iter().position(|n| *n == i) {
                                        Some(at) => { list.remove(at); }
                                        None => { list.push(i); list.sort_unstable(); }
                                    }
                                } else if let Some(answer) = on_answer {
                                    answer.call(Some(title.clone()));
                                }
                            },
                            if multi { span { class: "ask-box", "aria-hidden": "true", if on { Icon { glyph: Glyph::Check } } } }
                            span { class: "grow",
                                strong { "{c.title}" }
                                if !c.hint.is_empty() { small { "{c.hint}" } }
                            }
                            if on && !multi { Icon { glyph: Glyph::Check } }
                        }
                    }
                }
            }
            if open && !field {
                button { class: "ask-row other", onclick: move |_| writing.set(true), span { class: "grow", "{text::ASK_OTHER}" } }
            }
            if field {
                input { class: "field ask-own", "aria-label": text::ASK_TYPE, placeholder: text::ASK_TYPE, value: "{own}",
                    onmounted: move |e| async move { if writing() { let _ = e.set_focus(true).await; } },
                    oninput: move |e| own.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter && !e.is_composing() { e.prevent_default(); send.call(()); } }
            }
            if let Some(answer) = on_answer {
                div { class: "ask-actions",
                    button { class: "outline", onclick: move |_| answer.call(None), "{text::ASK_SKIP}" }
                    if multi || field { button { class: "primary", disabled: !ready, onclick: move |_| send.call(()), "{text::ASK_SEND}" } }
                }
            }
        }
    }
}

/// The questions under a reply in chat, asked one after another. `said` is the message that
/// followed; once all are answered `on_say` sends the answers as the next one.
#[component]
pub fn ChatAsks(
    asks: Vec<Question>,
    answerable: bool,
    said: Option<String>,
    on_say: EventHandler<String>,
) -> Element {
    let mut answers = use_signal(Vec::<String>::new);
    let done = answers.read().len();
    let all = asks.clone();
    let count = asks.len();
    // Of an older reply every question shows; of the newest only those reached.
    let shown = if answerable { done + 1 } else { count };
    rsx! {
        for (i, question) in asks.into_iter().enumerate().take(shown) {
            {
                let given = answers.read().get(i).cloned();
                let marked = match given.or(said.clone()) {
                    Some(said) => ask::picked(&question, &said),
                    None => Vec::new(),
                };
                let all = all.clone();
                let answer = (answerable && i == done).then(|| EventHandler::new(move |words: Option<String>| {
                    let mut list = answers.peek().clone();
                    list.push(words.unwrap_or_else(|| text::ASK_SKIP.to_string()));
                    if list.len() == count {
                        on_say.call(ask::reply(&all, &list));
                    }
                    answers.set(list);
                }));
                rsx! {
                    AskCard { key: "{i}", question, marked, on_answer: answer }
                }
            }
        }
        if answerable && count > 1 && done < count { small { class: "muted", "{done + 1} {text::ASK_COUNT_OF} {count}" } }
    }
}
