//! Everything the person says or types comes in here, at any time: an answer, a request, or
//! something about the task that runs.

use std::sync::Arc;
use std::time::Instant;

use serde_json::json;

use super::super::side::mind::Job;
use super::super::{lock, Answer, Pilot, Shared};
use super::sort::{sort, untied, Meant};
use super::{aside, Aside, HOLD};
use crate::agent::run::stamp;
use crate::config::pilot_strings as text;
use crate::pilot::brain::Stop;
use crate::pilot::command::instant::{bare, is_stop};
use crate::pilot::command::Command;
use crate::pilot::live::{yes_or_no, Live, Round, State};
use crate::pilot::tongue::{self, strings as said, Tongue};
use crate::state::now_secs;
use crate::state::session::Target;

/// Spoken answers that are not understood before only the buttons are left.
const MISSES: u8 = 2;
/// With fewer words a spoken sentence says too little to change anything a question is about.
const PLAIN_WORDS: usize = 4;
/// Parts of the conversation that stay on the page.
const ROUNDS: usize = 20;
/// Steps told when somebody asks how far it is.
const TOLD: usize = 2;

impl Shared {
    /// Ends the model's reply under way, which knows nothing of the newest words.
    pub fn renew(&mut self) {
        if let Some(turn) = &self.turn {
            turn.stop();
        }
    }

    /// What is on the page when a new request begins: the conversation before it stays.
    fn next_round(&mut self, request: &str, on: bool) -> Live {
        let mut old = std::mem::take(&mut self.live);
        // Words that came just as the last task ended are the request that begins now.
        while old
            .lines
            .last()
            .is_some_and(|l| l.mine && request.contains(l.text.trim()))
        {
            old.lines.pop();
        }
        let mut new = Live {
            running: true,
            state: State::Thinking,
            request: request.to_string(),
            works: old.works,
            queue: old.queue,
            began: old.began,
            stamp: stamp(),
            ..Live::default()
        };
        if on {
            new.rounds = old.rounds;
            if !old.lines.is_empty() {
                if self.veiled {
                    // A step may name what was to be typed.
                    old.steps.clear();
                    for line in old.lines.iter_mut().filter(|l| l.mine) {
                        line.text = text::PRIVATE.into();
                    }
                }
                new.rounds.push(Round {
                    lines: old.lines,
                    steps: old.steps,
                });
            }
            let over = new.rounds.len().saturating_sub(ROUNDS);
            new.rounds.drain(..over);
        }
        if new.rounds.is_empty() {
            new.began = now_secs();
        }
        self.veiled = false;
        new.add(true, request);
        new
    }
}

impl Pilot {
    /// Typed, or said by someone other than the microphone.
    pub fn request(self: &Arc<Self>, request: &str) {
        self.take(request.trim(), false);
    }

    /// Something the microphone heard.
    pub(in crate::pilot::run) fn heard(self: &Arc<Self>, words: &str) {
        let words = words.trim();
        self.change(|s| {
            s.mic.ended(!words.is_empty());
            s.live.ears = false;
            s.live.heard = words.to_string();
        });
        if words.is_empty() {
            return self.silence();
        }
        self.take(words, true);
        self.change(|s| s.live.heard.clear());
    }

    fn take(self: &Arc<Self>, words: &str, spoken: bool) {
        if words.is_empty() {
            return;
        }
        let (asked, running) = {
            let s = lock(&self.shared);
            (s.pending.as_ref().map(|p| p.confirm), s.run.is_some())
        };
        if is_stop(words) {
            if running {
                self.change(|s| s.live.add(true, words));
            }
            return self.stop();
        }
        self.cut_in();
        lock(&self.shared).mic.afresh();
        if let Some(confirm) = asked {
            return self.while_asked(words, confirm, spoken);
        }
        if self.answer_open(words) {
            return self.change(|s| s.live.add(true, words));
        }
        self.change(|s| s.live.add(true, words));
        if self.steered(words) {
            return;
        }
        if running {
            self.while_running(words);
        } else {
            self.begin(words, true);
        }
    }

