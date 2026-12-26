//! Backups the app makes by itself, and the password on all of them.

use dioxus::prelude::*;

use crate::config::{care_strings as text, strings};
use crate::services::backup::auto;
use crate::state::{now_secs, Ctx};
use crate::ui::components::forms::dropdown::Dropdown;

/// Shortest password that is taken.
const SHORT: usize = 8;

fn ago(at: Option<i64>) -> String {
    let Some(at) = at else {
        return text::NEVER.to_string();
    };
    match (now_secs() - at).max(0) / 3600 {
        0 => "less than an hour ago".into(),
        1 => "1 hour ago".into(),
        h @ 2..48 => format!("{h} hours ago"),
        h => format!("{} days ago", h / 24),
    }
}

#[component]
pub fn BackupCare(ctx: Ctx) -> Element {
    let mut every = use_signal(|| auto::every(&ctx));
    let mut last = use_signal(|| auto::last(&ctx));
    let mut locked = use_signal(|| auto::password(&ctx).is_some());
    let mut typing = use_signal(|| None::<String>);
    let mut said = use_signal(|| None::<String>);
    let names = [text::AUTO_OFF, text::AUTO_DAILY, text::AUTO_WEEKLY];
    let choices: Vec<_> = auto::CHOICES
        .iter()
        .zip(names)
        .map(|(d, n)| (d.to_string(), n.to_string(), String::new()))
        .collect();
    let run = {
        let ctx = ctx.clone();
        move || {
            let ctx = ctx.clone();
            spawn(async move {
                let c = ctx.clone();
                let made = tokio::task::spawn_blocking(move || auto::make(&c)).await;
                said.set(Some(match made.ok().flatten() {
                    Some(file) => format!("{} {}", text::MADE, file.display()),
                    None => text::NOT_MADE.to_string(),
                }));
                last.set(auto::last(&ctx));
            });
        }
    };
    let keep = {
        let ctx = ctx.clone();
        move |words: String| {
            if !words.is_empty() && words.chars().count() < SHORT {
                said.set(Some(text::LOCK_SHORT.into()));
                return;
            }
            let on = !words.is_empty();
            if auto::set_password(&ctx, &words) {
                locked.set(on);
                typing.set(None);
                said.set(Some(
                    if on { text::LOCK_KEPT } else { text::LOCK_GONE }.into(),
                ));
            }
        }
    };
    let now = run.clone();
    let (mut save, mut drop) = (keep.clone(), keep);
    rsx! {
        div { class: "item data-row",
            span { class: "grow", span { "{text::AUTO}" } span { class: "muted", "{text::AUTO_HINT}" } }
            Dropdown { label: text::AUTO, value: every().to_string(), choices, on_pick: {
                let ctx = ctx.clone();
                let run = run.clone();
                move |v: String| {
                    let days = v.parse().unwrap_or(0);
                    auto::set_every(&ctx, days);
                    every.set(days);
                    if days > 0 { run(); }
                }
            } }
        }
        button { class: "item data-row link", onclick: move |_| now(),
            span { class: "grow", span { class: "action-text", "{text::NOW}" } span { class: "muted", "{text::LAST}: {ago(last())}" } }
        }
        div { class: "item data-row",
            span { class: "grow", span { "{text::LOCK}" } span { class: "muted", if locked() { "{text::LOCK_ON}" } else { "{text::LOCK_OFF}" } } }
            span { class: "confirm",
                button { onclick: move |_| typing.set(Some(String::new())), if locked() { "{text::LOCK_CHANGE}" } else { "{text::LOCK_SET}" } }
                if locked() { button { onclick: move |_| drop(String::new()), "{text::LOCK_REMOVE}" } }
            }
        }
        if let Some(words) = typing() {
            div { class: "item stack",
                p { class: "muted small", "{text::LOCK_WARN}" }
                input { class: "field", r#type: "password", autocomplete: "new-password", "aria-label": text::LOCK, value: "{words}", oninput: move |e| typing.set(Some(e.value())) }
                span { class: "confirm",
                    button { onclick: move |_| typing.set(None), "{strings::CANCEL}" }
                    button { onclick: move |_| { let words = typing.peek().clone().unwrap_or_default(); if words.is_empty() { said.set(Some(text::LOCK_SHORT.into())); } else { save(words); } }, "{text::LOCK_SET}" }
                }
            }
        }
        if let Some(msg) = said() { p { class: "muted small pad", role: "status", "{msg}" } }
    }
}

/// Asks for the password of a file that was chosen.
#[component]
pub fn Unlock(
    sealed: String,
    on_open: EventHandler<String>,
    on_close: EventHandler<()>,
) -> Element {
    let mut words = use_signal(String::new);
    let mut wrong = use_signal(|| false);
    let mut busy = use_signal(|| false);
    rsx! {
        div { class: "item stack",
            p { "{text::UNLOCK}" }
            input { class: "field", r#type: "password", "aria-label": text::LOCK, value: "{words}", oninput: move |e| words.set(e.value()) }
            if wrong() { p { class: "danger-text small", role: "alert", "{text::UNLOCK_BAD}" } }
            span { class: "confirm",
                button { onclick: move |_| on_close.call(()), "{strings::CANCEL}" }
                button { disabled: busy() || words.read().is_empty(), onclick: move |_| {
                    let (file, key) = (sealed.clone(), words.peek().clone());
                    busy.set(true);
                    spawn(async move {
                        let open = move || crate::services::backup::sealed::open(&file, &key);
                        let got = tokio::task::spawn_blocking(open).await;
                        busy.set(false);
                        match got { Ok(Ok(text)) => on_open.call(text), _ => wrong.set(true) }
                    });
                }, "{text::UNLOCK_GO}" }
            }
        }
    }
}
