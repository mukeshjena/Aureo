//! Reading the screen: when it is needed at all, how long it is waited for, and whether the
//! last step did anything to it.

use std::time::Duration;

use serde_json::{json, Value};

use super::super::act::Flow;
use super::super::task::Task;
use super::super::Pilot;
use crate::config::pilot_strings as text;
use crate::pilot::brain::screen::{codes_on, signature, BARE};
use crate::pilot::command::{App, Command, Device, Dir};
use crate::pilot::gate::{codes, has, is_vault, is_vault_name, names_a_secret, words};
use crate::pilot::hands::Screen;
use crate::pilot::live::State;

/// Longest the screen is waited for to hold still, in milliseconds.
const SETTLE_MS: u64 = 1500;
/// A screen with next to nothing on it is read again after these waits, in milliseconds.
const FILLING: &[u64] = if cfg!(test) {
    &[0, 1, 1]
} else {
    &[0, 400, 700]
};
/// The same after a step that leads to another app, which may take long to start.
const STARTING: &[u64] = if cfg!(test) {
    &[0, 1, 1, 1]
} else {
    &[0, 400, 700, 1000, 1500, 2000]
};
/// Times it scrolls to find something.
const PAGES: usize = 14;
/// Between two looks while it waits for something to load, in milliseconds.
const LOOK_AGAIN: u64 = 500;
/// Characters taken of all text of a page.
const PAGE_TEXT: usize = 12_000;

const SAME: &str = "the screen looks the same as before. If that is not what you expected, try \
another way: another item, scrolling, press back, or a direct command";
const STILL_SAME: &str = "after some seconds the screen is still the same as before";

/// A step that should change the screen, and how the screen was before it.
pub struct Hoped {
    before: u64,
    /// Its line in the log.
    line: usize,
    /// It leads to another app or page, so more time is given.
    far: bool,
    /// The app that should be in front now.
    app: Option<String>,
}

fn squeeze(name: &str) -> String {
    name.to_lowercase().replace(' ', "")
}

impl Hoped {
    /// What is hoped for from this command; nothing when it need not change the screen.
    pub fn of(command: &Command, screen: &Screen, line: usize) -> Option<Self> {
        let near = matches!(
            command,
            Command::Tap(_)
                | Command::Hold(_)
                | Command::Enter
                | Command::Scroll { .. }
                | Command::Swipe(_)
                | Command::SwipeAt(_)
                | Command::Key("back" | "home" | "recents" | "notifications" | "quick")
        );
        let kept = matches!(
            command,
            Command::Key(_) | Command::Enter | Command::Device(Device::Sweep)
        );
        let far = command.changes_a_lot() && !kept;
        (near || far).then(|| Self {
            before: signature(screen),
            line,
            far,
            app: match command {
                Command::Open(name) => Some(squeeze(name)),
                _ => None,
            },
        })
    }

    fn unchanged(&self, now: &Screen) -> bool {
        // An app that was in front already is no failure.
        let there = self.app.as_ref().is_some_and(|a| *a == squeeze(&now.app));
        !there && signature(now) == self.before
    }
}

/// Words that may point at what is on the phone right now.
const ON_PHONE: &str = "screen|this|here|these|open|tap|press|click|scroll|swipe|type|phone|\
notification|notifications|message|messages|chat|missed|unread|call|send|whatsapp|settings|\
camera|photo|second one|first one|next|back|again|is page|is screen|reply|video|song|music|alarm|calendar|\
isko|isme|yahan|kholo|dabao|bhejo|chalao|स्क्रीन|यह|इस|यहां|यहाँ|खोलो|दबाओ|भेजो|चलाओ";
/// Words a question or a piece of work begins with.
const ASKS_FIRST: &str = "what|what's|who|who's|when|where|where's|why|how|how's|which|is|are|\
was|were|does|did|do|can|could|should|will|explain|define|translate|calculate|tell|compare|\
summarise|summarize|write|make|build|create|code|develop|run|every|remember";
/// The same in Hindi, where they stand anywhere.
const ASKS: &str = "kya|kaun|kab|kahan|kyun|kaise|kitna|kitne|kitni|batao|banao|\
क्या|कौन|कब|कहां|कहाँ|क्यों|कैसे|कितना|कितने|कितनी|बताओ|बनाओ";

/// Whether the screen matters for a request. Questions and work in the app do without it,
/// which is faster and keeps what is on the screen on the phone. When in doubt it is needed;
/// the model can also ask for it with `look`.
pub fn needs_screen(request: &str) -> bool {
    let all = words(request);
    let asks = all
        .first()
        .is_some_and(|w| ASKS_FIRST.split('|').any(|a| a == w));
    !(asks || has(&all, ASKS)) || has(&all, ON_PHONE)
}

