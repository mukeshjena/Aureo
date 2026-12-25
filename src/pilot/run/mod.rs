//! One Pilot: its state, and what the person can do to it from anywhere. A request is worked
//! on in its own thread; the screen only reads a snapshot.

mod act;
mod close;
mod side;
mod talk;
mod task;
#[cfg(test)]
mod tests;
mod turn;
mod voice;

use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::json;

use super::brain::{Model, Stop};
use super::command::Command;
use super::desk::Desk;
use super::hands::Hands;
use super::live::{Live, State, Wish};
use crate::agent::run::stamp;
use crate::config::pilot_strings as text;
use crate::state::Ctx;
use side::mind::{Job, Open};
use talk::ears::Mic;
use talk::wishes::Parked;

/// How long an earlier request is known to a follow-up.
const PAST_AGE: Duration = Duration::from_secs(600);

/// What came back to a question.
#[derive(Debug, PartialEq)]
enum Answer {
    Yes,
    No,
    Words(String),
    Stopped,
}

/// A question that is open.
struct Pending {
    answer: Sender<Answer>,
    confirm: bool,
    /// Spoken answers that were neither yes nor no.
    misses: u8,
    /// Without an answer until then it is a no.
    until: Instant,
}

/// An earlier request and how it ended, for follow-ups.
struct Past {
    request: String,
    result: String,
    at: Instant,
    /// The pages the answer came from.
    sources: Vec<(String, String)>,
    /// The answer rests on text of strangers.
    strange: bool,
    /// The steps that were done, for "undo that" and "the same for him".
    did: Vec<String>,
    /// Something was done on the phone, so the screen may be meant next.
    touched: bool,
}

impl Past {
    fn is_fresh(&self) -> bool {
        self.at.elapsed() < PAST_AGE
    }
}

#[derive(Default)]
struct Shared {
    live: Live,
    /// The run being worked on; a stopped one is taken out at once.
    run: Option<Arc<Stop>>,
    /// The reply of the model that is being written for it.
    turn: Option<Arc<Stop>>,
    /// Instructions added while it works.
    inbox: Vec<String>,
    /// What is wanted before it goes on.
    first: VecDeque<String>,
    /// Questions seen to beside it.
    sides: Vec<Arc<Stop>>,
    /// The task that was stopped last, and the wishes that waited when it was.
    parked: Option<Parked>,
    dropped: Vec<Wish>,
    /// What takes back the last thing done.
    undo: Option<(Command, Instant)>,
    /// Routines whose time came while something else was going on.
    waiting: VecDeque<String>,
    pending: Option<Pending>,
    /// Listen once speech ends, or at this moment at the latest.
    listen_by: Option<Instant>,
    /// Speeches not yet reported finished.
    speaking: u32,
    /// When all speech is surely over, should its end never be reported.
    quiet_at: Option<Instant>,
    /// About when the words given to the voice so far are over.
    said_by: Option<Instant>,
    /// The newest words given to the voice and when it begins with them.
    saying: Option<(String, Instant)>,
    /// The rest of what was cut off, and when.
    unsaid: Option<(String, Instant)>,
    mic: Mic,
    past: VecDeque<Past>,
    /// Models that refused a picture.
    blind: HashSet<String>,
    /// Work in the background, oldest first.
    jobs: Vec<Job>,
    /// A question about that work which the person has not answered yet.
    open: Option<Open>,
    /// The person said "wait": the task stands still.
    held: bool,
    /// The conversation goes on: rounds of silence that are still put up with.
    patience: Option<u8>,
    /// Something secret was met, so the words of this task are not shown for long.
    veiled: bool,
}

impl Shared {
    /// Something is going on between the person and Pilot, so nothing new is brought up.
    fn is_busy(&self) -> bool {
        self.run.is_some()
            || !self.sides.is_empty()
            || self.pending.is_some()
            || self.listen_by.is_some()
            || self.speaking > 0
            || self.live.state == State::Listening
    }
}

pub struct Pilot {
    ctx: Ctx,
    hands: Arc<dyn Hands>,
    model: Arc<dyn Model>,
    desk: Arc<dyn Desk>,
    shared: Mutex<Shared>,
    /// Held while the pill or the voice is used, so nothing shows after Stop. Always taken
    /// before `shared`, never after.
    voice: Mutex<()>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Pilot {
    pub fn new(
        ctx: Ctx,
        hands: Arc<dyn Hands>,
        model: Arc<dyn Model>,
        desk: Arc<dyn Desk>,
    ) -> Arc<Self> {
        Arc::new(Self {
            ctx,
            hands,
            model,
            desk,
            shared: Mutex::default(),
            voice: Mutex::default(),
        })
    }

    pub fn snapshot(&self) -> Live {
        lock(&self.shared).live.clone()
    }

    fn change(&self, f: impl FnOnce(&mut Shared)) {
        let mut s = lock(&self.shared);
        f(&mut s);
        s.live.stamp = stamp();
    }

    /// Changes what is shown, unless `run` was stopped or replaced.
    fn update(&self, run: &Arc<Stop>, f: impl FnOnce(&mut Live)) {
        let mut s = lock(&self.shared);
        if s.run.as_ref().is_some_and(|r| Arc::ptr_eq(r, run)) {
            f(&mut s.live);
            s.live.stamp = stamp();
        }
    }

    /// The task at hand, as opposed to one beside it or one that was stopped.
    fn is_main(&self, run: &Arc<Stop>) -> bool {
        let s = lock(&self.shared);
        s.run.as_ref().is_some_and(|r| Arc::ptr_eq(r, run))
    }

    pub fn stop(&self) {
        {
            let mut s = lock(&self.shared);
            s.dropped = std::mem::take(&mut s.live.queue);
            if let Some(run) = s.run.take() {
                run.stop();
                s.live.reply = text::STOPPED.to_string();
                s.live.add(false, text::STOPPED);
            }
            s.renew();
            s.turn = None;
            for side in s.sides.drain(..) {
                side.stop();
            }
            if let Some(p) = s.pending.take() {
                let _ = p.answer.send(Answer::Stopped);
            }
            s.inbox.clear();
            s.first.clear();
            s.listen_by = None;
            s.speaking = 0;
            s.saying = None;
            s.unsaid = None;
            s.held = false;
            s.patience = None;
            s.open = None;
            s.mic.closed();
            s.live.ears = false;
            s.live.heard.clear();
            s.live.running = false;
            s.live.state = State::Idle;
            s.live.question = None;
            s.live.stamp = stamp();
        }
        let _voice = lock(&self.voice);
        let _ = self.hands.call("hush", json!({}));
        let _ = self
            .hands
            .call("show", json!({"state": State::Idle.word(), "text": ""}));
    }

    /// A button of the open question was pressed.
    pub fn answer(self: &Arc<Self>, yes: bool) {
        let mut s = lock(&self.shared);
        if s.pending.is_none() {
            drop(s);
            return self.press_open(yes);
        }
        if s.pending.as_ref().is_some_and(|p| p.confirm) {
            if let Some(p) = s.pending.take() {
                s.live
                    .add(true, if yes { text::ALLOW } else { text::CANCEL });
                let _ = p.answer.send(if yes { Answer::Yes } else { Answer::No });
            }
        }
    }

    /// An answer in words, for a question that is still open.
    pub fn reply(self: &Arc<Self>, words: &str) {
        let open = {
            let s = lock(&self.shared);
            s.pending.is_some() || s.open.is_some()
        };
        if open {
            self.request(words);
        }
    }
}
