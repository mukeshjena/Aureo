//! Pilot: does what the person asks on their phone. The phone's side is `hands`; here a model
//! (or a plain phrase) decides what to do, the gate judges it, and the person is told.

pub mod brain;
mod command;
mod desk;
mod gate;
pub mod hands;
pub mod ideas;
mod live;
mod run;
mod tongue;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use serde_json::json;

use crate::state::session::taps;
use crate::state::Ctx;
use crate::storage::repos::code::Place;
use crate::storage::repos::routines;
pub use gate::{has, names_a_secret, words};
use hands::{Event, Hands, Phone};
use run::Pilot;

// The Pilot page reads these; until it does, only tests use some of them.
#[allow(unused_imports)]
pub use command::{civil_from_days, days_from_civil};
#[allow(unused_imports)]
pub use desk::How;
#[allow(unused_imports)]
pub use hands::Access;
#[allow(unused_imports)]
pub use live::{
    in_use, picked, Line, Live, Phase, Question, Round, State, Step, Wish, Work, KEY_CONFIRM_SEND,
    KEY_FOLLOW_UP, KEY_MODEL, KEY_SPEAK,
};

/// How long one wait for something to happen on the phone lasts.
const WAIT_MS: u64 = 500;

static PILOT: OnceLock<Arc<Pilot>> = OnceLock::new();

fn of(ctx: &Ctx) -> Arc<Pilot> {
    PILOT
        .get_or_init(|| {
            let model = Arc::new(brain::Real::new(ctx.clone()));
            let desk = Arc::new(desk::Office::new(ctx.clone()));
            Pilot::new(ctx.clone(), Arc::new(Phone), model, desk)
        })
        .clone()
}

/// Begins to listen to the phone: the bubble, the mic and the buttons of the pill. Does
/// nothing where there is no phone, and runs once per process.
pub fn start(ctx: &Ctx) {
    static PUMPING: AtomicBool = AtomicBool::new(false);
    if PUMPING.load(Ordering::SeqCst) || Phone.call("state", json!({})).is_err() {
        return;
    }
    if PUMPING.swap(true, Ordering::SeqCst) {
        return;
    }
    // Again at each start, so a restored backup gets its reminders.
    schedule(ctx);
    fetch_replies(ctx);
    let (pilot, own) = (of(ctx), ctx.clone());
    let spawned = std::thread::Builder::new()
        .name("pilot-voice".into())
        .spawn(move || loop {
            match Phone.call("next", json!({ "ms": WAIT_MS })) {
                Ok(event) => match Event::read(&event) {
                    Event::Halt(go) => taps::halt(&own, &go),
                    Event::Reply => fetch_replies(&own),
                    event => pilot.on_event(event),
                },
                Err(_) => std::thread::sleep(Duration::from_secs(1)),
            }
            pilot.tick();
        });
    if spawned.is_err() {
        PUMPING.store(false, Ordering::SeqCst);
    }
}

/// What was answered on notifications, also while the app was not there.
fn fetch_replies(ctx: &Ctx) {
    if let Ok(kept) = Phone.call("replies", json!({})) {
        taps::replies(ctx, &kept);
    }
}

/// Tells the phone which saved requests run by themselves, and when.
pub fn schedule(ctx: &Ctx) {
    let timed: Vec<_> = routines::list(&ctx.db, &ctx.owner_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.on && r.days != 0)
        .filter_map(|r| {
            r.at.map(|at| json!({ "id": r.id, "name": r.name, "at": at, "days": r.days }))
        })
        .collect();
    let _ = Phone.call("routines", json!({ "list": timed }));
}

/// Asks Android to put the Pilot tile into Quick Settings.
pub fn add_tile() {
    let _ = Phone.call("add_tile", json!({}));
}

/// Something typed, at any time: a request, an answer to the open question, or words about the
/// task that runs.
#[allow(dead_code)] // For the Pilot page.
pub fn ask(ctx: &Ctx, request: &str) {
    of(ctx).request(request);
}

/// Allow or Cancel for the open question.
#[allow(dead_code)] // For the Pilot page.
pub fn answer(yes: bool) {
    if let Some(p) = PILOT.get() {
        p.answer(yes);
    }
}

/// An answer in words to the open question, such as one of its options.
#[allow(dead_code)] // For the Pilot page.
pub fn reply(words: &str) {
    if let Some(p) = PILOT.get() {
        p.reply(words);
    }
}

/// Takes back a wish that waits for the end of the task.
pub fn drop_wish(id: u64) {
    if let Some(p) = PILOT.get() {
        p.drop_wish(id);
    }
}

/// Begins a new conversation on the page.
pub fn forget_talk() {
    if let Some(p) = PILOT.get() {
        p.forget_talk();
    }
}

/// Stops the task, the listening and the speaking at once.
#[allow(dead_code)] // For the Pilot page.
pub fn stop() {
    if let Some(p) = PILOT.get() {
        p.stop();
    }
}

/// Opens work in the background: what it made, or its conversation.
pub fn open_work(at: &Place) {
    if let Some(p) = PILOT.get() {
        p.open_work(at);
    }
}

/// Stops a piece of work in the background.
pub fn stop_work(at: &Place) {
    if let Some(p) = PILOT.get() {
        p.halt_job(at);
    }
}

#[allow(dead_code)] // For the Pilot page.
pub fn snapshot() -> Live {
    PILOT.get().map(|p| p.snapshot()).unwrap_or_default()
}

/// What the phone allows; `None` where there is no phone.
#[allow(dead_code)] // For the Pilot page.
pub fn access() -> Option<Access> {
    let state = Phone.call("state", json!({})).ok()?;
    serde_json::from_value(state).ok()
}

/// Opens the dialog or settings page for `service`, `mic`, `contacts`, `phone`, `notify` or
/// `restricted`.
#[allow(dead_code)] // For the Pilot page.
pub fn grant(what: &str) {
    let _ = Phone.call("grant", json!({ "what": what }));
}

/// Opens the settings page where `what` can be taken back.
pub fn revoke(what: &str) {
    let _ = Phone.call("revoke", json!({ "what": what }));
}

/// Shows or hides the floating bubble.
#[allow(dead_code)] // For the Pilot page.
pub fn bubble(on: bool) {
    let _ = Phone.call("bubble", json!({ "on": on }));
}

/// The page that shows all this is open, so the pill is not needed above it.
pub fn page(open: bool) {
    let _ = Phone.call("page", json!({ "open": open }));
}

/// The coding session that is on the screen; its questions need no second card there.
static WATCHED: Mutex<Option<Place>> = Mutex::new(None);

/// A coding session came on the screen, or left it.
pub fn watching(at: &Place, on: bool) {
    let mut now = WATCHED.lock().unwrap_or_else(|e| e.into_inner());
    if on {
        *now = Some(at.clone());
    } else if now.as_ref() == Some(at) {
        *now = None;
    }
}

fn watched() -> Option<Place> {
    WATCHED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Starts listening, as the mic button does.
#[allow(dead_code)] // For the Pilot page.
pub fn listen() {
    if let Some(p) = PILOT.get() {
        p.cut_in();
    }
    let _ = Phone.call("listen", json!({}));
}
