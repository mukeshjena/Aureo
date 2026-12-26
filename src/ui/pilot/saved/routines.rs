//! Routines: requests saved to run by a tap, or by themselves at a time of day.

use dioxus::prelude::*;

use super::form::{cue_name, Draft, RoutineForm};
use crate::config::{care_strings as care, pilot_strings as text};
use crate::pilot;
use crate::state::session::{Nav, Page};
use crate::state::Ctx;
use crate::storage::repos::routines::{self as store, Routine};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::page_header::PageHeader;
use crate::ui::dust;

/// "Every day", "Monday to Friday" or "Mon, Wed".
fn days(set: u8) -> String {
    match set {
        store::EVERY_DAY => text::EVERY_DAY.to_string(),
        store::WORKDAYS => text::WORKDAYS.to_string(),
        store::WEEKEND => text::WEEKEND.to_string(),
        _ => (text::DAYS.iter().enumerate())
            .filter(|(i, _)| set & (1 << i) != 0)
            .map(|(_, day)| &day[..3])
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// Begins to watch how something is done, or ends that and offers the steps as a routine.
fn teach(mut lesson: Signal<bool>, mut draft: Signal<Option<Draft>>) {
    let on = lesson();
    spawn(async move {
        if !on {
            let begun = tokio::task::spawn_blocking(pilot::show_me).await;
            match begun.unwrap_or_else(|e| Err(e.to_string())) {
                Ok(()) => lesson.set(true),
                Err(e) => crate::ui::toast(&e),
            }
            return;
        }
        lesson.set(false);
        let seen = tokio::task::spawn_blocking(pilot::shown).await;
        match seen.unwrap_or_else(|e| Err(e.to_string())) {
            Ok(words) if words.is_empty() => crate::ui::toast(care::NOTHING_SHOWN),
            Ok(words) => draft.set(Some(Draft::of(words))),
            Err(e) => crate::ui::toast(&e),
        }
    });
}

#[component]
pub fn RoutinesPage(ctx: Ctx, page: Nav) -> Element {
    let mut nav = page;
    let mut changed = use_signal(|| 0u32);
    let mut draft = use_signal(|| nav.routine.write().take().map(Draft::of));
    let lesson = use_signal(|| false);
    let reader = ctx.clone();
    let list = use_memo(move || {
        let _ = changed();
        store::list(&reader.db, &reader.owner_id).unwrap_or_default()
    });
    let list: Vec<Routine> = list.read().clone();
    let run = {
        let ctx = ctx.clone();
        use_callback(move |words: String| {
            pilot::ask(&ctx, &words);
            nav.back();
            nav.set(Page::Pilot);
        })
    };
    let remove = {
        let ctx = ctx.clone();
        use_callback(move |id: String| {
            let _ = store::delete(&ctx.db, &ctx.owner_id, &id);
            pilot::schedule(&ctx);
            dust(&format!("#routine-{id}"), move || changed += 1);
        })
    };
    rsx! {
        main { class: "main pilot",
            PageHeader { title: text::ROUTINES.to_string(), on_back: move |()| nav.back(),
                button { class: if lesson() { "icon on" } else { "icon" }, "aria-label": care::SHOW_ME, title: care::SHOW_ME, onclick: move |_| teach(lesson, draft), Icon { glyph: if lesson() { Glyph::Check } else { Glyph::Eye } } }
                button { class: "icon", "aria-label": text::NEW_ROUTINE, onclick: move |_| draft.set(Some(Draft::default())), Icon { glyph: Glyph::Plus } }
            }
            div { class: "page", div { class: "column",
                if lesson() {
                    div { class: "lesson", role: "status",
                        strong { "{care::LESSON}" } p { class: "muted", "{care::LESSON_HINT}" }
                        button { class: "primary", onclick: move |_| teach(lesson, draft), "{care::LESSON_DONE}" }
                    }
                }
                if list.is_empty() {
                    div { class: "code-hello",
                        span { class: "mark-tile", Icon { glyph: Glyph::Clock } }
                        h2 { "{text::ROUTINES}" }
                        p { class: "muted", "{text::ROUTINES_HINT}" }
                    }
                    div { class: "section-title", "{text::ROUTINE_TRY}" }
                    div { class: "card-list",
                        for idea in text::ROUTINE_IDEAS {
                            button { key: "{idea.0}", class: "item stack", onclick: move |_| draft.set(Some(Draft::idea(idea))),
                                span { "{idea.0}" } small { class: "muted", "{idea.1} · {idea.2}" } }
                        }
                    }
                } else {
                    for r in list {
                        {
                            let (words, form, gone) = (r.request.clone(), Draft::from(&r), r.id.clone());
                            let (flip_ctx, flip) = (ctx.clone(), Routine { on: !r.on, ..r.clone() });
                            let active = r.on && r.alone();
                            rsx! {
                                div { key: "{r.id}", id: "routine-{r.id}", class: if active || !r.alone() { "routine swipe" } else { "routine swipe off" },
                                    div { class: "routine-face",
                                        button { class: "routine-open", "aria-label": "{text::EDIT_ROUTINE} {r.name}", onclick: move |_| draft.set(Some(form.clone())),
                                            strong { "{r.name}" }
                                            if !r.cue.is_empty() {
                                                span { class: "routine-time cue", "{cue_name(&r.cue)}" }
                                            } else if let Some(at) = r.at {
                                                span { class: "routine-time", "{store::clock(at)}" small { "{days(r.days)}" } }
                                            } else {
                                                small { class: "muted", "{text::BY_TAP}" }
                                            }
                                            span { class: "pilot-words muted", "{r.request}" }
                                        }
                                        div { class: "routine-side",
                                            if r.alone() {
                                                button { class: "bare", role: "switch", "aria-checked": "{r.on}", "aria-label": "{text::SWITCH_ON}: {r.name}", onclick: move |_| {
                                                    if store::save(&flip_ctx.db, &flip_ctx.owner_id, &flip).is_ok() { pilot::schedule(&flip_ctx); changed += 1; }
                                                }, span { class: if r.on { "switch on" } else { "switch" }, i {} } }
                                            }
                                            button { class: "round-btn run", "aria-label": "{text::RUN} {r.name}", onclick: move |_| run.call(words.clone()), Icon { glyph: Glyph::Play } }
                                        }
                                    }
                                    div { class: "swipe-actions", button { class: "act danger", "aria-label": "{text::DELETE} {r.name}", onclick: move |_| remove.call(gone.clone()), Icon { glyph: Glyph::Trash } "{text::DELETE}" } }
                                }
                            }
                        }
                    }
                    button { class: "outline routine-new", onclick: move |_| draft.set(Some(Draft::default())), Icon { glyph: Glyph::Plus } "{text::NEW_ROUTINE}" }
                    p { class: "muted pilot-hint", "{text::ROUTINES_NOTE}" }
                }
            } }
            RoutineForm { ctx: ctx.clone(), draft, on_saved: move |()| changed += 1, on_delete: move |id: String| remove.call(id) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_read_like_people_say_them() {
        assert_eq!(days(store::EVERY_DAY), "Every day");
        assert_eq!(days(store::WORKDAYS), "Monday to Friday");
        assert_eq!(days(0b000_0101), "Mon, Wed");
    }
}
