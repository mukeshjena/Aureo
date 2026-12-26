//! What the person sees and hears, and what they say back.

use crate::storage::repos::routines;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::talk::ears::PER_LETTER;
use super::{lock, Answer, Pending, Pilot};
use crate::config::pilot_strings as text;
use crate::pilot::brain::Stop;
use crate::pilot::hands::Event;
use crate::pilot::live::{Question, State};

/// An open question is taken as a no after this long.
const ASK_WAIT: Duration = Duration::from_secs(120);
/// How often it is looked whether that time is over.
const ASK_NAP: Duration = Duration::from_millis(250);

/// Speech is surely over after this and `SLOWEST` for each letter. The phone gives up a little
/// earlier by itself, so this only counts when the phone says nothing at all; taken too short,
/// the microphone would open in the middle of a sentence.
const SURELY: Duration = Duration::from_secs(25);
const SLOWEST: Duration = Duration::from_millis(160);

impl Pilot {
    /// Uses the pill or the voice for a run that still goes on.
    fn output(&self, run: &Arc<Stop>, op: &str, data: Value) -> bool {
        let _voice = lock(&self.voice);
        !run.is_stopped() && self.hands.call(op, data).is_ok()
    }

    pub(super) fn show(&self, run: &Arc<Stop>, state: State, words: &str) {
        // What is seen to beside a task leaves the pill to it.
        if !self.is_main(run) {
            return;
        }
        self.update(run, |l| l.state = state);
        self.output(run, "show", json!({"state": state.word(), "text": words}));
    }

    /// Counts words that are about to be spoken, and puts them into what the voice is given.
    pub(super) fn speaks(&self, words: &str) -> Value {
        let mut s = lock(&self.shared);
        let now = Instant::now();
        let going = s.speaking > 0;
        let from = s.said_by.filter(|at| going && *at > now).unwrap_or(now);
        let sure = s.quiet_at.filter(|at| going && *at > now).unwrap_or(now);
        let letters = words.chars().count() as u32;
        s.speaking += 1;
        // The phone never listens to its own voice.
        s.mic.closed();
        s.live.ears = false;
        s.saying = Some((words.to_string(), from));
        s.said_by = Some(from + PER_LETTER * letters);
        s.quiet_at = Some(sure + SURELY + SLOWEST * letters);
        // Its own voice must never answer a question for leave.
        let asks = s.pending.is_some() || s.open.is_some();
        let cut = s.mic.may_cut() && !asks;
        // After what is still being said, not instead of it.
        json!({ "text": words, "after": true, "cut": cut })
    }

    pub(super) fn say(&self, run: &Arc<Stop>, words: &str, aloud: bool) {
        if words.trim().is_empty() {
            return;
        }
        self.update(run, |l| l.reply = words.to_string());
        if !run.is_stopped() {
            self.change(|s| s.live.add(false, words));
        }
        if aloud {
            self.murmur(run, words);
        }
    }

    /// Speaks without writing it into the conversation.
    pub(super) fn murmur(&self, run: &Arc<Stop>, words: &str) {
        let data = self.speaks(words);
        if !self.output(run, "say", data) {
            // Nothing is heard, so no end will be reported.
            let mut s = lock(&self.shared);
            s.speaking = s.speaking.saturating_sub(1);
        }
    }

    /// Listens once everything is said.
    pub(super) fn listen_soon(&self) {
        let mut s = lock(&self.shared);
        let now = Instant::now();
        let over = s.quiet_at.filter(|_| s.speaking > 0);
        s.listen_by = Some(over.unwrap_or(now));
    }

    /// Starts what is due: listening, or a routine that had to wait for the one before.
    pub fn tick(self: &Arc<Self>) {
        let next = {
            let mut s = lock(&self.shared);
            // The end of speech was never reported.
            if s.quiet_at.is_none_or(|at| Instant::now() > at) {
                s.speaking = 0;
            }
            let free = !s.is_busy();
            free.then(|| s.waiting.pop_front()).flatten()
        };
        if let Some(words) = next {
            // Its words are no answer to a question of the work, which comes back later.
            self.put_off_open();
            return self.begin(&words, false);
        }
        self.mind();
        self.keep_ears();
        let _voice = lock(&self.voice);
        let soft;
        let question = {
            let mut s = lock(&self.shared);
            let due = s
                .listen_by
                .is_some_and(|at| s.speaking == 0 || Instant::now() >= at);
            if !due {
                return;
            }
            s.listen_by = None;
            s.speaking = 0;
            s.mic.began();
            soft = s.patience.is_some() || s.run.is_some();
            s.live.question.clone().filter(|q| q.confirm)
        };
        // Within a conversation nobody has to be told that nothing was heard.
        let _ = self.hands.call("listen", json!({ "soft": soft }));
        // Listening takes the pill over; the buttons come back.
        if let Some(q) = question {
            self.put(&q);
        }
    }

