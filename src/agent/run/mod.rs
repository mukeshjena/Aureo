//! Running agents. Each runs on its own thread, so it keeps going while the app is in the
//! background or another screen is open; the UI only reads its state. Every conversation of a
//! project has a run of its own.

mod registry;
mod waits;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use tokio::sync::{oneshot, Notify};

use crate::agent::protocol::ask::Question;

pub use registry::*;
pub use waits::Answer;

/// What a run is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// Answer the newest request, using tools until done.
    Work,
    /// Only condense the history.
    Compact,
}

/// The answer to an approval request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    AllowAll,
    Reject,
}

/// A change waiting for the person.
#[derive(Debug, Clone, PartialEq)]
pub struct Approval {
    pub op: &'static str,
    pub path: String,
    pub added: usize,
    pub removed: usize,
    /// The change as diff lines.
    pub preview: String,
}

/// A question waiting for the person.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    /// Never the same twice, so a late tap cannot answer the next question.
    pub number: u64,
    pub question: Question,
}

/// A page the screen is asked to open unseen and try.
#[derive(Debug, Clone, PartialEq)]
pub struct Trial {
    pub page: String,
    /// Never the same twice, so the same page can be tried again.
    pub number: u64,
}

/// What trying a page showed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Verdict {
    pub faults: Vec<String>,
    /// Buttons that were pressed.
    pub pressed: u32,
}

/// What the screen shows about a run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Live {
    pub running: bool,
    pub status: String,
    /// The reply as it streams.
    pub text: String,
    /// The model's thoughts as they stream.
    pub thought: String,
    /// Model turns so far in this request.
    pub step: usize,
    /// Changes made to the folder in this run.
    pub changed: usize,
    /// The history is being condensed, so the text on its way is not an answer.
    pub condensing: bool,
    /// Messages sent while the agent works, read at its next step.
    pub queued: Vec<String>,
    pub pending: Option<Approval>,
    pub question: Option<Asked>,
    pub trial: Option<Trial>,
    /// The command that is running, and the newest of what it printed.
    pub command: Option<String>,
    /// The name of its job.
    pub job: String,
    /// What that command is for.
    pub about: String,
    pub output: String,
    /// Unix time the run began.
    pub since: i64,
    /// Bumped on every change to the stored history.
    pub history: u64,
}

impl Live {
    /// Nothing goes on until the person says something.
    pub fn waits(&self) -> bool {
        self.pending.is_some() || self.question.is_some()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A path as the folder lists it, so two ways of writing it count as one.
fn plain_path(path: &str) -> String {
    let path = path.trim().replace('\\', "/");
    path.trim_start_matches("./").trim_matches('/').to_string()
}

#[derive(Default)]
pub struct Run {
    /// Where a notification about this work leads.
    go: String,
    live: Mutex<Live>,
    stop: Notify,
    stopped: AtomicBool,
    answer: Mutex<Option<oneshot::Sender<Decision>>>,
    /// Set while a question is open; `None` in it means the person skipped it.
    reply: Mutex<Option<oneshot::Sender<Option<String>>>>,
    verdict: Mutex<Option<oneshot::Sender<Verdict>>>,
    /// When a screen last looked at this run.
    seen: Mutex<Option<Instant>>,
    /// It came to a good end, so it goes on by itself when a command in the background ends.
    rested: AtomicBool,
    /// Files this run changed, each with the number of its latest change.
    wrote: Mutex<HashMap<String, u64>>,
}

impl Run {
    pub fn update(&self, f: impl FnOnce(&mut Live)) {
        f(&mut lock(&self.live));
    }

    pub fn snapshot(&self) -> Live {
        lock(&self.live).clone()
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// Resolves once the person presses Stop.
    pub async fn stop_requested(&self) {
        // Listening begins before the look, so a stop in between is not missed.
        let heard = self.stop.notified();
        if !self.is_stopped() {
            heard.await;
        }
    }

    /// Notes how the last request ended: only after a finished one the work goes on by itself.
    pub fn rest(&self, done: bool) {
        self.rested.store(done, Ordering::SeqCst);
    }

    pub fn has_queue(&self) -> bool {
        !lock(&self.live).queued.is_empty()
    }

    pub fn take_queue(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.live).queued)
    }

    /// Remembers that this run changes `path`.
    pub fn wrote(&self, path: &str) {
        lock(&self.wrote).insert(plain_path(path), stamp());
    }

    /// Whether it changed `path` after the number `since`.
    fn wrote_since(&self, path: &str, since: u64) -> bool {
        let found = lock(&self.wrote).get(&plain_path(path)).copied();
        found.is_some_and(|n| n > since)
    }
}

/// A number never used before, so a screen notices changes across successive runs.
pub fn stamp() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::SeqCst)
}
