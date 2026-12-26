//! The questions at the end of a phase. An answer shows at once whether it was right, and why.

use dioxus::prelude::*;

use super::strings as text;
use crate::learn::marks::Tally;
use crate::learn::roadmap::Quiz;
use crate::markdown::render::Line;
use crate::markdown::Markdown;
use crate::ui::components::icon::{Glyph, Icon};

/// The letter in front of an option.
fn letter(i: usize) -> char {
    char::from(b'A' + (i % 26) as u8)
}

/// How an option looks once the question is answered.
fn state(q: &Quiz, i: usize, picked: Option<usize>) -> &'static str {
    match picked {
        None => "",
        Some(_) if q.right.contains(&i) => " right",
        Some(p) if p == i => " wrong",
        Some(_) => " other",
    }
}

#[component]
pub fn Question(
    n: usize,
    quiz: Quiz,
    picked: Option<usize>,
    /// Missing while the question is still being written.
    on_pick: Option<EventHandler<usize>>,
) -> Element {
    let good = picked.is_some_and(|p| quiz.right.contains(&p));
    rsx! {
        div { class: "quiz-card", role: "group",
            div { class: "quiz-ask", span { class: "quiz-n", "{n + 1}" } div { class: "grow", Markdown { text: quiz.question.clone() } } }
            for (i, option) in quiz.options.iter().enumerate() {
                button { key: "{i}", class: "quiz-pick{state(&quiz, i, picked)}", disabled: on_pick.is_none() || picked.is_some(),
                    "aria-current": if picked == Some(i) { Some("true") } else { None },
                    onclick: move |_| if let Some(pick) = on_pick { pick.call(i) },
                    span { class: "quiz-badge", "aria-hidden": "true",
                        match state(&quiz, i, picked) {
                            " right" => rsx! { Icon { glyph: Glyph::Check } },
                            " wrong" => rsx! { Icon { glyph: Glyph::Close } },
                            _ => rsx! { "{letter(i)}" },
                        }
                    }
                    span { class: "grow", Line { text: option.clone() } }
                }
            }
            if picked.is_some() {
                div { class: if good { "quiz-why good" } else { "quiz-why" }, role: "status",
                    Icon { glyph: Glyph::Bulb }
                    div { class: "grow",
                        strong { if good { "{text::RIGHT}" } else { "{text::NOT_RIGHT}" } }
                        if !quiz.why.is_empty() { Markdown { text: quiz.why.clone() } }
                    }
                }
            }
        }
    }
}

/// All questions with the score. `on_pick` gets the question and the option.
#[component]
pub fn QuizPart(
    quiz: Vec<Quiz>,
    tally: Tally,
    on_pick: Option<EventHandler<(usize, usize)>>,
    /// Opens the questions that were answered wrong once more.
    on_again: EventHandler<()>,
) -> Element {
    let (asked, answered) = (quiz.len(), tally.answered());
    rsx! {
        div { class: "road-quiz",
            div { class: "road-sub",
                strong { "{text::QUIZ}" }
                if answered > 0 { span { "{tally.right} {text::OF} {asked} {text::SCORE}" } }
            }
            if answered == 0 && on_pick.is_some() { p { class: "road-hint", "{text::QUIZ_HINT}" } }
            for (n, q) in quiz.into_iter().enumerate() {
                Question { key: "{n}", n, quiz: q, picked: tally.picked.get(n).copied().flatten(),
                    on_pick: on_pick.map(|pick| EventHandler::new(move |i| pick.call((n, i)))) }
            }
            if answered == asked && tally.right < asked {
                button { class: "outline road-again", onclick: move |_| on_again.call(()), Icon { glyph: Glyph::Again } "{text::AGAIN}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_shows_the_right_option_and_the_slip() {
        let q = Quiz {
            options: vec!["a".into(), "b".into(), "c".into()],
            right: vec![1],
            ..Quiz::default()
        };
        let look = |picked| (0..3).map(|i| state(&q, i, picked)).collect::<Vec<_>>();
        assert_eq!(look(None), ["", "", ""]);
        assert_eq!(look(Some(0)), [" wrong", " right", " other"]);
        assert_eq!(look(Some(1)), [" other", " right", " other"]);
        assert_eq!((letter(0), letter(3)), ('A', 'D'));
    }
}