    /// Words while a question of the task is open. Only a plain yes or no decides about
    /// something risky; other words change what is wanted, and then it is asked about anew.
    fn while_asked(self: &Arc<Self>, words: &str, confirm: bool, spoken: bool) {
        let again = |s: &mut Shared| s.listen_by = Some(Instant::now());
        if aside(words) == Some(Aside::Wait) {
            self.change(|s| {
                if let Some(p) = &mut s.pending {
                    p.until = Instant::now() + HOLD;
                }
                again(s);
            });
            return;
        }
        // A small question in between; the other one stays open.
        let small = self.plainly(words, &[]);
        let small = small.filter(|c| matches!(c, Command::Done(_)) || confirm && c.is_aside());
        if small.is_some() && yes_or_no(words).is_none() && self.do_aside(words) {
            return self.change(|s| s.live.add(true, words));
        }
        let answer = if !confirm {
            Answer::Words(words.to_string())
        } else {
            match (yes_or_no(words), sort(words)) {
                (Some(true), _) => Answer::Yes,
                (Some(false), _) | (_, Meant::Drop | Meant::Wrong) => Answer::No,
                (_, Meant::Beside(own)) => {
                    self.change(|s| s.live.add(true, words));
                    return self.see_beside(&own);
                }
                (_, Meant::Later(own)) => {
                    self.change(|s| s.live.add(true, words));
                    return self.put_behind(&own);
                }
                (_, Meant::Nothing | Meant::Thanks | Meant::Here | Meant::Progress) => {
                    return self.ask_again();
                }
                (_, Meant::Open) if spoken && words.split_whitespace().count() < PLAIN_WORDS => {
                    return self.missed();
                }
                _ => Answer::Words(words.to_string()),
            }
        };
        let mut s = lock(&self.shared);
        if let Some(p) = s.pending.take() {
            s.live.add(true, words);
            s.live.stamp = stamp();
            let _ = p.answer.send(answer);
        }
    }

    /// Puts the open question once more, for someone who lost it.
    fn ask_again(&self) {
        let question = lock(&self.shared).live.question.clone();
        if let Some(q) = question {
            if crate::pilot::live::Choices::load(&self.ctx).speak {
                self.speak(&q.text);
            }
            self.listen_soon();
        }
    }

    /// That was neither yes nor no.
    fn missed(&self) {
        let again = {
            let mut s = lock(&self.shared);
            let Some(p) = &mut s.pending else { return };
            p.misses += 1;
            let again = p.misses <= MISSES;
            if again {
                s.listen_by = Some(Instant::now());
            }
            again
        };
        if !again {
            // Hearing took the pill over; the buttons come back.
            self.silence();
        }
    }

    /// Words while a task runs and nothing was asked. The task always goes on, with them or
    /// beside them.
    fn while_running(self: &Arc<Self>, words: &str) {
        let tongue = tongue::of(words);
        let meant = sort(words);
        if meant != Meant::Progress && self.do_aside(untied(words)) {
            return;
        }
        match meant {
            Meant::Nothing => {}
            Meant::Thanks => self.chat(tongue.pick(said::WELCOME)),
            Meant::Here => self.chat(tongue.pick(said::HERE)),
            Meant::Progress => self.chat(&self.progress(tongue)),
            Meant::Drop => self.stop(),
            Meant::Forget => {
                self.change(|s| s.live.queue.clear());
                self.chat(tongue.pick(said::ONLY_THIS));
            }
            // It stands still until the person has said what they want instead.
            Meant::Wrong => {
                self.change(|s| {
                    s.inbox.push(words.to_string());
                    s.held = true;
                    s.renew();
                });
                self.chat(tongue.pick(said::WHAT_ELSE));
                self.listen_soon();
            }
            Meant::First(wish) => self.put_before(&wish),
            Meant::Later(wish) => self.put_behind(&wish),
            Meant::Beside(wish) => self.see_beside(&wish),
            Meant::Change => {
                self.tell_task(words);
                self.chat(tongue.pick(said::OKAY));
            }
            Meant::Open => self.tell_task(words),
        }
    }

    /// Gives the running task new words. What the model was just writing knows nothing of
    /// them, so it is asked anew.
    pub(in crate::pilot::run) fn tell_task(&self, words: &str) {
        self.change(|s| {
            s.inbox.push(words.to_string());
            s.held = false;
            s.renew();
        });
    }

    /// What the task has done and what comes after it, from what is known here.
    pub(in crate::pilot::run) fn progress(&self, tongue: Tongue) -> String {
        let (mut out, next) = {
            let s = lock(&self.shared);
            let live = &s.live;
            let out = if s.held {
                tongue.pick(said::WAITING).to_string()
            } else if let Some(now) = live.steps.last().filter(|s| s.ok.is_none()) {
                tongue.fill(said::DOING, &now.text)
            } else {
                let done: Vec<&str> = live
                    .steps
                    .iter()
                    .rev()
                    .filter(|s| s.ok == Some(true))
                    .take(TOLD)
                    .map(|s| s.text.as_str())
                    .collect();
                match done.as_slice() {
                    [] => tongue.pick(said::BEGINS).to_string(),
                    [last] => tongue.fill(said::SO_FAR, last),
                    [last, before, ..] => tongue.fill(said::SO_FAR, &format!("{before}, {last}")),
                }
            };
            (out, live.queue.first().map(|w| w.words.clone()))
        };
        if let Some(next) = next {
            out.push(' ');
            out.push_str(&tongue.fill(said::THEN, &next));
        }
        if let Some(job) = self.jobs().into_iter().find(Job::runs) {
            out.push(' ');
            out.push_str(&job.stands(tongue, now_secs()));
        }
        out
    }

