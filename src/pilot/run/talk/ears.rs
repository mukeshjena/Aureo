//! The microphone and the voice in turn: listening goes on while a task runs, never over a
//! song or its own voice, and what was cut off can be said to its end.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::{lock, Pilot, Shared};

/// Rounds of listening without a word before the conversation is over.
const QUIET: u8 = 3;
/// The recogniser ends every round before this, so a longer one was never reported.
const LONGEST: Duration = Duration::from_secs(40);
/// A round that ends sooner did not work at all; after some of these it is left.
const SHORT: Duration = Duration::from_millis(700);
const SHORTS: u8 = 4;
/// A song or a call that was just begun takes a moment before it can be heard.
const REST: Duration = Duration::from_secs(8);
/// About how long one spoken character takes.
pub(in crate::pilot::run) const PER_LETTER: Duration = Duration::from_millis(65);
/// Something cut off is still worth saying this long.
const FRESH: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Mic {
    /// The person chose to go on talking, so it stays open while a task runs.
    pub open: bool,
    /// It is left closed: refused, broken, or the person has said all.
    pub shut: bool,
    /// A sound cut the voice off, and no words came yet.
    pub startled: bool,
    /// That was only a noise, so it is not cut off again before someone really speaks.
    jumpy: bool,
    since: Option<Instant>,
    shorts: u8,
    rest: Option<Instant>,
}

impl Mic {
    pub fn began(&mut self) {
        self.since = Some(Instant::now());
    }

    /// A round is over; `heard` when it brought words.
    pub fn ended(&mut self, heard: bool) {
        let short = self.since.take().is_some_and(|at| at.elapsed() < SHORT);
        if heard {
            (self.startled, self.jumpy) = (false, false);
        }
        self.shorts = if short && !heard { self.shorts + 1 } else { 0 };
        self.shut |= self.shorts >= SHORTS;
    }

    pub fn closed(&mut self) {
        self.since = None;
    }

    /// The person speaks or types of their own accord, so it is tried afresh.
    pub fn afresh(&mut self) {
        (self.shut, self.shorts, self.rest) = (false, 0, None);
    }

    /// The person may cut in by speaking.
    pub fn may_cut(&self) -> bool {
        self.open && !self.shut && !self.jumpy
    }

    fn listens(&self) -> bool {
        self.since.is_some_and(|at| at.elapsed() < LONGEST)
    }

    fn rests(&self) -> bool {
        self.rest.is_some_and(|until| Instant::now() < until)
    }
}

/// What was not said yet of these words after so long, from the sentence it was in.
fn left(words: &str, spoken: Duration) -> &str {
    let letters = (spoken.as_millis() / PER_LETTER.as_millis()) as usize;
    let mut from = 0;
    let mut ends = false;
    for (count, (at, c)) in words.char_indices().enumerate() {
        if count > letters {
            break;
        }
        if ends && c.is_whitespace() {
            from = at;
        }
        ends = matches!(c, '.' | '!' | '?' | '\u{964}' | '\n');
    }
    words[from..].trim()
}

impl Shared {
    /// The voice falls silent now; what it was saying is kept. `true` when it was speaking.
    pub fn cut_off(&mut self) -> bool {
        let speaking = std::mem::take(&mut self.speaking) > 0;
        (self.quiet_at, self.said_by) = (None, None);
        if let Some((words, from)) = self.saying.take().filter(|_| speaking) {
            let spoken = Instant::now().saturating_duration_since(from);
            self.unsaid = Some((left(&words, spoken).to_string(), Instant::now()));
        }
        speaking
    }

    /// The rest of what was cut off a moment ago.
    pub fn take_unsaid(&mut self) -> Option<String> {
        let (words, at) = self.unsaid.take()?;
        (at.elapsed() < FRESH && !words.is_empty()).then_some(words)
    }
}

