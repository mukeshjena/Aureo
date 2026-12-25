//! A new chat: a greeting and ideas written by the model, different every time.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use dioxus::prelude::*;

use crate::config::strings;
use crate::domain::{Message, MessageKind};
use crate::failover::chain::Triggers;
use crate::services::suggestions::{self, Batch};
use crate::state::session::{drafts, Nav};
use crate::state::stream::run_with_failover;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::settings;
use crate::ui::chat_head::deck::Deck;
use crate::ui::components::logo::ChatIcon;
use crate::ui::pages::chat_support::new_message;

const KEY_BATCH: &str = "ideas.batch";
/// One batch is written at a time.
static WRITING: AtomicBool = AtomicBool::new(false);
/// New-chat sessions started since the app opened.
static SESSIONS: AtomicUsize = AtomicUsize::new(0);

/// Number of the current new-chat session. It stays the same while the user moves around
/// the app, and changes once a chat has been started from it.
fn session() -> usize {
    static START: OnceLock<usize> = OnceLock::new();
    let start = *START.get_or_init(|| now_secs() as usize);
    start.wrapping_add(SESSIONS.load(Ordering::SeqCst))
}

/// Ends the current new-chat session, so the next one shows something else.
pub fn next_session() {
    SESSIONS.fetch_add(1, Ordering::SeqCst);
}

fn stored(ctx: &Ctx) -> Option<Batch> {
    let json = settings::get(&ctx.db, &ctx.owner_id, KEY_BATCH).ok()??;
    serde_json::from_str(&json).ok()
}

fn keep(ctx: &Ctx, batch: &Batch) {
    if let Ok(json) = serde_json::to_string(batch) {
        let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_BATCH, &json);
    }
}

/// Asks the chosen model for a new batch, keeping each card as soon as it is written.
/// It carries on if the screen is left, so the next new chat has it ready.
fn write_batch(ctx: Ctx, selected: Option<String>, part: &'static str) {
    if WRITING.swap(true, Ordering::SeqCst) {
        return;
    }
    dioxus::core::spawn_forever(async move {
        let mut routes = ctx.routes(selected.as_deref());
        for r in &mut routes {
            ctx.quick(&mut r.profile);
        }
        let now = now_secs();
        let ask: Message = new_message(
            "ideas",
            None,
            MessageKind::User,
            suggestions::prompt(part, now % 100_000),
        );
        let stamp = |mut batch: Batch| {
            batch.made = now;
            batch.part = part.to_string();
            batch
        };
        let mut kept = 0;
        let asked = [ask];
        let out = run_with_failover(&ctx, routes, &asked, None, Triggers::default(), |p| {
            let so_far = suggestions::parse(&p.text, false);
            if so_far.ideas.len() > kept {
                kept = so_far.ideas.len();
                keep(&ctx, &stamp(so_far));
            }
        })
        .await;
        if let Ok(out) = out {
            let batch = suggestions::parse(&out.result.text, true);
            if !batch.ideas.is_empty() {
                keep(&ctx, &stamp(batch));
            }
        }
        WRITING.store(false, Ordering::SeqCst);
    });
}

#[component]
pub fn EmptyChat(
    ctx: Ctx,
    selected: Option<String>,
    page: Nav,
    prefill: Signal<Option<String>>,
) -> Element {
    let temporary = (page.temporary)();
    let number = use_hook(session);
    let mut batch = use_signal({
        let ctx = ctx.clone();
        move || stored(&ctx)
    });
    let mut part = use_signal(|| "morning");
    use_future(move || {
        let (ctx, selected) = (ctx.clone(), selected.clone());
        async move {
            let mut hour = document::eval("dioxus.send(new Date().getHours())");
            let now_part = suggestions::part_of_day(hour.recv::<u32>().await.unwrap_or(9));
            part.set(now_part);
            let old = batch.peek().clone();
            if old.is_none_or(|b| b.stale(now_secs(), now_part)) {
                write_batch(ctx.clone(), selected, now_part);
            }
            // Cards appear as the model writes them.
            loop {
                let now = stored(&ctx);
                if *batch.peek() != now {
                    batch.set(now);
                }
                if !WRITING.load(Ordering::SeqCst) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
        }
    });
    let fallback = suggestions::defaults(part()).pick(number);
    // The model's cards for this time of day, else the built-in ones.
    let current = batch.read().clone().filter(|b| b.part == part());
    let greeting = current
        .as_ref()
        .and_then(|b| b.pick(number).0)
        .or(fallback.0);
    let ideas = current
        .map(|b| b.ideas)
        .filter(|ideas| !ideas.is_empty())
        .unwrap_or_else(|| suggestions::defaults(part()).ideas);
    rsx! {
        div { class: "empty",
            if temporary {
                h1 { "{strings::TEMPORARY_CHAT}" }
                p { class: "muted", "{strings::TEMPORARY_HINT}" }
            } else {
                ChatIcon {}
                div { class: "greeting",
                    if let Some(g) = greeting {
                        h1 { "{g.hello}" }
                        p { "{g.question}" }
                    }
                }
                // With something from another app in the box, the choices over it matter instead.
                if !drafts::is_brought(&page.place.read()) {
                    Deck { ideas, start: number, on_pick: move |prompt| prefill.set(Some(prompt)) }
                }
            }
        }
    }
}