    /// Begins to work on a request. `own` when the person just said it, as opposed to a wish
    /// that had to wait or a routine.
    pub(in crate::pilot::run) fn begin(self: &Arc<Self>, request: &str, own: bool) {
        self.start_run(request, own, None);
    }

    /// The same where it is known already what is to be done.
    pub(super) fn begin_with(self: &Arc<Self>, request: &str, command: Command) {
        self.start_run(request, true, Some(command));
    }

    fn start_run(self: &Arc<Self>, request: &str, own: bool, command: Option<Command>) {
        let run = Arc::new(Stop::default());
        {
            let mut s = lock(&self.shared);
            if s.run.is_some() {
                // Another one was quicker.
                s.inbox.push(request.to_string());
                s.renew();
                return;
            }
            s.run = Some(run.clone());
            s.turn = None;
            s.inbox.clear();
            s.first.clear();
            s.dropped.clear();
            s.listen_by = None;
            s.held = false;
            s.patience = None;
            if own {
                s.speaking = 0;
                s.mic.afresh();
            }
            let on = s.past.back().is_some_and(|p| p.is_fresh());
            s.live = s.next_round(request, on);
        }
        crate::platform::reply_running(text::RUNNING_TITLE, &Target::Pilot.to_string());
        let (pilot, worker, words) = (self.clone(), run.clone(), request.to_string());
        let spawned = std::thread::Builder::new()
            .name("pilot".into())
            .spawn(move || pilot.work(&worker, &words, command));
        if spawned.is_err() {
            self.stop();
            crate::platform::reply_stopped();
        }
    }

    /// What was said too late for the last task, or waited for its end, is the next request.
    pub(in crate::pilot::run) fn go_to_next(self: &Arc<Self>, late: &[String]) {
        if !late.is_empty() {
            return self.begin(&late.join("\n"), false);
        }
        let next = {
            let mut s = lock(&self.shared);
            let free = s.run.is_none() && !s.live.queue.is_empty();
            free.then(|| s.live.queue.remove(0))
        };
        if let Some(wish) = next {
            self.begin(&wish.words, false);
        }
    }

    /// Clears the page for a new conversation; what was said before is not known to it.
    pub fn forget_talk(&self) {
        let mut s = lock(&self.shared);
        if s.run.is_some() {
            return;
        }
        s.past.clear();
        s.parked = None;
        s.unsaid = None;
        s.live = Live {
            works: std::mem::take(&mut s.live.works),
            question: s.live.question.take(),
            state: s.live.state,
            stamp: stamp(),
            ..Live::default()
        };
    }

    /// Shows what the task does right now, after something else stood on the pill.
    pub(in crate::pilot::run) fn show_again(&self) {
        let (run, state, words) = {
            let s = lock(&self.shared);
            let Some(run) = s.run.clone() else { return };
            let step = s.live.steps.last().filter(|s| s.ok.is_none());
            let words = step.map(|s| s.text.clone()).unwrap_or_default();
            (run, s.live.state, words)
        };
        if matches!(state, State::Thinking | State::Acting | State::Speaking) {
            let _voice = lock(&self.voice);
            if !run.is_stopped() {
                let data = json!({"state": state.word(), "text": words});
                let _ = self.hands.call("show", data);
            }
        }
    }

    /// Thanks, a sign of life or taking something back, while nothing runs. `true` when that
    /// was it.
    pub(super) fn small_talk(self: &Arc<Self>, words: &str) -> bool {
        let tongue = tongue::of(words);
        match sort(words) {
            Meant::Thanks => self.chat(tongue.pick(said::WELCOME)),
            Meant::Here if !bare(words).contains("suno") => self.chat(tongue.pick(said::HERE)),
            Meant::Drop => self.chat(tongue.pick(said::OKAY)),
            // "Okay" may answer what the last reply asked.
            Meant::Nothing => {
                let s = lock(&self.shared);
                let asked = s
                    .past
                    .back()
                    .is_none_or(|p| p.result.trim_end().ends_with('?'));
                if asked {
                    return false;
                }
            }
            _ => return false,
        }
        if crate::pilot::live::Choices::load(&self.ctx).follow_up {
            self.keep_listening();
        }
        true
    }
}
