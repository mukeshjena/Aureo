//! The conversation: what was said on both sides, with the steps where they were done.

use dioxus::prelude::*;

use super::answer::Answer;
use super::work::StepList;
use crate::config::pilot_strings as text;
use crate::pilot::{self, Line, Live, Round, State, Step, Wish};
use crate::ui::components::icon::{Glyph, Icon};

/// A piece of the conversation, in the order it is read.
#[derive(Debug, Clone, PartialEq)]
enum Part {
    Said(Line),
    Did(Vec<Step>),
}

/// Puts the steps between the words that were said before and after them.
fn parts(lines: &[Line], steps: &[Step]) -> Vec<Part> {
    let mut out = Vec::new();
    let mut shown = 0;
    for line in lines {
        let until = line.after.min(steps.len());
        if until > shown {
            out.push(Part::Did(steps[shown..until].to_vec()));
            shown = until;
        }
        out.push(Part::Said(line.clone()));
    }
    if shown < steps.len() {
        out.push(Part::Did(steps[shown..].to_vec()));
    }
    out
}

#[component]
fn Said(line: Line) -> Element {
    rsx! {
        if line.mine {
            div { class: "msg user", div { class: "bubble", span { class: "sr-only", "{text::YOU_SAID}: " } "{line.text}" } }
        } else {
            if !line.text.is_empty() {
                p { class: "pilot-reply", span { class: "sr-only", "{text::PILOT_SAID}: " } "{line.text}" }
            }
            Answer { written: line.written.clone(), sources: line.sources.clone() }
        }
    }
}

/// An earlier task. Its steps are folded up, for what came of it matters more by now.
#[component]
fn Before(round: Round) -> Element {
    let count = round.steps.len();
    let last = round.lines.iter().rposition(|l| l.mine).unwrap_or(0);
    rsx! {
        div { class: "pilot-round",
            for (i, line) in round.lines.into_iter().enumerate() {
                Said { key: "{i}", line }
                if i == last && count > 0 {
                    details { key: "steps-{i}", class: "pilot-did",
                        summary { "{text::STEPS_DONE} · {count}" span { class: "twist", Icon { glyph: Glyph::Chevron } } }
                        StepList { steps: round.steps.clone() }
                    }
                }
            }
        }
    }
}

/// What waits for the end of the task, each with a way to leave it out.
#[component]
fn Waiting(wishes: Vec<Wish>) -> Element {
    rsx! {
        ul { class: "pilot-next", "aria-label": text::COMES_NEXT,
            for (i, w) in wishes.into_iter().enumerate() {
                li { key: "{w.id}",
                    Icon { glyph: Glyph::Clock }
                    span { if i == 0 { small { class: "muted", "{text::COMES_NEXT}" } } "{w.words}" }
                    button { class: "icon", "aria-label": "{text::LEAVE_OUT} {w.words}", title: text::LEAVE_OUT, onclick: move |_| pilot::drop_wish(w.id), Icon { glyph: Glyph::Close } }
                }
            }
        }
    }
}

#[component]
pub fn Talk(live: Live, on_again: EventHandler<String>) -> Element {
    let words = live.request.clone();
    let mut lines = live.lines.clone();
    // The card below asks it already.
    let asked = live.question.as_ref().map(|q| q.text.trim());
    if asked.is_some() && lines.last().map(|l| l.text.as_str()) == asked {
        lines.pop();
    }
    // An answer that is being written belongs to no line yet.
    let open = !live.written.is_empty() && !lines.iter().any(|l| l.written == live.written);
    let hears = live.ears && !live.heard.is_empty();
    rsx! {
        section { class: "pilot-task", role: "log",
            for (i, round) in live.rounds.iter().enumerate() {
                Before { key: "{i}", round: round.clone() }
            }
            for (i, part) in parts(&lines, &live.steps).into_iter().enumerate() {
                match part {
                    Part::Said(line) => rsx! { Said { key: "{i}", line } },
                    Part::Did(steps) => rsx! { StepList { key: "{i}", steps } },
                }
            }
            if open { Answer { written: live.written.clone(), sources: Vec::new() } }
            if hears { div { class: "msg user", div { class: "bubble hearing", "{live.heard}" } } }
            if !live.running && matches!(live.state, State::Failed | State::Cancelled) {
                button { class: "outline", onclick: move |_| on_again.call(words.clone()), Icon { glyph: Glyph::Again } "{text::AGAIN}" }
            }
            if !live.queue.is_empty() { Waiting { wishes: live.queue.clone() } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_stand_where_they_were_done() {
        let step = |text: &str| Step {
            text: text.into(),
            ..Step::default()
        };
        let line = |text: &str, after| Line {
            text: text.into(),
            after,
            ..Line::default()
        };
        let steps = [step("a"), step("b"), step("c")];
        let lines = [line("one", 0), line("two", 2), line("three", 2)];
        let all = parts(&lines, &steps);
        assert_eq!(
            all,
            [
                Part::Said(lines[0].clone()),
                Part::Did(steps[..2].to_vec()),
                Part::Said(lines[1].clone()),
                Part::Said(lines[2].clone()),
                Part::Did(steps[2..].to_vec()),
            ]
        );
        // More steps than there are is no reason to fall over.
        assert_eq!(parts(&[line("x", 9)], &[]).len(), 1);
    }
}
