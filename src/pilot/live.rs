//! What the screen shows about Pilot, and its settings.

use crate::failover::crew;
use crate::pilot::command::instant::bare;
use crate::pilot::desk::How;
use crate::state::Ctx;
use crate::storage::repos::code::Place;
use crate::storage::repos::settings;

/// The model Pilot uses; without one, the first in the list.
pub const KEY_MODEL: &str = "pilot.model";
/// Answers are spoken (on unless switched off).
pub const KEY_SPEAK: &str = "pilot.speak";
/// Listens while a task runs and after it, for a conversation (off unless switched on).
pub const KEY_FOLLOW_UP: &str = "pilot.follow_up";
/// Asks before every call and message (on unless switched off).
pub const KEY_CONFIRM_SEND: &str = "pilot.confirm_send";

/// The model picked for Pilot.
pub fn picked(ctx: &Ctx) -> Option<String> {
    let own = settings::get(&ctx.db, &ctx.owner_id, KEY_MODEL);
    own.ok().flatten().filter(|id| !id.is_empty())
}

/// The one that answers: the picked one, or the one that stepped in for it.
pub fn in_use(ctx: &Ctx) -> Option<String> {
    let picked = picked(ctx);
    crew::answering(crew::PILOT, picked.as_deref()).or(picked)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    Listening,
    Thinking,
    Acting,
    Speaking,
    Asking,
    Done,
    Failed,
    /// The person said no.
    Cancelled,
}

impl State {
    /// The word the pill knows it by.
    pub fn word(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Listening => "listening",
            Self::Thinking => "thinking",
            Self::Acting => "acting",
            Self::Speaking => "speaking",
            Self::Asking => "asking",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

/// One thing done.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Step {
    pub text: String,
    /// `None` while it is being done.
    pub ok: Option<bool>,
    /// What the phone said about it.
    pub detail: String,
}

/// A question waiting for the person.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Question {
    pub text: String,
    pub options: Vec<String>,
    /// Yes or no, as opposed to an answer in words.
    pub confirm: bool,
    /// Only whether to open what is ready, so the buttons say that.
    pub offer: bool,
}

/// Something said, in the order it was said.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    /// The person said it.
    pub mine: bool,
    pub text: String,
    /// Steps of the task that stand before it.
    pub after: usize,
    /// The longer answer that belongs to it, in Markdown, and the pages it comes from.
    pub written: String,
    pub sources: Vec<(String, String)>,
}

/// A task from earlier in the conversation, with all that was said around it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Round {
    pub lines: Vec<Line>,
    pub steps: Vec<Step>,
}

/// Something wanted that waits for the end of the task.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wish {
    pub id: u64,
    pub words: String,
}

/// How a piece of work in the background stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Working,
    /// A question of its is open.
    Waits,
    Ended(How),
}

/// Work in the background, as a row on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    pub at: Place,
    /// The project it is done in, or what is made.
    pub name: String,
    pub phase: Phase,
    /// What it does right now.
    pub doing: String,
    /// Unix times.
    pub since: i64,
    pub ended: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Live {
    pub running: bool,
    pub state: State,
    pub request: String,
    /// What is being heard, or was heard last.
    pub heard: String,
    pub steps: Vec<Step>,
    pub question: Option<Question>,
    /// The newest thing said to the person.
    pub reply: String,
    /// The longer answer, in Markdown.
    pub written: String,
    /// The pages the answer comes from, as (title, address).
    pub sources: Vec<(String, String)>,
    /// The conversation about this task, and the tasks before it.
    pub lines: Vec<Line>,
    pub rounds: Vec<Round>,
    /// When the conversation began, as Unix time.
    pub began: i64,
    /// What comes after this task.
    pub queue: Vec<Wish>,
    /// The microphone is on.
    pub ears: bool,
    /// Newest first.
    pub works: Vec<Work>,
    /// Changes whenever anything here does.
    pub stamp: u64,
}

impl Live {
    /// Adds what was said to the conversation.
    pub fn add(&mut self, mine: bool, text: &str) {
        self.lines.push(Line {
            mine,
            text: text.trim().to_string(),
            after: self.steps.len(),
            ..Line::default()
        });
    }
}

/// The person's choices, read at the start of a request.
#[derive(Debug, Clone, Copy)]
pub struct Choices {
    pub speak: bool,
    pub follow_up: bool,
    pub confirm_send: bool,
}

impl Choices {
    pub fn load(ctx: &Ctx) -> Self {
        let on = |key, default| settings::get_bool(&ctx.db, &ctx.owner_id, key, default);
        Self {
            speak: on(KEY_SPEAK, true),
            follow_up: on(KEY_FOLLOW_UP, false),
            confirm_send: on(KEY_CONFIRM_SEND, true),
        }
    }
}

const YES: &str = "yes|yeah|yep|yes please|sure|ok|okay|allow|do it|yes do it|go ahead|send it|\
yes send it|haan|han|haa|ha|haan ji|ji haan|haan kar do|theek hai|thik hai|kar do|bhej do|\
haan bhej do|हां|हाँ|जी हां|जी हाँ|ठीक है|भेज दो|कर दो|हां भेज दो|हाँ भेज दो";
const NO: &str = "no|nope|no thanks|don't|do not|don't send|do not send|don't do it|never mind|\
nahi|nahin|na|nahi nahi|mat karo|mat bhejo|rehne do|नहीं|ना|मत करो|मत भेजो";

/// A spoken or typed yes or no, only when it is plainly one.
pub fn yes_or_no(words: &str) -> Option<bool> {
    let s = bare(words);
    if YES.split('|').any(|w| w == s) {
        Some(true)
    } else if NO.split('|').any(|w| w == s) {
        Some(false)
    } else {
        None
    }
}

/// Everything of this kind from now on, said to work in the background. The work's own mode
/// decides what that means, as with its button.
pub fn is_allow_all(words: &str) -> bool {
    const ALL: &str = "allow all|allow everything|always allow|yes to all|yes allow all|\
sab allow karo|sab allow kar do|sab kar do|sab karne do|सब करने दो|सब कर दो|सब अलाउ करो";
    let s = bare(words);
    ALL.split('|').any(|w| w == s)
}

#[cfg(test)]
mod tests {
    use super::{is_allow_all, yes_or_no};

    #[test]
    fn only_clear_answers_count() {
        for s in ["Yes.", "haan", "हाँ", "ok", "go ahead", "please send it"] {
            assert_eq!(yes_or_no(s), Some(true), "{s}");
        }
        for s in ["No!", "nahi", "नहीं", "don't send"] {
            assert_eq!(yes_or_no(s), Some(false), "{s}");
        }
        for s in ["yes but change it", "not sure", "what", "no idea yet", ""] {
            assert_eq!(yes_or_no(s), None, "{s}");
        }
        assert!(is_allow_all("Allow all.") && !is_allow_all("allow"));
    }
}
