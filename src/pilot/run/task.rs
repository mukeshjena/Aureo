//! One request from start to end.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;

use super::side::look::Looking;
use super::side::screen::{needs_screen, Hoped};
use super::{lock, Pilot};
use crate::config::pilot_strings as text;
use crate::memory;
use crate::online::web::Look;
use crate::pilot::brain::Stop;
use crate::pilot::command::Command;
use crate::pilot::gate::{has, words, Draft};
use crate::pilot::hands::Screen;
use crate::pilot::live::{Choices, State};
use crate::pilot::tongue::{self, Tongue};
use crate::state::now_secs;
use crate::state::session::KEY_NAME;
use crate::storage::repos::memory::Origin;
use crate::storage::repos::settings;

/// Model turns for one request.
pub(super) const MAX_TURNS: usize = 40;
/// Turns in a row without one command before giving up.
const MAX_BLANKS: usize = 3;
/// Tries for a reply that does not come at all, and the wait before the next one.
const TRIES: u32 = 3;
const AGAIN_AFTER: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 1500 });
/// Words that point back at what was done before.
const FOLLOWS: &str = "it|that|them|him|her|same|too|also|undo|other|another|else|ones|\
usko|usse|unko|wahi|wohi|waisa|waise|bhi|doosra|dusra|उसको|उसे|उनको|वही|वैसा|भी|दूसरा";

/// How a request ended.
#[derive(Debug, PartialEq)]
pub(super) enum End {
    Done(String),
    Failed(String),
    Stopped,
    /// The person said no to what was asked.
    Declined,
    /// Only beside another task: it needs the screen, so it waits for its turn.
    After,
    /// Only beside another task: the words belong to that one.
    Same,
}

/// What is known while one request is worked on.
pub(super) struct Task {
    pub run: Arc<Stop>,
    pub choices: Choices,
    pub request: String,
    /// Everything the person said for this request.
    pub said: Vec<String>,
    /// What was done, one short line each, for the model.
    pub log: Vec<String>,
    /// The steps kept in the history.
    pub steps: Vec<(String, bool)>,
    /// The newest screen read.
    pub screen: Screen,
    /// The screen the model is looking at, whose numbers it uses.
    pub seen: Screen,
    /// Something was done since `screen` was read.
    pub dirty: bool,
    pub apps: Vec<String>,
    /// What is known about the person, for the model.
    pub facts: Option<String>,
    /// Seconds east of UTC.
    pub offset: i64,
    /// A picture was asked for.
    pub look: bool,
    pub codes: HashSet<String>,
    pub draft: Draft,
    /// How often each action was done on each screen.
    pub counts: HashMap<(Command, u64), u32>,
    pub warned: bool,
    /// Questions that were answered with no.
    pub denied: HashSet<String>,
    /// The model has a picture this turn.
    pub pictured: bool,
    /// It was told once that the message is not sent.
    pub doubted: bool,
    /// Everything it said along the way.
    pub told: Vec<String>,
    /// Alarms, timers and events made for this request.
    pub made: HashSet<String>,
    /// In this reply: the picture was taken, by the camera's own button or by `shutter`.
    pub snapped: Option<bool>,
    /// In this reply: a command led to another screen.
    pub moved: bool,
    /// In this reply: something did not work.
    pub failed: bool,
    /// Commands understood in this reply.
    pub understood: usize,
    /// A secret was met, so the request's words are not stored.
    pub private: bool,
    /// The language of the request.
    pub tongue: Tongue,
    /// The accessibility service is on.
    pub service: bool,
    /// The screen matters for this request, so the model gets to see it.
    pub sees: bool,
    /// Something was done on the phone.
    pub touched: bool,
    /// What the last step should have changed.
    pub hoped: Option<Hoped>,
    /// Text of strangers was read: web pages, or what the agent's work put out.
    pub strange: bool,
    /// What was found on the web, how many of it are new this turn, and what is on its way.
    pub found: Vec<Look>,
    pub fresh: usize,
    pub looks: Vec<Looking>,
    /// In this reply: a search was begun, so nothing written after it can know the result.
    pub asked_now: bool,
    /// The person was told that it takes a moment.
    pub hinted: bool,
    /// Addresses that were found, and the pages the answer comes from.
    pub known: HashSet<String>,
    pub sources: Vec<(String, String)>,
    /// All text of what is open on the phone, when it was asked for.
    pub page: Option<String>,
    /// The notifications that were read, as (key, name).
    pub notes: Vec<(String, String)>,
    /// The longer answer, and the lines of one that is being written.
    pub written: String,
    pub writing: Option<String>,
    /// What there is to say after a command that no model asked for.
    pub answer: Option<String>,
    /// The person's name.
    pub name: String,
    /// Only the closing words are still taken.
    pub last: bool,
    /// It answers something while another task has the screen.
    pub beside: bool,
    /// Something new was said before the last reply was over.
    pub cut: bool,
    pub began: Instant,
    /// How much of `said` the model has seen.
    pub met: usize,
}

