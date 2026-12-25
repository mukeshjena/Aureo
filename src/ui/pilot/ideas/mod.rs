//! Suggestions on Pilot's page. Pulling down brings another board, written and designed by the model.

mod view;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dioxus::prelude::*;

use crate::config::pilot_strings as text;
use crate::domain::{Message, MessageKind};
use crate::failover::chain::Triggers;
use crate::pilot::ideas::{parse, Board, Stock};
use crate::services::suggestions::part_of_day;
use crate::state::stream::run_with_failover;
use crate::state::Ctx;
use crate::storage::repos::{pilot as store, settings};
use crate::ui::pages::chat_support::new_message;
use view::Shown;

const KEY: &str = "pilot.ideas";
/// Earlier requests the model may take up.
const LATELY: usize = 8;
/// How long a pull waits for the model to write the first board, and how often it looks.
const PATIENCE: Duration = Duration::from_secs(12);
const NAP: Duration = Duration::from_millis(120);
/// One request for more at a time.
static WRITING: AtomicBool = AtomicBool::new(false);

fn load(ctx: &Ctx) -> Stock {
    let kept = settings::get(&ctx.db, &ctx.owner_id, KEY).ok().flatten();
    kept.and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(ctx: &Ctx, stock: &Stock) {
    if let Ok(json) = serde_json::to_string(stock) {
        let _ = settings::set(&ctx.db, &ctx.owner_id, KEY, &json);
    }
}

fn dice() -> u64 {
    uuid::Uuid::new_v4().as_u64_pair().0
}

/// Lets the model write the next boards. It goes on when the page is left.
fn write_more(ctx: Ctx, day: String) {
    let stock = load(&ctx);
    if !stock.needs() || WRITING.swap(true, Ordering::SeqCst) {
        return;
    }
    dioxus::core::spawn_forever(async move {
        let mut routes = ctx.routes(crate::pilot::picked(&ctx).as_deref());
        for r in &mut routes {
            ctx.quick(&mut r.profile);
        }
        let lately: Vec<String> = store::list(&ctx.db, &ctx.owner_id, LATELY)
            .unwrap_or_default()
            .into_iter()
            .map(|t| t.request)
            .filter(|r| r != text::PRIVATE)
            .map(|r| r.chars().take(80).collect())
            .collect();
        let ask: Message = new_message(
            "pilot-ideas",
            None,
            MessageKind::User,
            stock.prompt(&day, &lately),
        );
        let mut kept = 0;
        // Each board is kept as soon as it is written; the page may have turned in the meantime.
        let mut keep = |all: Vec<Board>| {
            if all.len() > kept {
                let mut now = load(&ctx);
                now.add(&stock.part, all[kept..].to_vec());
                save(&ctx, &now);
                kept = all.len();
            }
        };
        let asked = [ask];
        let out = run_with_failover(&ctx, routes, &asked, None, Triggers::default(), |p| {
            keep(parse(&p.text, false));
        })
        .await;
        if let Ok(out) = out {
            keep(parse(&out.result.text, true));
        }
        WRITING.store(false, Ordering::SeqCst);
    });
}

/// The day of the week and the hour where the person is.
async fn when() -> (String, u32) {
    let mut ev = document::eval(
        "const d=new Date();dioxus.send([d.toLocaleDateString('en',{weekday:'long'}),d.getHours()])",
    );
    ev.recv().await.unwrap_or_else(|_| (String::new(), 9))
}

#[component]
pub fn Ideas(ctx: Ctx, on_pick: EventHandler<String>) -> Element {
    let mut stock = use_signal({
        let ctx = ctx.clone();
        move || load(&ctx)
    });
    let mut busy = use_signal(|| false);
    let turn = {
        let ctx = ctx.clone();
        // `pulled` turns also when the board still suits the time of day.
        use_callback(move |pulled: bool| {
            if busy() {
                return;
            }
            let ctx = ctx.clone();
            spawn(async move {
                busy.set(true);
                let (day, hour) = when().await;
                let part = part_of_day(hour);
                let mut now = load(&ctx);
                let turns = pulled || now.turn == 0 || now.part != part;
                now.at(part);
                save(&ctx, &now);
                write_more(ctx.clone(), day.clone());
                // What the model writes is worth a moment; without it the built-in ones come.
                let begun = Instant::now();
                while pulled
                    && load(&ctx).needs()
                    && WRITING.load(Ordering::SeqCst)
                    && begun.elapsed() < PATIENCE
                {
                    tokio::time::sleep(NAP).await;
                }
                now = load(&ctx);
                if turns {
                    now.turn(dice());
                    save(&ctx, &now);
                    // The next pull should not have to wait.
                    write_more(ctx, day);
                }
                if *stock.peek() != now {
                    stock.set(now);
                }
                busy.set(false);
            });
        })
    };
    use_hook(move || turn.call(false));
    let now = stock();
    rsx! {
        // Pressed by pulling the page down, see `pull.js`.
        button { hidden: true, "data-refresh": "", "aria-busy": "{busy()}", onclick: move |_| turn.call(true) }
        // A list of one: with its new key the next board comes in as a new one.
        for one in [now].into_iter().filter(|s| s.turn > 0) {
            Shown { key: "{one.turn}", board: one.board, on_pick }
        }
    }
}
