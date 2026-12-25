//! Setting up the terminal on a phone, once.

use std::time::Duration;

use dioxus::prelude::*;

use crate::config::terminal_strings as text;
use crate::terminal::setup::{self, State, Step};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::TerminalIcon;

/// State of the set-up, followed while it changes.
pub fn use_set_up() -> Signal<State> {
    let mut set_up = use_signal(setup::state);
    use_future(move || async move {
        loop {
            let now = setup::state();
            let still = now == State::Ready;
            if *set_up.peek() != now {
                set_up.set(now);
            }
            tokio::time::sleep(Duration::from_millis(if still { 1500 } else { 150 })).await;
        }
    });
    set_up
}

const STEPS: [(Step, &str); 3] = [
    (Step::Fetch, text::STEP_FETCH),
    (Step::Unpack, text::STEP_UNPACK),
    (Step::Tools, text::STEP_TOOLS),
];

#[component]
pub fn SetUpCard(set_up: Signal<State>) -> Element {
    let state = set_up();
    rsx! {
        div { class: "code-hello",
            TerminalIcon {}
            h2 { "{text::SETUP_TITLE}" }
            p { class: "muted", "{text::SETUP_TEXT}" }
        }
        match state {
            State::Busy { step, done, line } => {
                let at = STEPS.iter().position(|(s, _)| *s == step).unwrap_or(0);
                let percent = (done * 100.0).floor();
                rsx! {
                    div { class: "setup-steps", role: "status",
                        div { class: "setup-all", strong { "{percent}%" } small { class: "muted", if line.is_empty() { "\u{a0}" } else { "{line}" } } }
                        div { class: "gauge", role: "progressbar", "aria-valuenow": "{percent}", i { style: "transform: scaleX({done})" } }
                        for (i, (_, label)) in STEPS.iter().enumerate() {
                            div { key: "{label}", class: if i < at { "setup-step done" } else if i == at { "setup-step now" } else { "setup-step" },
                                span { class: "setup-mark", if i < at { Icon { glyph: Glyph::Check } } else { "{i + 1}" } }
                                strong { "{label}" }
                            }
                        }
                    }
                    p { class: "muted center", "{text::SETUP_LEAVE}" }
                }
            }
            State::Removing => rsx! { p { class: "muted center", role: "status", "{text::REMOVING}" } },
            other => rsx! {
                ul { class: "setup-list",
                    for (glyph, line) in [(Glyph::Terminal, text::POINT_SHELL), (Glyph::Play, text::POINT_RUN), (Glyph::Shield, text::POINT_SAFE)] {
                        li { key: "{line}", Icon { glyph } span { "{line}" } }
                    }
                }
                if let State::Failed(why) = &other { div { class: "error", role: "alert", span { "{why}" } } }
                button { class: "primary wide", onclick: move |_| { setup::start(); set_up.set(setup::state()); },
                    if matches!(other, State::Failed(_)) { "{text::TRY_AGAIN}" } else { "{text::SET_UP}" } }
                p { class: "muted center", "{text::SETUP_SIZE}" }
            },
        }
    }
}