impl Task {
    pub fn new(pilot: &Pilot, run: &Arc<Stop>, request: &str) -> Self {
        let apps = pilot.hands.call("apps", json!({})).ok();
        let apps = apps
            .and_then(|v| serde_json::from_value(v["names"].clone()).ok())
            .unwrap_or_default();
        let c = &pilot.ctx;
        let name = settings::get(&c.db, &c.owner_id, KEY_NAME);
        // What a follow-up may point at.
        let (mut strange, mut known) = (false, HashSet::new());
        for p in lock(&pilot.shared).past.iter() {
            if p.is_fresh() {
                strange |= p.strange;
                known.extend(p.sources.iter().map(|s| s.1.clone()));
            }
        }
        Self {
            run: run.clone(),
            choices: Choices::load(&pilot.ctx),
            request: request.to_string(),
            said: vec![request.to_string()],
            log: Vec::new(),
            steps: Vec::new(),
            screen: Screen::default(),
            seen: Screen::default(),
            dirty: true,
            apps,
            facts: memory::about_person(&pilot.ctx),
            offset: crate::platform::utc_offset_secs(now_secs() * 1000),
            look: false,
            codes: HashSet::new(),
            draft: Draft::default(),
            counts: HashMap::new(),
            warned: false,
            denied: HashSet::new(),
            pictured: false,
            doubted: false,
            told: Vec::new(),
            made: HashSet::new(),
            snapped: None,
            moved: false,
            failed: false,
            understood: 0,
            private: false,
            tongue: tongue::of(request),
            service: false,
            sees: false,
            touched: false,
            hoped: None,
            strange,
            found: Vec::new(),
            fresh: 0,
            looks: Vec::new(),
            asked_now: false,
            hinted: false,
            known,
            sources: Vec::new(),
            page: None,
            notes: Vec::new(),
            written: String::new(),
            writing: None,
            answer: None,
            name: name.ok().flatten().unwrap_or_default(),
            last: false,
            beside: false,
            cut: false,
            began: Instant::now(),
            met: 1,
        }
    }

    /// "Remember that ..." works at once; the model hears of it like of a finished step.
    fn heed(&mut self, pilot: &Pilot) {
        let place = memory::PILOT;
        let done = memory::at_once(&pilot.ctx, place, &self.request, Origin::Pilot);
        if let Some(done) = done {
            self.log.push(format!("- {}", done.tell));
            memory::tell(memory::News {
                origin: Origin::Pilot,
                place: place.into(),
                reply: String::new(),
                tally: done.tally,
            });
        }
    }

    fn take_instructions(&mut self, pilot: &Pilot) {
        if self.beside {
            return;
        }
        let added = std::mem::take(&mut lock(&pilot.shared).inbox);
        for words in added {
            self.hear(words);
        }
    }

    /// Takes in what the person says about the request.
    pub(super) fn hear(&mut self, words: String) {
        // New words may allow what was refused before, and may be about the screen.
        self.denied.clear();
        self.doubted = false;
        self.sees |= self.service && needs_screen(&words);
        let tongue = tongue::of(&words);
        if tongue != Tongue::English || words.split_whitespace().count() > 3 {
            self.tongue = tongue;
        }
        self.log.push(format!("- the person said: {words}"));
        self.said.push(words);
    }

    /// One turn, with a picture where one is needed and the model can see it.
    fn turn(&mut self, pilot: &Arc<Pilot>) -> Result<Option<End>, String> {
        if self.sees {
            if let Err(why) = self.read_screen(pilot) {
                self.screen = Screen::default();
                self.log
                    .push(format!("The screen could not be read: {why}"));
            }
        }
        self.seen = self.screen.clone();
        let picture = self.picture(pilot);
        self.pictured = picture.is_some();
        let asked = self.question(pilot, picture.as_deref());
        let heard = self.said.len();
        let mut outcome = self.reply(pilot, &asked);
        // A model that cannot see refuses the whole request, so it is asked without.
        if picture.is_some() && outcome.is_err() && self.understood == 0 {
            self.pictured = false;
            outcome = self.reply(pilot, &self.question(pilot, None));
            if outcome.is_ok() {
                let model = pilot.model.name();
                lock(&pilot.shared).blind.insert(model);
                self.log.push("This model cannot see pictures.".into());
            }
        }
        if outcome.is_ok() && !self.cut {
            // A wish may have been put off meanwhile, which makes the list shorter.
            self.met = heard.min(self.said.len());
        }
        outcome
    }

