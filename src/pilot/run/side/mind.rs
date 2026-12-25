//! Keeps an eye on the work in the background and tells the person when it is ready, asks
//! something or needs a permission. The work itself belongs to the coding agent.

use std::sync::Arc;

use serde_json::{json, Value};

use super::super::{lock, Pilot, Shared};
use crate::agent::run::{self, Approval, Asked, Decision};
use crate::pilot::command::instant::bare;
use crate::pilot::desk::{Ending, How};
use crate::pilot::live::{is_allow_all, yes_or_no, Choices, Phase, Question, State, Work};
use crate::pilot::tongue::work::{asked, closing, leave, short};
use crate::pilot::tongue::{strings as said, Tongue};
use crate::state::now_secs;
use crate::state::session::Target;
use crate::storage::repos::code::Place;

/// Pieces of work kept on the page.
const KEPT: usize = 6;
/// A yes to opening something that is not a yes to anything else.
const OPEN_IT: &str = "open|open it|yes open it|yes open|show me|show it|kholo|khol do|haan kholo|\
haan khol do|dikhao|haan dikhao|खोलो|खोल दो|हां खोलो|हाँ खोलो|हां खोल दो|हाँ खोल दो|दिखाओ";

/// What the work waits for.
#[derive(Debug, Clone, PartialEq)]
pub enum About {
    /// A yes or no to one change or command.
    Leave(Approval),
    /// An answer in words.
    Answer(Asked),
}

/// A piece of work that Pilot gave to the agent.
#[derive(Debug, Clone)]
pub struct Job {
    pub work: Work,
    tongue: Tongue,
    /// Its closing words are the result and are read out.
    pub speaks: bool,
    about: Option<About>,
    /// Something the person has not been told yet.
    news: bool,
    /// The person stopped it here; it takes a moment to end.
    halted: bool,
    pub said: String,
    made: Option<String>,
}

/// A question about background work that was put to the person.
#[derive(Debug, Clone)]
pub struct Open {
    at: Place,
    /// Nothing: whether to open what is ready.
    about: Option<About>,
}

fn about(live: &run::Live) -> Option<About> {
    let leave = live.pending.clone().map(About::Leave);
    leave.or_else(|| live.question.clone().map(About::Answer))
}

/// What it does right now, for the row on the page.
fn doing(live: &run::Live) -> String {
    match &live.command {
        Some(line) if live.about.is_empty() => short(line),
        Some(_) => short(&live.about),
        None => live.status.clone(),
    }
}

impl Job {
    pub fn new(at: Place, name: &str, tongue: Tongue, speaks: bool) -> Self {
        Self {
            work: Work {
                at,
                name: name.to_string(),
                phase: Phase::Working,
                doing: String::new(),
                since: now_secs(),
                ended: None,
            },
            tongue,
            speaks,
            about: None,
            news: false,
            halted: false,
            said: String::new(),
            made: None,
        }
    }

    pub fn runs(&self) -> bool {
        self.work.ended.is_none()
    }

    pub fn awaits_leave(&self) -> bool {
        matches!(self.about, Some(About::Leave(_)))
    }

    /// The question it waits with, in words for the person.
    pub fn question(&self) -> Option<String> {
        Some(match self.about.as_ref()? {
            About::Leave(a) => leave(a, &self.work.name, self.tongue),
            About::Answer(q) => asked(&q.question, &self.work.name, self.tongue),
        })
    }

    /// How it stands, in one or two sentences.
    pub fn stands(&self, tongue: Tongue, now: i64) -> String {
        let name = &self.work.name;
        match self.work.phase {
            Phase::Waits => {
                let question = self.question().unwrap_or_default();
                format!("{} {question}", tongue.fill(said::WAITS, name))
            }
            Phase::Working => {
                let mut out = tongue.fill(said::STILL, name);
                let minutes = (now - self.work.since) / 60;
                if minutes > 0 {
                    let long = tongue.fill(said::MINUTES, &minutes.to_string());
                    out.push_str(&format!(", {long}"));
                }
                if !self.work.doing.is_empty() {
                    out.push_str(&format!(": {}", self.work.doing));
                }
                out.push('.');
                out
            }
            Phase::Ended(How::Done) => tongue.fill(said::IS_READY, name),
            Phase::Ended(how) => tongue.fill(closing(how), name),
        }
    }