impl Pilot {
    /// The person says or types something, so it stops talking.
    pub(in crate::pilot) fn cut_in(&self) {
        let _voice = lock(&self.voice);
        if lock(&self.shared).cut_off() {
            let _ = self.hands.call("hush", json!({ "only": "voice" }));
        }
    }

    /// Only a noise cut the voice off, so it says the rest. `true` when it does.
    pub(in crate::pilot::run) fn was_nothing(&self) -> bool {
        let rest = {
            let mut s = lock(&self.shared);
            if !std::mem::take(&mut s.mic.startled) {
                return false;
            }
            s.mic.jumpy = true;
            s.take_unsaid()
        };
        let Some(rest) = rest else {
            return false;
        };
        self.speak(&rest);
        // A question that was asked meanwhile, or the end of the task, is listened for.
        if lock(&self.shared).run.is_none() {
            self.keep_listening();
        }
        true
    }

    /// Closes the microphone before something is to be heard on the phone.
    pub(in crate::pilot::run) fn rest_ears(&self) {
        let _voice = lock(&self.voice);
        let listened = {
            let mut s = lock(&self.shared);
            s.mic.rest = Some(Instant::now() + REST);
            s.mic.since.take().is_some()
        };
        if listened {
            let _ = self.hands.call("hush", json!({ "only": "ears" }));
        }
    }

    /// Opens the microphone again while a task runs, for someone who wants to go on talking.
    pub(in crate::pilot::run) fn keep_ears(&self) {
        {
            let s = lock(&self.shared);
            let due = s.run.is_some() && s.speaking == 0 && s.listen_by.is_none();
            let mic = &s.mic;
            if !due || !mic.open || mic.shut || mic.listens() || mic.rests() {
                return;
            }
        }
        // Not over a song, in a call or a meeting, nor through a dark screen.
        let phone = self.hands.call("state", json!({})).unwrap_or(Value::Null);
        if ["sound", "hush", "locked"]
            .iter()
            .any(|k| phone[*k].as_bool() == Some(true))
        {
            return;
        }
        let _voice = lock(&self.voice);
        {
            let mut s = lock(&self.shared);
            if s.run.is_none() || s.speaking > 0 {
                return;
            }
            s.mic.began();
        }
        // The pill goes on showing the task.
        let _ = self
            .hands
            .call("listen", json!({ "soft": true, "beside": true }));
    }

    /// Nothing was heard. `true` when the conversation goes on and it listens once more.
    pub(in crate::pilot::run) fn listens_on(&self) -> bool {
        let mut s = lock(&self.shared);
        if s.pending.is_some() || s.open.is_some() {
            return false;
        }
        match s.patience {
            Some(left) if left > 0 => {
                s.patience = Some(left - 1);
                s.listen_by = Some(Instant::now());
                true
            }
            _ => {
                s.patience = None;
                false
            }
        }
    }

    /// The conversation goes on after an answer: it listens again, for a while.
    pub(in crate::pilot::run) fn keep_listening(&self) {
        lock(&self.shared).patience = Some(QUIET);
        self.listen_soon();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_on_from_the_sentence_it_was_in() {
        let words = "One two three. Four five six! Seven.";
        let after = |letters: u32| left(words, PER_LETTER * letters);
        assert_eq!(after(0), words);
        assert_eq!(after(13), words);
        assert_eq!(after(16), "Four five six! Seven.");
        assert_eq!(after(500), "Seven.");
        assert_eq!(left("यह एक है। वह दो", PER_LETTER * 30), "वह दो");
    }

    #[test]
    fn a_microphone_that_does_not_work_is_left() {
        let mut mic = Mic::default();
        for _ in 0..SHORTS {
            assert!(!mic.shut);
            mic.began();
            mic.ended(false);
        }
        assert!(mic.shut);
        mic.afresh();
        mic.began();
        mic.ended(true);
        assert!(!mic.shut && !mic.listens());
    }
}