    /// Whether the model gets to see the screen from the start.
    fn is_about_the_screen(&self, pilot: &Pilot) -> bool {
        // "The same for Ravi" is about what was just done on the phone.
        let follows = has(&words(&self.request), FOLLOWS);
        let touched = || {
            let s = lock(&pilot.shared);
            s.past.back().is_some_and(|p| p.touched && p.is_fresh())
        };
        needs_screen(&self.request) || follows && touched()
    }

    /// The last turn, in which the model only says how far it came.
    fn farewell(&mut self, pilot: &Arc<Pilot>, fixed: &str) -> End {
        self.last = true;
        pilot.show(&self.run, State::Thinking, "");
        match self.reply(pilot, &self.question(pilot, None)) {
            Ok(Some(End::Done(words))) if !words.is_empty() => End::Done(words),
            Ok(Some(End::Failed(words))) if !words.is_empty() => End::Failed(words),
            Ok(Some(End::Stopped)) => End::Stopped,
            _ => End::Failed(fixed.to_string()),
        }
    }

    /// Model turns until the request is finished.
    pub fn think(&mut self, pilot: &Arc<Pilot>) -> End {
        match pilot.hands.call("state", json!({})) {
            Ok(s) => self.service = s["service"].as_bool() == Some(true),
            Err(why) => return End::Failed(why),
        }
        self.sees = self.service && !self.beside && self.is_about_the_screen(pilot);
        let (mut blanks, mut broken) = (0, 0);
        for _ in 0..MAX_TURNS {
            pilot.hold(&self.run);
            if self.run.is_stopped() {
                return End::Stopped;
            }
            if !self.beside {
                if let Some(end) = self.detour(pilot) {
                    return end;
                }
            }
            self.take_instructions(pilot);
            pilot.show(&self.run, State::Thinking, "");
            match self.turn(pilot) {
                // Something was added while it finished, so it goes on with that.
                Ok(Some(End::Done(words))) if self.out_of_date(pilot) => {
                    self.log.push(format!("- finished: {words}"));
                }
                Ok(Some(End::Failed(why))) if why == text::GOING_ROUND => {
                    return self.farewell(pilot, &why);
                }
                Ok(Some(end)) => return end,
                Ok(None) => {}
                // The line dropped or the model stumbled: the screen is still there, so the
                // turn is simply taken again.
                Err(why) => {
                    broken += 1;
                    if broken >= TRIES || why == text::NO_MODEL {
                        return End::Failed(why);
                    }
                    pilot.show(&self.run, State::Thinking, text::TRYING_AGAIN);
                    std::thread::sleep(AGAIN_AFTER * broken);
                    continue;
                }
            }
            broken = 0;
            let blank = self.understood == 0 && self.looks.is_empty() && !self.cut;
            blanks = if blank { blanks + 1 } else { 0 };
            if blanks >= MAX_BLANKS {
                return End::Failed(text::NO_WORDS.to_string());
            }
            self.gather(pilot);
        }
        self.farewell(pilot, text::TOO_LONG)
    }
}

impl Pilot {
    /// Works on one request; runs in its own thread. `known` is what to do when no model has
    /// to find out.
    pub(super) fn work(self: &Arc<Self>, run: &Arc<Stop>, request: &str, known: Option<Command>) {
        let mut task = Task::new(self, run, request);
        lock(&self.shared).mic.open = task.choices.follow_up;
        let quick = known.or_else(|| self.plainly(request, &task.apps));
        let mut plain = quick.is_some();
        if !plain {
            // "Go on" means the newer task from now on.
            lock(&self.shared).parked = None;
        }
        let end = match quick {
            Some(command) => {
                let end = task.plain(self, &command);
                // Nothing was paused, so a song has to be found first.
                if command == Command::Media("play") && matches!(end, End::Failed(_)) {
                    plain = false;
                    task.think(self)
                } else {
                    end
                }
            }
            None => {
                task.heed(self);
                task.think(self)
            }
        };
        self.finish(task, end, plain);
    }
}
