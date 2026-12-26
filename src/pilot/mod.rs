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
use crate::storage::repos::{routines, settings};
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
                    Event::Deaf => {
                        let _ = settings::set_bool(&own.db, &own.owner_id, KEY_WAKE, false);
                    }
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
    let all = routines::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    let cues: Vec<_> = all
        .iter()
        .filter(|r| r.on && routines::is_cue(&r.cue))
        .map(|r| json!({ "id": r.id, "name": r.name, "cue": r.cue }))
        .collect();
    let tiles: Vec<_> = all
        .iter()
        .take(4)
        .map(|r| json!({ "id": r.id, "name": r.name }))
        .collect();
    let _ = Phone.call("tiles", json!({ "list": tiles }));
    let wake = settings::get_bool(&ctx.db, &ctx.owner_id, KEY_WAKE, false);
    let _ = Phone.call("watch", json!({ "cues": cues, "wake": wake }));
    let timed: Vec<_> = all
        .into_iter()
        .filter(|r| r.on && r.days != 0)
        .filter_map(|r| {
            r.at.map(|at| json!({ "id": r.id, "name": r.name, "at": at, "days": r.days }))
        })
        .collect();
    let _ = Phone.call("routines", json!({ "list": timed }));
}

/// Setting: the phone listens for "Hey Flora".
pub const KEY_WAKE: &str = "pilot.wake";

/// Where the phone is.
pub struct Here {
    /// The name of its Wi-Fi network.
    pub wifi: Option<String>,
    /// Its place, as latitude and longitude.
    pub at: Option<(f64, f64)>,
}

/// Where the phone is now: the name of its Wi-Fi network, and its place.
pub fn here() -> Result<Here, String> {
    let v = Phone.call("here", json!({}))?;
    let at = v["lat"].as_f64().zip(v["lng"].as_f64());
    let wifi = v["wifi"].as_str().map(str::to_string);
    Ok(Here { wifi, at })
}

/// Has the phone remind of something at this time; nothing takes the reminder back.
pub fn remind(at: Option<i64>, text: &str, go: &str) {
    let ask = json!({ "at": at.unwrap_or(0), "text": text, "go": go });
    let _ = Phone.call("remind", ask);
}

/// Begins to watch how the person does something.
pub fn show_me() -> Result<(), String> {
    Phone.call("lesson", json!({ "on": true })).map(|_| ())
}

/// Ends it, and gives the steps as a request; empty when nothing was seen.
pub fn shown() -> Result<String, String> {
    let v = Phone.call("lesson", json!({ "on": false }))?;
    let all = v["steps"].as_array().cloned().unwrap_or_default();
    let steps: Vec<(String, String)> = all
        .iter()
        .filter_map(|s| Some((s["do"].as_str()?.into(), s["what"].as_str()?.into())))
        .collect();
    Ok(lesson(&steps))
}

/// What was shown, in words that can be read, changed and done again.
fn lesson(steps: &[(String, String)]) -> String {
    let lines: Vec<String> = steps
        .iter()
        // Codes and passwords are never part of what is done again.
        .filter(|(_, w)| !gate::names_a_secret(w) && !gate::tells_a_secret(w))
        .enumerate()
        .map(|(i, (what, words))| {
            let line = match what.as_str() {
                "open" => format!("open {words}"),
                "type" => format!("type \"{words}\""),
                "hold" => format!("press and hold \"{words}\""),
                _ => format!("tap \"{words}\""),
            };
            format!("{}. {line}", i + 1)
        })
        .collect();
    match lines.is_empty() {
        true => String::new(),
        false => format!("Do these steps the way I showed them, and find your way if something looks different:\n{}", lines.join("\n")),
    }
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

#[cfg(test)]
mod tests {
    #[test]
    fn what_was_shown_becomes_a_request() {
        let s = |a: &str, b: &str| (a.to_string(), b.to_string());
        let all = [
            s("open", "Clock"),
            s("tap", "Alarm"),
            s("type", "my password is x1"),
        ];
        let words = super::lesson(&all);
        assert!(
            words.ends_with("1. open Clock\n2. tap \"Alarm\""),
            "{words}"
        );
        assert_eq!(super::lesson(&[]), "");
    }
}
