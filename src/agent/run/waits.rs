//! Where a run stops for something only the person or the screen can give.

use std::time::Duration;

use tokio::sync::oneshot;

use super::{lock, stamp, Approval, Asked, Decision, Run, Trial, Verdict};
use crate::agent::protocol::ask::Question;
use crate::config::code_strings as text;

/// A screen that has not looked for this long is not there.
const AWAY: Duration = Duration::from_secs(2);
/// Longest one page is tried.
const TRY_LIMIT: Duration = Duration::from_secs(25);

/// How a question was answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Said(String),
    /// The person leaves the choice to the model.
    Skipped,
    Stopped,
}

impl Run {
    /// Tells a person who is elsewhere that the work waits for them.
    fn call(&self, title: &str, words: &str) {
        crate::platform::notify_done(title, words, &self.go);
        // The running notice says it too, for someone who leaves while it is open.
        crate::platform::reply_retitled(title, &self.go);
    }

    /// The running notice says again that the agent works.
    pub fn goes_on(&self) {
        crate::platform::reply_retitled(text::RUNNING_TITLE, &self.go);
    }

    /// Shows a change and waits for the decision. Stopping counts as rejecting.
    pub async fn ask(&self, approval: Approval) -> Decision {
        let (tx, rx) = oneshot::channel();
        *lock(&self.answer) = Some(tx);
        let what = approval.path.clone();
        self.update(|l| l.pending = Some(approval));
        self.call(text::NOTIFY_APPROVAL, &what);
        let decision = tokio::select! {
            d = rx => d.unwrap_or(Decision::Reject),
            () = self.stop_requested() => Decision::Reject,
        };
        self.update(|l| l.pending = None);
        self.goes_on();
        decision
    }

    /// Puts a question to the person and waits.
    pub async fn inquire(&self, question: Question) -> Answer {
        if self.is_stopped() {
            return Answer::Stopped;
        }
        let (tx, rx) = oneshot::channel();
        let words = question.question.clone();
        // Both at once, so a message that arrives now either answers it or waits its turn.
        self.update(|l| {
            *lock(&self.reply) = Some(tx);
            l.question = Some(Asked {
                number: stamp(),
                question,
            });
        });
        self.call(text::NOTIFY_QUESTION, &words);
        let answer = tokio::select! {
            said = rx => match said {
                Ok(Some(words)) => Answer::Said(words),
                Ok(None) => Answer::Skipped,
                Err(_) => Answer::Stopped,
            },
            () = self.stop_requested() => Answer::Stopped,
        };
        self.update(|l| {
            lock(&self.reply).take();
            l.question = None;
        });
        self.goes_on();
        answer
    }

    /// Has the screen try a page. `None` when no screen shows the conversation, or it was
    /// stopped.
    pub async fn try_page(&self, page: &str) -> Option<Verdict> {
        if lock(&self.seen).is_none_or(|t| t.elapsed() > AWAY) {
            return None;
        }
        let (tx, rx) = oneshot::channel();
        *lock(&self.verdict) = Some(tx);
        self.update(|l| {
            l.status = text::TESTING.to_string();
            l.trial = Some(Trial {
                page: page.to_string(),
                number: stamp(),
            });
        });
        let verdict = tokio::select! {
            v = rx => v.ok(),
            () = tokio::time::sleep(TRY_LIMIT) => None,
            () = self.stop_requested() => None,
        };
        self.update(|l| l.trial = None);
        verdict
    }
}
