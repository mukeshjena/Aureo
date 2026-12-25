//! How full the model's memory is with this conversation, and its size.

use dioxus::prelude::*;

use super::super::compose::Command;
use crate::agent::context::{self, window_for, window_key, SMALL_WINDOW, WINDOW_CHOICES};
use crate::agent::run;
use crate::config::{code_strings as code_text, work_strings as text};
use crate::state::Ctx;
use crate::storage::repos::code::{self, Entry, Kind};
use crate::storage::repos::settings;
use crate::ui::code::desk::{model_label, models, short, Desk};
use crate::ui::components::feedback::context::ContextGauge;
use crate::ui::components::forms::dropdown::Dropdown;
use crate::ui::sheets::SheetFrame;

/// Which part of the gauge an entry belongs to.
fn part(e: &Entry) -> usize {
    match e.kind {
        Kind::User => 0,
        Kind::Assistant | Kind::Summary => 1,
        _ => 2,
    }
}

#[component]
pub fn ContextSheet(
    ctx: Ctx,
    desk: Desk,
    id: String,
    on_command: EventHandler<Command>,
) -> Element {
    let _ = (desk.version)();
    let mut page = desk.page;
    let Some(project) = code::get(&ctx.db, &ctx.owner_id, &id) else {
        return rsx! {};
    };
    let (_, active) = models(&ctx, &project);
    let window = active.as_ref().map_or(0, |p| window_for(&ctx, p));
    let entries = code::entries(&ctx.db, &ctx.owner_id, &desk.place()).unwrap_or_default();
    let per = ctx.cfg.estimator.chars_per_token;
    let parts: Vec<(String, u64)> = [text::CONTEXT_YOU, text::CONTEXT_MODEL, text::CONTEXT_WORK]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let mine: Vec<Entry> = entries.iter().filter(|e| part(e) == i).cloned().collect();
            ((*name).to_string(), context::tokens(&mine, per))
        })
        .collect();
    let busy = run::is_working(&desk.place());
    rsx! {
        SheetFrame { page, title: text::CONTEXT.to_string(), form: true,
            ContextGauge { parts, window: u64::from(window),
                button { class: "outline wide", disabled: busy || entries.is_empty(), onclick: move |_| { page.sheet.set(None); on_command.call(Command::Compact); }, "{text::CONDENSE_NOW}" }
                if let Some(a) = active {
                    WindowPick { ctx, desk, profile: a.id.clone(), name: model_label(&a), window }
                }
            }
        }
    }
}

/// The size of the model's memory: what is known about it, or what the person says.
#[component]
pub fn WindowPick(ctx: Ctx, desk: Desk, profile: String, name: String, window: u32) -> Element {
    let key = window_key(&profile);
    let own = settings::get(&ctx.db, &ctx.owner_id, &key)
        .ok()
        .flatten()
        .filter(|v| !v.is_empty());
    let auto = match own {
        None => format!("{} ({})", code_text::AUTOMATIC, short(window)),
        Some(_) => code_text::AUTOMATIC.to_string(),
    };
    let mut choices = vec![(String::new(), auto, String::new())];
    choices.extend(WINDOW_CHOICES.map(|c| (c.to_string(), short(c), String::new())));
    rsx! {
        div { class: "pick-line",
            span { strong { "{text::SIZE}" } small { class: "muted", "{name}" } }
            Dropdown { label: text::SIZE, value: own.unwrap_or_default(), choices, on_pick: move |v: String| {
                let _ = settings::set(&ctx.db, &ctx.owner_id, &key, &v);
                desk.changed();
            } }
        }
        p { class: "muted", if window < SMALL_WINDOW { "{code_text::SMALL_WINDOW}" } else { "{code_text::WINDOW_HINT}" } }
    }
}