    /// Takes in how the work stands now; `true` when the person should hear of it.
    fn follow(&mut self, live: Option<&run::Live>, ending: Option<Ending>) -> bool {
        let before = (self.work.phase, self.about.clone());
        if let Some(live) = live.filter(|l| l.running) {
            self.about = about(live);
            self.work.doing = doing(live);
            self.work.ended = None;
            self.work.phase = if self.about.is_some() {
                Phase::Waits
            } else {
                Phase::Working
            };
            let new = self.about.is_some() && before.1 != self.about;
            // Answered elsewhere, or a new question: the old news is no news any more.
            if before.1 != self.about {
                self.news = new;
            }
        } else if let Some(ending) = ending {
            self.about = None;
            self.work.doing.clear();
            self.work.ended = Some(now_secs());
            self.work.phase = Phase::Ended(ending.how);
            self.said = ending.said;
            self.made = ending.made;
            // Whoever stopped it knows that.
            self.news = ending.how != How::Stopped;
        }
        before != (self.work.phase, self.about.clone())
    }

    /// What is said at its end, and whether opening it is offered.
    fn farewell(&self) -> (String, bool) {
        let name = &self.work.name;
        match self.work.phase {
            Phase::Ended(How::Done) if self.speaks && !self.said.is_empty() => {
                (format!("{name}: {}", short(&self.said)), false)
            }
            Phase::Ended(How::Done) => {
                let made = self.made.as_deref();
                let file = made.map(|m| m.rsplit('/').next().unwrap_or(m));
                let what = file.unwrap_or(name);
                (self.tongue.fill(said::READY, what), true)
            }
            Phase::Ended(how) => (self.tongue.fill(closing(how), name), false),
            _ => (self.question().unwrap_or_default(), false),
        }
    }
}

impl Shared {
    /// The rows on the page say how the work stands.
    pub fn list_works(&mut self) {
        self.live.works = self.jobs.iter().rev().map(|j| j.work.clone()).collect();
        self.live.stamp = run::stamp();
    }
}

impl Pilot {
    /// Newest first.
    pub fn jobs(&self) -> Vec<Job> {
        lock(&self.shared).jobs.iter().rev().cloned().collect()
    }

    pub fn newest_job(&self) -> Option<Job> {
        lock(&self.shared).jobs.last().cloned()
    }

    pub fn job_in(&self, project: &str) -> Option<Job> {
        let jobs = self.jobs();
        jobs.into_iter().find(|j| j.work.at.project == project)
    }

    /// Keeps an eye on this work from now on. Work on the same conversation replaces it.
    pub fn track(&self, job: Job) {
        let mut s = lock(&self.shared);
        s.jobs.retain(|j| j.work.at != job.work.at);
        s.jobs.push(job);
        while s.jobs.len() > KEPT {
            // What still runs is never dropped.
            let Some(old) = s.jobs.iter().position(|j| !j.runs()) else {
                break;
            };
            s.jobs.remove(old);
        }
        s.list_works();
    }

    /// Stops a piece of work because the person said so, which is then no news to them.
    pub fn halt_job(&self, at: &Place) {
        self.desk.stop(at);
        let mut s = lock(&self.shared);
        if let Some(job) = s.jobs.iter_mut().find(|j| j.work.at == *at) {
            job.about = None;
            job.news = false;
            job.halted = true;
            job.work.doing.clear();
            job.work.phase = Phase::Ended(How::Stopped);
            job.work.ended = Some(now_secs());
        }
        s.list_works();
    }

