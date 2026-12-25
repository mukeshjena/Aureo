//! The end of a request: what is said, shown and kept, and whether it listens again.

use std::sync::Arc;
use std::time::Instant;

use serde_json::{json, Value};

use super::side::look::best;
use super::task::{End, Task};
use super::{lock, Past, Pilot};
use crate::config::pilot_strings as text;
use crate::memory::{self, Heard};
use crate::pilot::gate::{has, tells_a_secret, words};
use crate::pilot::live::{picked, State};
use crate::state::now_secs;
use crate::storage::repos::pilot as history;

/// Earlier requests a follow-up knows about.
const PAST_KEPT: usize = 6;
/// Steps of an earlier request that a follow-up knows about.
const DID_KEPT: usize = 8;
/// A written answer up to this long is sent along with follow-ups.
const PAST_LONG: usize = 1_500;
/// Requests the memory looks at.
const LEARNED_FROM: usize = 12;
/// Requests with these words end in something to listen to.
const SOUNDS: &str = "play|music|song|songs|video|radio|podcast|gaana|gana|gaane|sunao|bajao|\
गाना|गाने|संगीत|सुनाओ|बजाओ";

impl Pilot {
    /// Something is there to listen to. The microphone would silence it, so the person is
    /// left to enjoy it and taps when they want something else.
    fn has_sound(&self, task: &Task) -> bool {
        task.said.iter().any(|s| has(&words(s), SOUNDS))
            // While it speaks itself, the sound may be its own.
            || lock(&self.shared).speaking == 0
                && self
                .hands
                .call("state", json!({}))
                .is_ok_and(|s| s["sound"].as_bool() == Some(true))
    }

    pub(super) fn finish(self: &Arc<Self>, task: Task, end: End, plain: bool) {
        let run = task.run.clone();
        let cancelled = end == End::Declined;
        let bare = end == End::Done(String::new());
        // Everything was said on the way already.
        let told = bare && !task.told.is_empty();
        let quiet = bare && plain || told;
        let (ok, words) = match end {
            End::Done(_) if told => (true, String::new()),
            End::Done(w) if w.is_empty() => (true, task.answer.clone().unwrap_or_default()),
            End::Done(w) => (true, w),
            End::Failed(w) => (false, w),
            End::Stopped => (false, text::STOPPED.to_string()),
            End::Declined | End::After | End::Same => (false, text::DECLINED.to_string()),
        };
        let words = if words.is_empty() && !told {
            text::DONE.to_string()
        } else {
            words
        };
        // Stop may come while the last step was still being done.
        let stopped = run.is_stopped();
        let words = if stopped { text::STOPPED.into() } else { words };
        let ok = ok && !stopped;
        // An answer given on the way must not vanish behind the closing words.
        let mut whole = words.clone();
        let answered = !task.touched || !task.sources.is_empty() || told;
        if answered && !task.told.is_empty() && !stopped {
            let before = task.told.join("\n");
            whole = format!("{before}\n{words}").trim_end().to_string();
        }
        self.keep(&task, &whole, ok);
        if !stopped {
            let state = match (cancelled, ok) {
                (true, _) => State::Cancelled,
                (_, true) => State::Done,
                _ => State::Failed,
            };
            // Asked before the answer is spoken, which is a sound too.
            let shut = lock(&self.shared).mic.shut;
            let listen = task.choices.follow_up && !shut && !self.has_sound(&task);
            self.update(&run, |l| {
                l.reply.clone_from(&words);
                l.sources = best(&task.sources);
            });
            self.show(&run, state, &whole);
            // Saying "done" after every small thing gets tiresome.
            let aloud = task.choices.speak && !quiet;
            // A step that shows what was done needs no word beside it either.
            if !(bare && plain) || ok && task.steps.is_empty() {
                self.say(&run, &words, aloud);
            }
            self.show_answer(&task);
            self.update(&run, |l| l.reply = whole);
            if listen {
                self.keep_listening();
            }
        }
        let late = {
            let mut s = lock(&self.shared);
            s.veiled = task.private;
            if s.run.as_ref().is_some_and(|r| Arc::ptr_eq(r, &run)) {
                s.run = None;
                s.turn = None;
                s.held = false;
                s.live.running = false;
                s.live.question = None;
                s.live.stamp = crate::agent::run::stamp();
                let mut late = std::mem::take(&mut s.inbox);
                late.extend(std::mem::take(&mut s.first));
                Some(late)
            } else {
                None
            }
        };
        crate::platform::reply_stopped();
        match late {
            Some(late) => self.go_to_next(&late),
            None if !plain => self.park(task),
            None => {}
        }
    }

    /// Lets the memory look at the last requests. The history has none that hold a secret.
    fn learn(&self) {
        let c = &self.ctx;
        let mut past = history::list(&c.db, &c.owner_id, LEARNED_FROM).unwrap_or_default();
        past.retain(|t| t.request != text::PRIVATE);
        past.reverse();
        let requests = past.into_iter().map(|t| (t.created_at, t.request));
        let model = picked(c);
        memory::look(c, Heard::pilot(requests.collect(), model));
    }

    /// Stores the task in the history and for follow-ups, without codes or passwords.
    pub(super) fn keep(&self, task: &Task, outcome: &str, ok: bool) {
        let clean = |s: &str| {
            if tells_a_secret(s) || task.codes.iter().any(|c| s.contains(c.as_str())) {
                text::PRIVATE.to_string()
            } else {
                s.to_string()
            }
        };
        let request = if task.private {
            text::PRIVATE.to_string()
        } else {
            clean(&task.request)
        };
        let mut result = clean(outcome);
        let steps: Vec<Value> = task
            .steps
            .iter()
            .map(|(words, ok)| json!({"text": clean(words), "ok": ok}))
            .collect();
        let done = task.steps.iter().filter(|(_, ok)| *ok);
        let did: Vec<String> = done.map(|(words, _)| clean(words)).collect();
        let did = did[did.len().saturating_sub(DID_KEPT)..].to_vec();
        // The longer answer belongs into the history, but not into every later question.
        let whole = match task.written.trim() {
            "" => result.clone(),
            written => format!("{result}\n\n{}", clean(written)),
        };
        let entry = history::New {
            request: &request,
            outcome: &whole,
            ok,
            steps: &Value::Array(steps).to_string(),
        };
        let _ = history::add(&self.ctx.db, &self.ctx.owner_id, &entry, now_secs());
        if ok {
            self.learn();
        }
        let mut s = lock(&self.shared);
        if !task.written.is_empty() && whole.len() < PAST_LONG {
            result = whole;
        }
        s.past.push_back(Past {
            request,
            result,
            at: Instant::now(),
            sources: best(&task.sources),
            strange: task.strange,
            did,
            touched: task.touched,
        });
        while s.past.len() > PAST_KEPT {
            s.past.pop_front();
        }
    }
}