impl Task {
    fn nap(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    /// Reads the screen once it holds still, and longer when the last step should have led
    /// somewhere else and did not yet.
    pub fn read_screen(&mut self, pilot: &Pilot) -> Result<(), String> {
        let hoped = self.hoped.take();
        let far = hoped.as_ref().is_some_and(|h| h.far);
        let mut same = false;
        for (i, wait) in if far { STARTING } else { FILLING }.iter().enumerate() {
            self.nap(*wait);
            // Before the first step nothing moves, and somebody waits for the answer.
            if self.touched || i > 0 {
                let _ = pilot.hands.call("settle", json!({ "ms": SETTLE_MS }));
            }
            let v = pilot.hands.call("screen", json!({}))?;
            self.screen = serde_json::from_value::<Screen>(v).map_err(|e| e.to_string())?;
            same = hoped.as_ref().is_some_and(|h| h.unchanged(&self.screen));
            // An app that just opened is often still empty.
            let more = self.screen.items.len() < BARE || same && (far || i == 0);
            if !more || self.run.is_stopped() {
                break;
            }
        }
        if let (true, Some(hoped)) = (same, hoped) {
            if let Some(line) = self.log.get_mut(hoped.line) {
                let why = if hoped.far { STILL_SAME } else { SAME };
                line.push_str(&format!(", but {why}"));
            }
        }
        self.codes.extend(codes_on(&self.screen));
        self.dirty = false;
        Ok(())
    }

    /// Waits for something to load: as long as was asked for, or until the screen is another.
    pub fn wait(&mut self, pilot: &Pilot, ms: u64) {
        const NAP: u64 = 100;
        let before = signature(&self.screen);
        for i in 1..=ms / NAP {
            if self.run.is_stopped() || self.out_of_date(pilot) {
                break;
            }
            self.nap(NAP);
            if self.sees && (i * NAP).is_multiple_of(LOOK_AGAIN) {
                let now = pilot.hands.call("screen", json!({})).ok();
                let now = now.and_then(|v| serde_json::from_value::<Screen>(v).ok());
                if now.is_some_and(|s| s.items.len() >= BARE && signature(&s) != before) {
                    break;
                }
            }
        }
        self.dirty = true;
    }

    /// Scrolls down until the words are on the screen, or there is nothing further down.
    pub fn seek(&mut self, pilot: &Pilot, wanted: &str) -> Flow {
        let want = wanted.to_lowercase();
        let command = Command::Seek(wanted.to_string());
        let words = crate::pilot::command::label(&command, None);
        pilot.show(&self.run, State::Acting, &words);
        let mut before = None;
        let mut still = 0;
        for _ in 0..PAGES {
            if self.run.is_stopped() {
                return Flow::End(super::super::task::End::Stopped);
            }
            if self.out_of_date(pilot) {
                return Flow::EndReply;
            }
            if let Err(why) = self.read_screen(pilot) {
                return self.refused(pilot, &command, &why);
            }
            if is_vault(&self.screen) {
                return self.refused(pilot, &command, text::NO_VAULT);
            }
            let there = |t: &str| t.to_lowercase().contains(&want);
            if self.screen.items.iter().any(|i| there(&i.text)) {
                self.done_step(pilot, &command, "it is on the screen now");
                return Flow::EndReply;
            }
            let now = signature(&self.screen);
            // The same page twice can be a list that is still opening or moving.
            still = if before == Some(now) { still + 1 } else { 0 };
            if still == 2 {
                break;
            }
            if still == 1 {
                self.nap(400);
            }
            before = Some(now);
            let down = Command::Scroll {
                dir: Dir::Down,
                n: None,
            };
            let Some(data) = down.act((self.screen.w, self.screen.h), |_| 0) else {
                break;
            };
            self.touched = true;
            if let Err(why) = pilot.hands.call("act", data) {
                return self.refused(pilot, &command, &why);
            }
        }
        self.refused(pilot, &command, "it was not found down to the end")
    }

    /// Takes in all text of what is open, also what is further down where the app tells it.
    pub fn read_page(&mut self, pilot: &Pilot) -> Flow {
        let command = Command::App(App::ReadScreen);
        if let Err(why) = self.read_screen(pilot) {
            return self.refused(pilot, &command, &why);
        }
        if is_vault(&self.screen) {
            return self.refused(pilot, &command, text::NO_VAULT);
        }
        let read = pilot.hands.call("words", json!({ "max": PAGE_TEXT }));
        let page = match read {
            Ok(v) => v["text"].as_str().unwrap_or_default().to_string(),
            Err(why) => return self.refused(pilot, &command, &why),
        };
        let secret = page
            .lines()
            .filter(|l| names_a_secret(l) || l.to_lowercase().contains("code"));
        let found: Vec<String> = secret.flat_map(codes).map(str::to_string).collect();
        self.codes.extend(found);
        self.strange = true;
        self.sees = true;
        self.page = Some(page);
        self.done_step(pilot, &command, "its text is below next turn");
        Flow::EndReply
    }

    /// Takes in the notifications that are there. What is in them was written by others.
    pub fn read_inbox(&mut self, pilot: &Pilot) -> Flow {
        let command = Command::App(App::Inbox);
        let read = match pilot.hands.call("inbox", json!({})) {
            Ok(v) => v,
            Err(why) => return self.refused(pilot, &command, &why),
        };
        let all = read["list"].as_array().cloned().unwrap_or_default();
        self.notes.clear();
        let mut page = String::from("Notifications, the newest first:\n");
        for v in &all {
            let of = |key: &str| v[key].as_str().unwrap_or_default().to_string();
            let (app, title, mut words) = (of("app"), of("title"), of("text"));
            if is_vault_name(&app) || is_vault_name(&of("package")) {
                continue;
            }
            let low = format!("{title} {words}").to_lowercase();
            // One-time codes are nobody's business but the person's.
            if names_a_secret(&low)
                || ["otp", "code", "verification"]
                    .iter()
                    .any(|w| low.contains(w))
                    && codes(&words).next().is_some()
            {
                self.codes.extend(codes(&words).map(str::to_string));
                words = "[holds a code, which is not shown here]".into();
            }
            self.notes.push((of("key"), title.clone()));
            let can = if v["answers"] == true {
                ", can be answered"
            } else {
                ""
            };
            page.push_str(&format!(
                "{}. {app}{can} | {title} | {words}\n",
                self.notes.len()
            ));
        }
        if self.notes.is_empty() {
            page = "There are no notifications.".into();
        }
        self.strange = true;
        self.page = Some(page);
        self.done_step(pilot, &command, "they are below next turn");
        Flow::EndReply
    }

    /// Answers a notification that was read in this request.
    pub fn answer_note(
        &self,
        pilot: &Pilot,
        n: usize,
        who: &str,
        text: &str,
    ) -> Result<super::office::Told, String> {
        let note = n.checked_sub(1).and_then(|i| self.notes.get(i));
        let (key, title) =
            note.ok_or("there is no notification with this number; read them with inbox first")?;
        // The person was asked about this name, so it has to be the right one.
        if !title.to_lowercase().contains(&who.trim().to_lowercase()) || who.trim().is_empty() {
            return Err(format!("notification {n} is from {title}, not from {who}"));
        }
        pilot
            .hands
            .call("inbox_answer", json!({ "key": key, "text": text }))?;
        Ok(super::office::told("the answer was sent", ""))
    }

    /// A picture of the screen, when it was asked for or the screen says too little.
    pub fn picture(&mut self, pilot: &Pilot) -> Option<String> {
        const SHOT_SIDE: u32 = 1024;
        let wanted = std::mem::take(&mut self.look) || self.screen.items.len() < BARE;
        if !wanted || !self.sees || is_vault(&self.screen) {
            return None;
        }
        let model = pilot.model.name();
        if super::super::lock(&pilot.shared).blind.contains(&model) {
            return None;
        }
        let v = pilot.hands.call("shot", json!({ "max": SHOT_SIDE })).ok()?;
        v.get("image").and_then(Value::as_str).map(str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::needs_screen;

    #[test]
    fn a_plain_question_does_not_need_the_screen() {
        for s in [
            "what is the capital of Peru",
            "who won the match yesterday",
            "is gold cheaper than last week",
            "explain black holes",
            "make a website about cats",
            "make a to-do app",
            "every weekday at 8 read me the news",
            "run git status in the shop project",
            "gold ka rate kya hai aaj",
            "kaun hai India ka captain",
        ] {
            assert!(!needs_screen(s), "{s}");
        }
        for s in [
            "what is on my screen",
            "what is this",
            "summarise this page",
            "tap the second one",
            "find Ravi",
            "how many unread messages do I have",
            "is page ka matlab batao",
        ] {
            assert!(needs_screen(s), "{s}");
        }
    }
}