    /// Shows a question on the pill, with its buttons. Held `voice` is the caller's matter.
    pub(super) fn put(&self, q: &Question) {
        let _ = if q.confirm {
            // A question of the work in the background may wait as long as it likes.
            let keep = lock(&self.shared).pending.is_none();
            let data = json!({"text": q.text, "offer": q.offer, "keep": keep});
            self.hands.call("confirm", data)
        } else {
            let data = json!({"state": State::Asking.word(), "text": q.text});
            self.hands.call("show", data)
        };
    }

    /// Puts a question and waits for the answer.
    pub(super) fn ask_person(&self, run: &Arc<Stop>, question: Question, aloud: bool) -> Answer {
        let (tx, rx) = channel();
        {
            let mut s = lock(&self.shared);
            // Checked under the lock that Stop takes, so it cannot slip in between.
            if run.is_stopped() {
                return Answer::Stopped;
            }
            s.pending = Some(Pending {
                answer: tx,
                confirm: question.confirm,
                misses: 0,
                until: Instant::now() + ASK_WAIT,
            });
            s.live.question = Some(question.clone());
            s.live.state = State::Asking;
            s.live.stamp = crate::agent::run::stamp();
        }
        if question.confirm {
            self.output(run, "confirm", json!({"text": question.text}));
        } else {
            self.show(run, State::Asking, &question.text);
        }
        self.say(run, &question.text, aloud);
        self.listen_soon();
        let answer = loop {
            match rx.recv_timeout(ASK_NAP) {
                Ok(answer) => break answer,
                Err(RecvTimeoutError::Disconnected) => break Answer::No,
                Err(RecvTimeoutError::Timeout) => {
                    let late = |p: &Pending| Instant::now() > p.until;
                    let mut s = lock(&self.shared);
                    if s.pending.as_ref().is_some_and(late) {
                        s.pending = None;
                        break Answer::No;
                    }
                }
            }
        };
        {
            let mut s = lock(&self.shared);
            if !run.is_stopped() {
                s.pending = None;
                s.live.question = None;
                s.listen_by = None;
                s.speaking = 0;
                s.mic.closed();
                s.live.ears = false;
                s.live.stamp = crate::agent::run::stamp();
            }
        }
        // Answered by a button while still asking aloud or listening.
        self.output(run, "hush", json!({}));
        answer
    }

    pub fn on_event(self: &Arc<Self>, event: Event) {
        match event {
            Event::Wake => self.change(|s| {
                s.listen_by = None;
                s.cut_off();
                s.mic.afresh();
                s.live.heard.clear();
                if s.run.is_none() {
                    s.live.state = State::Listening;
                }
            }),
            Event::Cut => {
                self.on_event(Event::Wake);
                lock(&self.shared).mic.startled = true;
            }
            Event::Listening => self.change(|s| {
                s.live.heard.clear();
                s.live.ears = true;
                s.mic.began();
                if s.run.is_none() {
                    s.live.state = State::Listening;
                }
            }),
            Event::Partial(words) => self.change(|s| s.live.heard = words),
            Event::Heard(words) => self.heard(&words),
            Event::Silence => {
                self.change(|s| {
                    s.mic.ended(false);
                    s.live.ears = false;
                    s.live.heard.clear();
                });
                self.silence();
            }
            Event::Stop => self.stop(),
            Event::Answer(yes) => self.answer(yes),
            Event::Routine(id) => {
                if let Ok(Some(r)) = routines::get(&self.ctx.db, &self.ctx.owner_id, &id) {
                    lock(&self.shared).waiting.push_back(r.request);
                }
            }
            // Taken by whoever listens, before it gets here.
            Event::Halt(_) | Event::Reply | Event::Deaf => {}
            Event::Spoke => {
                let mut s = lock(&self.shared);
                s.speaking = s.speaking.saturating_sub(1);
            }
            Event::Denied(what) if what == "mic" => self.change(|s| {
                s.listen_by = None;
                s.mic.closed();
                s.mic.shut = true;
                s.live.ears = false;
                s.live.reply = text::MIC_DENIED.to_string();
                s.live.add(false, text::MIC_DENIED);
                if s.run.is_none() {
                    s.live.state = State::Idle;
                }
            }),
            // The page asks again for what is allowed when the stamp moves.
            Event::Service(_) => self.change(|_| {}),
            Event::Denied(_) | Event::None => {}
        }
    }

    pub(super) fn silence(&self) {
        if self.was_nothing() {
            return;
        }
        if self.listens_on() {
            return;
        }
        let voice = lock(&self.voice);
        let (question, idle) = {
            let mut s = lock(&self.shared);
            let asked = s.pending.is_some() || s.open.is_some();
            let question = s.live.question.clone().filter(|_| asked);
            let idle = s.run.is_none();
            if idle {
                s.live.state = if question.is_some() {
                    State::Asking
                } else {
                    State::Idle
                };
                s.live.stamp = crate::agent::run::stamp();
            }
            (question, idle)
        };
        match question {
            Some(q) => self.put(&q),
            None if idle => {
                let data = json!({"state": State::Idle.word(), "text": ""});
                let _ = self.hands.call("show", data);
            }
            None => {
                drop(voice);
                self.show_again();
            }
        }
    }
}
