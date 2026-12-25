//! The conversation around the tasks: listening again after an answer, waiting, going on,
//! doing something again, and saying goodbye.

pub mod ears;
mod hear;
mod sort;
mod tell;
pub mod wishes;

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{lock, Pilot};
use crate::config::pilot_strings as text;
use crate::pilot::brain::Stop;
use crate::pilot::command::instant::{bare, instant};
use crate::pilot::command::plain::{quick, Around};
use crate::pilot::command::{label, App, Command};
use crate::pilot::live::{Choices, State};
use crate::pilot::tongue::{self, strings as said};
use crate::state::now_secs;

/// Rounds of listening without a word after "wait" before the conversation is over.
const PATIENT: u8 = 6;
/// Longest a task stands still after "wait".
const HOLD: Duration = Duration::from_secs(180);

/// What is meant for the conversation itself, not for a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aside {
    Bye,
    Wait,
    GoOn,
    Again,
    Undo,
}

const BYE: &str = "bye|bye bye|goodbye|good bye|that's all|thats all|that is all|that will be all|\
that's it|nothing else|nothing|no that's all|thanks that's all|thank you that's all|\
thanks bye|that's all thanks|thats all thanks|no thanks|no thank you|thank you bye|we are done|bas|bas itna hi|bas ho gaya|itna hi|aur kuch nahi|kuch nahi|\
alvida|theek hai bas|chalo bye|बस|बस इतना ही|और कुछ नहीं|कुछ नहीं|अलविदा|बाय";
const WAIT: &str = "wait|wait wait|wait a moment|wait a minute|wait a second|hold on|hang on|\
one moment|one minute|one second|just a second|just a minute|pause that|ek minute|ek second|\
ek minute ruko|ek min|ruk|ruko ek second|zara ruko|ruko zara|ruko ek minute|thoda ruko|thehro|रुको ज़रा|ज़रा रुको|एक मिनट|\
एक मिनट रुको|एक सेकंड|ठहरो";
const GO_ON: &str =
    "go on|resume it|continue it|continue|carry on|keep going|go ahead|okay go on|ok go on|you can go on|\
aage badho|aage badhte raho|jaari rakho|haan aage badho|karte raho|आगे बढ़ो|जारी रखो|करते रहो";
const AGAIN: &str = "again|do it again|do that again|once more|one more time|repeat that|\
same again|try again|phir se|phir se karo|dobara|dobara karo|ek baar aur|ek aur baar|\
फिर से|फिर से करो|दोबारा|दोबारा करो|एक बार और";

const UNDO: &str = "undo|undo it|undo that|undo this|take that back|take it back|put it back|\
change it back|turn it back|wapas karo|wapas kar do|isko wapas karo|pehle jaisa karo|\
pehle jaisa kar do|undo karo|undo kar do|वापस करो|वापस कर दो|पहले जैसा करो|पहले जैसा कर दो";
/// Of the words for goodbye, those that also end what is being done.
const ENOUGH: &str = "bas|bas ho gaya|we are done|बस";

fn is_enough(words: &str) -> bool {
    let s = bare(words);
    ENOUGH.split('|').any(|p| p == s)
}

/// Only whole and clear phrases count, as everywhere without a model.
pub fn aside(words: &str) -> Option<Aside> {
    let s = bare(&words.replace('\u{2019}', "'"));
    let is = |all: &str| all.split('|').any(|p| p == s);
    if is(BYE) {
        Some(Aside::Bye)
    } else if is(WAIT) {
        Some(Aside::Wait)
    } else if is(GO_ON) {
        Some(Aside::GoOn)
    } else if is(AGAIN) {
        Some(Aside::Again)
    } else if is(UNDO) {
        Some(Aside::Undo)
    } else {
        None
    }
}

impl Pilot {
    /// The battery in percent, and whether it charges.
    pub(in crate::pilot::run) fn battery(&self) -> Option<(u8, bool)> {
        let state = self.hands.call("state", json!({})).ok()?;
        let level = u8::try_from(state["level"].as_u64()?).ok()?;
        Some((level, state["charging"].as_bool() == Some(true)))
    }

    /// The command for a request that needs no model.
    pub(in crate::pilot::run) fn plainly(&self, request: &str, apps: &[String]) -> Option<Command> {
        if let Some(command) = instant(request, apps) {
            return Some(command);
        }
        let now = now_secs();
        let (work, working) = {
            let s = lock(&self.shared);
            (!s.jobs.is_empty(), s.jobs.iter().any(|j| j.runs()))
        };
        let around = Around {
            now,
            offset: crate::platform::utc_offset_secs(now * 1000),
            battery: &|| self.battery(),
            work,
            working,
        };
        quick(request, &around)
    }

