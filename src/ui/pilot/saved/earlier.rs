//! Tasks from before, each with its steps, to look at, to do again or to sweep away.

use dioxus::prelude::*;
use serde_json::Value;

use super::super::work::StepList;
use crate::config::pilot_strings as text;
use crate::markdown::render::Markdown;
use crate::pilot::Step;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::pilot::{self as store, Task};
use crate::ui::code::sheets::talks::ago;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::dust;

/// Tasks shown at first, and added by each "Show more".
const PAGE: usize = 10;

/// The stored steps of a task.
fn steps(stored: &str) -> Vec<Step> {
    let list: Vec<Value> = serde_json::from_str(stored).unwrap_or_default();
    list.iter()
        .map(|s| Step {
            text: s["text"].as_str().unwrap_or_default().to_string(),
            ok: s["ok"].as_bool(),
            detail: String::new(),
        })
        .collect()
}

#[component]
pub fn Earlier(
    ctx: Ctx,
    news: u32,
    /// Tasks since then stand in the conversation already.
    before: Option<i64>,
    on_again: EventHandler<String>,
    on_keep: EventHandler<String>,
) -> Element {
    let mut gone = use_signal(|| 0u32);
    let mut shown = use_signal(|| PAGE);
    let mut sure = use_signal(|| false);
    let mut open = use_signal(|| None::<String>);
    let reader = ctx.clone();
    // One more than is shown tells whether there are more.
    let tasks = use_memo(use_reactive((&news,), move |_| {
        let _ = gone();
        store::list(&reader.db, &reader.owner_id, shown() + 1).unwrap_or_default()
    }));
    let mut list: Vec<Task> = tasks.read().clone();
    let all = list.len();
    if let Some(began) = before {
        list.retain(|t| t.created_at < began);
    }
    if list.is_empty() && before.is_some() {
        return rsx! {};
    }
    if list.is_empty() {
        return rsx! { p { class: "muted pilot-empty", "{text::NOTHING_YET}" } };
    }
    let more = all > shown();
    list.truncate(shown());
    let now = now_secs();
    let clear_ctx = ctx.clone();
    rsx! {
        div { class: "shelf-head pilot-shelf",
            div { class: "section-title", "{text::EARLIER}" }
            button { class: "link-btn", onclick: move |_| sure.toggle(), "{text::DELETE_ALL}" }
        }
        if sure() {
            div { class: "pilot-sure", role: "alertdialog", "aria-label": text::DELETE_ALL_SURE,
                p { "{text::DELETE_ALL_SURE}" }
                div {
                    button { class: "outline", onclick: move |_| sure.set(false), "{text::CANCEL}" }
                    button { class: "danger-fill", onclick: move |_| {
                        sure.set(false);
                        let _ = store::clear(&clear_ctx.db, &clear_ctx.owner_id);
                        dust(".pilot-old", move || { shown.set(PAGE); gone += 1; });
                    }, "{text::DELETE_ALL}" }
                }
            }
        }
        div { class: "card-list pilot-earlier",
            for t in list {
                {
                    let unfolded = open().as_ref() == Some(&t.id);
                    let (id, row) = (t.id.clone(), format!("past-{}", t.id));
                    let (words, kept) = (t.request.clone(), t.request.clone());
                    let remove = {
                        let (ctx, id, row) = (ctx.clone(), t.id.clone(), format!("#{row}"));
                        std::rc::Rc::new(move || {
                            let _ = store::delete(&ctx.db, &ctx.owner_id, &id);
                            dust(&row, move || gone += 1);
                        })
                    };
                    let remove_too = remove.clone();
                    rsx! {
                        div { key: "{t.id}", id: "{row}", class: "pilot-old",
                            div { class: "swipe",
                                button { class: "item", "aria-expanded": "{unfolded}", onclick: move |_| open.set((!unfolded).then(|| id.clone())),
                                    i { class: if t.ok { "pilot-mark ok" } else { "pilot-mark bad" }, Icon { glyph: if t.ok { Glyph::Check } else { Glyph::Close } } }
                                    span { class: "grow", span { class: "pilot-words", "{t.request}" } small { class: "muted", if t.outcome == text::DECLINED { "{text::CANCELLED} · " } "{ago(t.created_at, now)}" } }
                                    span { class: if unfolded { "twist open" } else { "twist" }, Icon { glyph: Glyph::Chevron } }
                                }
                                div { class: "swipe-actions",
                                    button { class: "act danger", "aria-label": "{text::DELETE} {t.request}", onclick: move |_| remove(), Icon { glyph: Glyph::Trash } "{text::DELETE}" }
                                }
                            }
                            if unfolded {
                                div { class: "pilot-more",
                                    if !t.outcome.is_empty() { Markdown { text: t.outcome.clone() } }
                                    StepList { steps: steps(&t.steps) }
                                    div { class: "git-acts",
                                        // Words that were hidden cannot be asked again.
                                        if t.request != text::PRIVATE {
                                            button { class: "outline", onclick: move |_| { open.set(None); on_again.call(words.clone()); }, Icon { glyph: Glyph::Again } "{text::AGAIN}" }
                                            button { class: "outline", onclick: move |_| on_keep.call(kept.clone()), Icon { glyph: Glyph::Clock } "{text::SAVE_ROUTINE}" }
                                        }
                                        button { class: "outline by-mouse", onclick: move |_| remove_too(), Icon { glyph: Glyph::Trash } "{text::DELETE}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if more { button { class: "link-btn", onclick: move |_| shown += PAGE, "{text::SHOW_MORE}" } }
    }
}