    /// Opens what the work made, or else its conversation.
    pub fn open_job(&self, job: &Job) -> Result<(), String> {
        let at = &job.work.at;
        if let Some(file) = job.made.as_deref().filter(|_| !job.runs()) {
            if self.desk.show(at, file) {
                return Ok(());
            }
        }
        self.go(&Target::Code(at.project.clone(), Some(at.session)))
    }

    pub fn open_work(&self, at: &Place) {
        if let Some(job) = self.jobs().iter().find(|j| j.work.at == *at) {
            let _ = self.open_job(job);
        }
    }

    /// Looks how all work stands, and tells what is new once nobody is busy with something.
    pub(in crate::pilot::run) fn mind(self: &Arc<Self>) {
        for job in self.jobs() {
            let at = &job.work.at;
            let live = self.desk.state(at);
            let running = live.as_ref().is_some_and(|l| l.running);
            if job.halted {
                if !running {
                    self.change(|s| {
                        if let Some(j) = s.jobs.iter_mut().find(|j| j.work.at == *at) {
                            j.halted = false;
                        }
                    });
                }
                continue;
            }
            // Read once, when it has just ended.
            let ending = (!running && job.runs()).then(|| self.desk.ending(at));
            if !running && ending.is_none() {
                continue;
            }
            let mut s = lock(&self.shared);
            let Some(now) = s.jobs.iter_mut().find(|j| j.work.at == *at) else {
                continue;
            };
            let before = now.work.clone();
            let moved = now.follow(live.as_ref(), ending);
            let changed = moved || before != now.work;
            let about = now.about.clone();
            // The question on the screen was answered on the Code page, or is over.
            let gone = moved
                && s.open
                    .as_ref()
                    .is_some_and(|o| o.at == *at && o.about.is_some() && o.about != about);
            if gone {
                s.open = None;
                s.live.question = None;
                if s.run.is_none() {
                    s.live.state = State::Idle;
                }
            }
            if changed {
                s.list_works();
            }
            drop(s);
            if gone {
                self.quiet_pill();
            }
        }
        self.bring_news();
    }

    fn quiet_pill(&self) {
        let _voice = lock(&self.voice);
        if lock(&self.shared).run.is_none() {
            let data = json!({"state": State::Idle.word(), "text": ""});
            let _ = self.hands.call("show", data);
        }
    }

    fn bring_news(&self) {
        {
            let s = lock(&self.shared);
            if s.is_busy() || s.open.is_some() || !s.jobs.iter().any(|j| j.news) {
                return;
            }
        }
        // Nobody wants a voice out of nowhere in a meeting or during a call.
        let phone = self.hands.call("state", json!({})).unwrap_or(Value::Null);
        let hush = phone["hush"].as_bool() == Some(true);
        if phone["front"].as_bool() == Some(true) {
            // Whoever looks at the session sees it there.
            let here = crate::pilot::watched();
            for job in &mut lock(&self.shared).jobs {
                job.news &= here.as_ref() != Some(&job.work.at);
            }
        }
        let choices = Choices::load(&self.ctx);
        let (words, question) = {
            let mut s = lock(&self.shared);
            if s.is_busy() || s.open.is_some() {
                return;
            }
            let Some(job) = s.jobs.iter_mut().find(|j| j.news) else {
                return;
            };
            job.news = false;
            let (words, offer) = job.farewell();
            let options = match &job.about {
                Some(About::Answer(q)) => {
                    q.question.options.iter().map(|o| o.title.clone()).collect()
                }
                _ => Vec::new(),
            };
            let confirm = offer || job.awaits_leave();
            let question = (offer || job.about.is_some()).then(|| Question {
                text: words.clone(),
                options,
                confirm,
                offer,
            });
            let open = Open {
                at: job.work.at.clone(),
                about: job.about.clone(),
            };
            if question.is_some() {
                s.open = Some(open);
                s.live.question.clone_from(&question);
                s.live.state = State::Asking;
            }
            s.live.stamp = run::stamp();
            (words, question)
        };
        {
            let _voice = lock(&self.voice);
            match &question {
                Some(q) => self.put(q),
                None => {
                    let data = json!({"state": State::Done.word(), "text": words});
                    let _ = self.hands.call("show", data);
                }
            };
        }
        if choices.speak && !hush {
            self.speak(&words);
            // The microphone opens by itself only for someone who chose that.
            if question.is_some() && choices.follow_up {
                self.listen_soon();
            }
        }
    }