    /// Words that steer the conversation. `true` when they were such and are dealt with.
    fn steered(self: &Arc<Self>, words: &str) -> bool {
        let tongue = tongue::of(words);
        let (running, held, last) = {
            let s = lock(&self.shared);
            let last = s.past.back().map(|p| p.request.clone());
            (s.run.is_some(), s.held, last)
        };
        // "Pause" is meant for a song when there is one.
        let silent = || {
            let state = self.hands.call("state", json!({}));
            !state.is_ok_and(|s| s["sound"].as_bool() == Some(true))
        };
        let meant = match (aside(words), bare(words).as_str()) {
            (None, "pause") if running && silent() => Some(Aside::Wait),
            (None, "resume") if held => Some(Aside::GoOn),
            (meant, _) => meant,
        };
        let Some(meant) = meant else {
            return !running && self.small_talk(words);
        };
        match meant {
            Aside::Bye if running && !is_enough(words) => {
                // The work is not to be given up, only the talking.
                self.change(|s| s.mic.shut = true);
                self.chat(tongue.pick(said::OKAY));
                true
            }
            Aside::Bye => {
                self.stop();
                if !running {
                    let okay = tongue.pick(said::OKAY);
                    self.change(|s| s.live.reply = okay.to_string());
                    self.chat(okay);
                }
                true
            }
            Aside::Wait => {
                let words = tongue.pick(said::WAITING);
                self.change(|s| {
                    s.held = running;
                    // "wait" also asks for time to think of the next words.
                    s.patience = Some(PATIENT);
                    s.listen_by = Some(Instant::now());
                    if running {
                        s.live.reply = words.to_string();
                        s.live.add(false, words);
                    }
                });
                true
            }
            Aside::GoOn if held => {
                self.change(|s| {
                    s.held = false;
                    s.live.reply.clear();
                });
                true
            }
            // It goes on anyway.
            Aside::GoOn if running => true,
            Aside::GoOn => {
                if self.resume() {
                    return true;
                }
                let rest = lock(&self.shared).take_unsaid();
                if let Some(rest) = &rest {
                    self.speak(rest);
                    if Choices::load(&self.ctx).follow_up {
                        self.keep_listening();
                    }
                }
                rest.is_some()
            }
            Aside::Undo if !running => match self.undone() {
                Some(command) => {
                    self.begin_with(words, command);
                    true
                }
                None => false,
            },
            Aside::Again if !running => match last.filter(|l| l != text::PRIVATE) {
                Some(last) => {
                    self.begin(&last, true);
                    true
                }
                None => false,
            },
            _ => false,
        }
    }

    /// Stands still after "wait" until the person says something, or for good when they
    /// do not.
    pub(in crate::pilot::run) fn hold(&self, run: &Arc<Stop>) {
        let held = || lock(&self.shared).held && !run.is_stopped();
        if !self.is_main(run) || !held() {
            return;
        }
        self.show(run, State::Asking, text::HELD_LINE);
        let began = Instant::now();
        while held() {
            if began.elapsed() > HOLD {
                self.stop();
                return;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        self.update(run, |l| l.state = State::Thinking);
    }

    /// Small things are done at once while a task goes on, without disturbing it. `true` when
    /// this was one.
    fn do_aside(self: &Arc<Self>, request: &str) -> bool {
        let Some(command) = self.plainly(request, &[]).filter(Command::is_aside) else {
            return false;
        };
        let (pilot, tongue) = (self.clone(), tongue::of(request));
        // The phone may take a moment, and whoever asked is the thread that hears.
        let spawned = std::thread::Builder::new()
            .name("pilot-aside".into())
            .spawn(move || {
                let words = match &command {
                    Command::Done(words) => words.clone(),
                    Command::App(App::Status) => {
                        let now = now_secs();
                        let jobs = pilot.jobs();
                        let one = jobs.iter().find(|j| j.runs()).or(jobs.first());
                        one.map(|j| j.stands(tongue, now)).unwrap_or_default()
                    }
                    Command::App(App::Halt) => {
                        let jobs = pilot.jobs();
                        let Some(job) = jobs.iter().find(|j| j.runs()) else {
                            return;
                        };
                        pilot.halt_job(&job.work.at);
                        tongue.fill(said::ENDED, &job.work.name)
                    }
                    Command::App(App::Tell(what)) => {
                        let Some(job) = pilot.newest_job().filter(|j| !j.awaits_leave()) else {
                            return;
                        };
                        pilot.desk.send(&job.work.at, what);
                        tongue.pick(said::PASSED_ON).to_string()
                    }
                    other => {
                        let Some(data) = other.act((0, 0), |_| 0) else {
                            return;
                        };
                        match pilot.hands.call("act", data) {
                            Err(why) => why,
                            // Seen or heard at once, so nobody has to say it.
                            Ok(_)
                                if !matches!(
                                    other,
                                    Command::Timer { .. } | Command::Alarm { .. }
                                ) =>
                            {
                                return pilot.change(|s| s.live.add(false, &label(other, None)));
                            }
                            Ok(_) => label(other, None),
                        }
                    }
                };
                pilot.chat(&words);
            });
        spawned.is_ok()
    }

    /// Speaks for no task in particular.
    pub(in crate::pilot::run) fn speak(&self, words: &str) {
        if words.trim().is_empty() {
            return;
        }
        let _voice = lock(&self.voice);
        let data = self.speaks(words);
        let _: Result<Value, String> = self.hands.call("say", data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_phrases_steer() {
        for (words, meant) in [
            ("Bye!", Aside::Bye),
            ("that's all", Aside::Bye),
            ("That\u{2019}s all, thanks", Aside::Bye),
            ("bas", Aside::Bye),
            ("बस", Aside::Bye),
            ("Wait a minute", Aside::Wait),
            ("ek minute ruko", Aside::Wait),
            ("go on", Aside::GoOn),
            ("aage badho", Aside::GoOn),
            ("again", Aside::Again),
            ("phir se", Aside::Again),
            ("Undo that.", Aside::Undo),
            ("pehle jaisa karo", Aside::Undo),
        ] {
            assert_eq!(aside(words), Some(meant), "{words}");
        }
        for words in [
            "say bye to Ravi",
            "wait for the bus",
            "continue the story about the cow",
            "play it again",
            "bas stop kahan hai",
        ] {
            assert_eq!(aside(words), None, "{words}");
        }
    }
}
