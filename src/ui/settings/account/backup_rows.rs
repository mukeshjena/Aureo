//! Export a chat, back up everything and restore, in the Data controls list.

use dioxus::prelude::*;

use super::backup_care::Unlock;
use crate::config::strings;
use crate::platform::{self, OpenOutcome, SaveOutcome};
use crate::services::backup::{self, auto, sealed, ChatFormat};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::chats;
use crate::ui::components::icon::{Glyph, Icon};

/// Hands a finished document to the platform and reports the result.
fn save(name: &str, content: &str) -> Option<String> {
    match platform::save_document(name, content) {
        SaveOutcome::Saved(path) => Some(format!("{} {path}", strings::BACKUP_SAVED_TO)),
        SaveOutcome::Started => None,
        SaveOutcome::Failed => Some(strings::BACKUP_SAVE_FAILED.to_string()),
    }
}

/// Imports backup text and describes what was added.
fn restore(ctx: &Ctx, text: &str) -> String {
    match backup::restore(&ctx.db, &ctx.owner_id, text, now_secs()) {
        Ok(n) => {
            let added: Vec<String> = [
                (n.chats, strings::RESTORE_CHATS),
                (n.messages, strings::RESTORE_MESSAGES),
                (n.facts, strings::RESTORE_FACTS),
                (n.projects, strings::RESTORE_PROJECTS),
                (n.routines, strings::RESTORE_ROUTINES),
                (n.tasks, strings::RESTORE_TASKS),
            ]
            .iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, what)| format!("{count} {what}"))
            .collect();
            // Reminders of restored routines are set now, not at the next start.
            crate::pilot::schedule(ctx);
            if added.is_empty() {
                format!("{} {}", strings::RESTORE_NOTHING, strings::RESTORE_RESTART)
            } else {
                format!(
                    "{}: {}. {}",
                    strings::RESTORE_DONE,
                    added.join(", "),
                    strings::RESTORE_RESTART
                )
            }
        }
        Err(_) => strings::RESTORE_FAILED.to_string(),
    }
}

/// The three rows plus the inline chat picker.
#[component]
pub fn BackupRows(ctx: Ctx, mut reload: Signal<u32>) -> Element {
    let mut status = use_signal(|| None::<String>);
    let mut picking = use_signal(|| false);
    // A locked file that waits for its password.
    let mut closed = use_signal(|| None::<String>);
    use_hook({
        let ctx = ctx.clone();
        move || {
            spawn(async move {
                let mut ev = document::eval(
                    "window.aureoSaved = ok => dioxus.send({k: 'saved', v: ok}); \
                     window.aureoRestore = t => dioxus.send({k: 'restore', v: t}); \
                     await new Promise(() => {});",
                );
                while let Ok(msg) = ev.recv::<serde_json::Value>().await {
                    let text = msg["v"].as_str();
                    match (msg["k"].as_str(), text) {
                        (Some("saved"), _) if msg["v"].as_bool() == Some(true) => {
                            status.set(Some(strings::BACKUP_SAVED.to_string()));
                        }
                        (Some("saved"), _) => {
                            status.set(Some(strings::BACKUP_SAVE_FAILED.to_string()))
                        }
                        (Some("restore"), Some(t)) => {
                            if sealed::is_sealed(t) {
                                closed.set(Some(t.to_string()));
                                continue;
                            }
                            status.set(Some(restore(&ctx, t)));
                            reload += 1;
                        }
                        _ => status.set(Some(strings::RESTORE_FAILED.to_string())),
                    }
                }
            });
        }
    });
    let chat_list = if picking() {
        chats::list(&ctx.db, &ctx.owner_id).unwrap_or_default()
    } else {
        Vec::new()
    };
    let export = {
        let ctx = ctx.clone();
        move |id: String, format: ChatFormat| {
            if let Ok(Some((name, body))) = backup::export_chat(&ctx.db, &ctx.owner_id, &id, format)
            {
                status.set(save(&name, &body));
            }
        }
    };
    rsx! {
        button { class: "item data-row link", onclick: move |_| picking.set(!picking()),
            span { class: "grow",
                span { class: "action-text", "{strings::EXPORT_CHAT}" }
                span { class: "muted", "{strings::EXPORT_CHAT_HINT}" }
            }
            Icon { glyph: Glyph::Database }
        }
        if picking() && chat_list.is_empty() { p { class: "muted small pad", "{strings::NO_CHATS_TO_EXPORT}" } }
        for c in chat_list {
            {
                let (id_md, id_json) = (c.id.clone(), c.id.clone());
                let (mut md, mut js) = (export.clone(), export.clone());
                rsx! {
                    div { key: "{c.id}", class: "item data-row",
                        span { class: "grow", span { "{c.title}" } }
                        span { class: "confirm",
                            button { onclick: move |_| md(id_md.clone(), ChatFormat::Markdown), "{strings::EXPORT_MARKDOWN}" }
                            button { onclick: move |_| js(id_json.clone(), ChatFormat::Json), "{strings::EXPORT_JSON}" }
                        }
                    }
                }
            }
        }
        button { class: "item data-row link",
            onclick: { let ctx = ctx.clone(); move |_| {
                status.set(match auto::text(&ctx) {
                    Some(text) => save(backup::BACKUP_FILE_NAME, &text),
                    None => Some(strings::BACKUP_SAVE_FAILED.to_string()),
                });
            } },
            span { class: "grow",
                span { class: "action-text", "{strings::BACKUP_ALL}" }
                span { class: "muted", "{strings::BACKUP_HINT}" }
            }
            Icon { glyph: Glyph::ArrowDown }
        }
        button { class: "item data-row link",
            onclick: { let ctx = ctx.clone(); move |_| {
                match platform::open_document(backup::BACKUP_FILE_NAME) {
                    OpenOutcome::Started => status.set(None),
                    OpenOutcome::Loaded(text) if sealed::is_sealed(&text) => closed.set(Some(text)),
                    OpenOutcome::Loaded(text) => { status.set(Some(restore(&ctx, &text))); reload += 1; }
                    OpenOutcome::Failed => status.set(Some(strings::RESTORE_FAILED.to_string())),
                }
            } },
            span { class: "grow",
                span { class: "action-text", "{strings::RESTORE_BACKUP}" }
                span { class: "muted", "{strings::RESTORE_HINT}" }
            }
            Icon { glyph: Glyph::ArrowUp }
        }
        if let Some(file) = closed() {
            Unlock { sealed: file, on_close: move |()| closed.set(None), on_open: {
                let ctx = ctx.clone();
                move |text: String| { closed.set(None); status.set(Some(restore(&ctx, &text))); reload += 1; }
            } }
        }
        if let Some(msg) = status() { p { class: "muted small pad", "{msg}" } }
    }
}
