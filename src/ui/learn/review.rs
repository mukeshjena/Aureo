//! Questions of earlier quizzes that are due again, one after the other.

use dioxus::prelude::*;

use super::quiz::Question;
use crate::config::care_strings as text;
use crate::learn::roadmap::Quiz;
use crate::state::session::Nav;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::reviews::{self, Card};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::page_header::PageHeader;

/// Questions in one sitting.
const SITTING: usize = 20;

/// Tells the phone when to remind of the next question; early enough to be of use, and never at
/// night.
pub fn remind(ctx: &Ctx) {
    let next = reviews::ahead(&ctx.db, &ctx.owner_id)
        .ok()
        .and_then(|a| a.1);
    crate::pilot::remind(next, text::REVIEW_READY, "page:review");
}

/// "in 3 days"
fn when(due: i64, now: i64) -> String {
    match (due - now + 86_399) / 86_400 {
        ..=1 => text::TOMORROW.to_string(),
        n => format!("{} {n} {}", text::IN, text::DAYS),
    }
}

#[component]
pub fn ReviewPage(ctx: Ctx, page: Nav) -> Element {
    let mut page = page;
    let mut list = use_signal(|| {
        reviews::due(&ctx.db, &ctx.owner_id, now_secs(), SITTING).unwrap_or_default()
    });
    let all = use_hook(|| list.peek().len());
    let mut picked = use_signal(|| None::<usize>);
    let mut good = use_signal(|| 0usize);
    let c_drop = ctx.clone();
    let left = list.read().len();
    let now: Option<Card> = list.read().first().cloned();
    let ahead = reviews::ahead(&ctx.db, &ctx.owner_id).unwrap_or_default();
    rsx! {
        main { class: "main",
            PageHeader { title: text::REVIEW.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column review",
                if let Some(card) = now {
                    div { class: "review-top", small { class: "muted", "{all - left + 1} / {all}" } strong { "{card.course}" } }
                    div { class: "gauge", i { style: "transform: scaleX({(all - left) as f64 / all.max(1) as f64})" } }
                    // One of a list, so that the next question begins anew.
                    for one in [card.clone()] {
                    Question { key: "{one.id}", n: all - left,
                        quiz: Quiz { question: one.question.clone(), options: one.options.clone(), right: one.right.clone(), why: one.why.clone() },
                        picked: picked(),
                        on_pick: { let (card, ctx) = (one.clone(), ctx.clone()); move |i: usize| {
                            if picked.peek().is_some() { return; }
                            let right = card.right.contains(&i);
                            picked.set(Some(i));
                            if right { good += 1; }
                            let _ = reviews::answered(&ctx.db, &ctx.owner_id, &card, right, now_secs());
                            remind(&ctx);
                        } }
                    }
                    }
                    if picked().is_some() {
                        button { class: "primary wide", onclick: move |_| { picked.set(None); list.write().remove(0); }, if left > 1 { "{text::NEXT_ONE}" } else { "{text::FINISH}" } }
                    } else {
                        button { class: "link-btn quiet", onclick: move |_| {
                            let _ = reviews::drop(&c_drop.db, &c_drop.owner_id, &card.id);
                            list.write().remove(0);
                        }, "{text::NEVER_AGAIN}" }
                    }
                } else {
                    div { class: "mem-empty",
                        span { class: "mark-tile", Icon { glyph: Glyph::Bulb } }
                        h2 { if all > 0 { "{good} / {all}" } else { "{text::NOTHING_DUE}" } }
                        p { class: "muted",
                            if let (_, Some(due)) = ahead { "{ahead.0} {text::QUESTIONS_KEPT} {when(due, now_secs())}." } else { "{text::REVIEW_HINT}" } }
                    }
                }
            } }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_next_time_reads_well() {
        assert_eq!(super::when(100, 50), "tomorrow");
        assert_eq!(super::when(86_400 * 3, 0), "in 3 days");
    }
}
