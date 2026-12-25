//! The task at hand: how it stands, each step as it happens, and a question.

use dioxus::prelude::*;

use crate::config::pilot_strings as text;
use crate::pilot::{self, Question, State, Step};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::Move;

pub fn orb_class(state: State) -> &'static str {
    match state {
        State::Listening => "orb listening",
        State::Thinking | State::Acting => "orb thinking",
        State::Speaking => "orb speaking",
        _ => "orb idle",
    }
}

/// How the petals move for a state. When it is over they are drawn once more and rest.
pub fn orb_move(state: State) -> Move {
    match state {
        State::Listening | State::Speaking => Move::Wave,
        State::Thinking | State::Acting => Move::Loop,
        _ => Move::Draw,
    }
}

pub fn state_label(state: State) -> &'static str {
    match state {
        State::Idle => text::TAP_AND_SAY,
        State::Listening => text::LISTENING,
        State::Thinking => text::THINKING,
        State::Acting => text::ACTING,
        State::Speaking => text::SPEAKING,
        State::Asking => text::ASKING,
        State::Done => text::FINISHED,
        State::Failed => text::FAILED,
        State::Cancelled => text::CANCELLED,
    }
}

/// Steps as a quiet list with a mark each.
#[component]
pub fn StepList(steps: Vec<Step>) -> Element {
    rsx! {
        ol { class: "pilot-steps",
            for (i, s) in steps.into_iter().enumerate() {
                li { key: "{i}", class: match s.ok { Some(true) => "ok", Some(false) => "bad", None => "now" },
                    i { "aria-hidden": "true", match s.ok { Some(true) => rsx! { Icon { glyph: Glyph::Check } }, Some(false) => rsx! { Icon { glyph: Glyph::Close } }, None => rsx! {} } }
                    span { "{s.text}" if s.ok == Some(false) && !s.detail.is_empty() { small { class: "muted", "{s.detail}" } } }
                }
            }
        }
    }
}

#[component]
pub fn AskCard(question: Question) -> Element {
    rsx! {
        div { class: "approval pilot-ask", role: "alertdialog", "aria-label": "{question.text}",
            div { class: "approval-head", strong { "{question.text}" } }
            if question.confirm {
                div { class: "approval-actions",
                    button { class: "outline", onclick: move |_| pilot::answer(false), if question.offer { "{text::NOT_NOW}" } else { "{text::CANCEL}" } }
                    button { class: "primary", onclick: move |_| pilot::answer(true), if question.offer { "{text::OPEN}" } else { "{text::ALLOW}" } }
                }
            } else {
                for option in question.options {
                    { let words = option.clone(); rsx! { button { key: "{option}", class: "sheet-row", onclick: move |_| pilot::reply(&words), "{option}" } } }
                }
            }
        }
    }
}