    /// Takes words as the answer to an open question of the background work. `false` when
    /// they are none, so they are a request of their own.
    pub(in crate::pilot::run) fn answer_open(self: &Arc<Self>, words: &str) -> bool {
        let Some(open) = lock(&self.shared).open.clone() else {
            return false;
        };
        let decision = match &open.about {
            Some(About::Answer(_)) => None,
            None if OPEN_IT.split('|').any(|w| w == bare(words)) => Some(Decision::Allow),
            _ if is_allow_all(words) => Some(Decision::AllowAll),
            _ => match yes_or_no(words) {
                Some(true) => Some(Decision::Allow),
                Some(false) => Some(Decision::Reject),
                None => {
                    self.put_off(&open);
                    return false;
                }
            },
        };
        self.close(&open, decision, words);
        true
    }

    pub(in crate::pilot::run) fn put_off_open(&self) {
        let open = lock(&self.shared).open.clone();
        if let Some(open) = open {
            self.put_off(&open);
        }
    }

    /// Something else is wanted first. A question of the work comes back afterwards; whether
    /// to open something does not.
    fn put_off(&self, open: &Open) {
        let mut s = lock(&self.shared);
        s.open = None;
        s.live.question = None;
        if open.about.is_some() {
            if let Some(job) = s.jobs.iter_mut().find(|j| j.work.at == open.at) {
                job.news = true;
            }
        }
    }

    /// Allow or Cancel was pressed for the open question of the work.
    pub(in crate::pilot::run) fn press_open(self: &Arc<Self>, yes: bool) {
        let open = lock(&self.shared).open.clone();
        if let Some(open) = open.filter(|o| !matches!(o.about, Some(About::Answer(_)))) {
            let decision = if yes {
                Decision::Allow
            } else {
                Decision::Reject
            };
            self.close(&open, Some(decision), "");
        }
    }

    fn close(self: &Arc<Self>, open: &Open, decision: Option<Decision>, words: &str) {
        let tongue = {
            let mut s = lock(&self.shared);
            s.open = None;
            s.listen_by = None;
            s.speaking = 0;
            s.mic.closed();
            s.live.ears = false;
            s.live.question = None;
            s.live.state = State::Idle;
            s.live.stamp = run::stamp();
            let job = s.jobs.iter().find(|j| j.work.at == open.at);
            job.map_or(Tongue::English, |j| j.tongue)
        };
        {
            let _voice = lock(&self.voice);
            let _ = self.hands.call("hush", json!({}));
            let data = json!({"state": State::Idle.word(), "text": ""});
            let _ = self.hands.call("show", data);
        }
        // A yes counts only for the very thing that was asked.
        let now = self.desk.state(&open.at);
        let now = now.as_ref().filter(|l| l.running).and_then(about);
        match (&open.about, decision) {
            (None, Some(Decision::Allow | Decision::AllowAll)) => self.open_work(&open.at),
            (None, _) => {}
            (Some(asked), _) if now.as_ref() != Some(asked) => {
                let late = tongue.pick(said::LATE);
                if Choices::load(&self.ctx).speak {
                    self.speak(late);
                }
            }
            (Some(About::Leave(_)), Some(d)) => self.desk.decide(&open.at, d),
            (Some(About::Answer(q)), _) => self.desk.reply(&open.at, q.number, words),
            (Some(About::Leave(_)), None) => {}
        }
    }
}
