//! A question to the person, and their answer as the result.

use super::super::Session;
use super::Done;
use crate::agent::protocol::ask::Question;
use crate::agent::protocol::Action;
use crate::agent::run::Answer;
use crate::config::code_strings as text;

impl Session<'_> {
    pub(super) async fn question(&self, action: &Action, question: &Question) -> Done {
        let asked = &question.question;
        let (answer, told) = match self.run.inquire(question.clone()).await {
            Answer::Said(words) => {
                let told = format!("The person answered: {words}");
                (words, told)
            }
            Answer::Skipped => (
                text::ASK_SKIP.to_string(),
                "The person skipped the question. Decide yourself, and say what you chose."
                    .to_string(),
            ),
            Answer::Stopped => {
                let note = format!("the person stopped it: {asked}");
                return Done::new(
                    action,
                    false,
                    note,
                    "No answer: the work was stopped.".into(),
                );
            }
        };
        // The note is all that is left of it once old results are shortened.
        let note = format!("asked \"{asked}\", answered \"{answer}\"");
        let mut done = Done::new(action, true, note, told);
        done.about = answer;
        done
    }
}

impl Done {
    /// A change left out because it came with a question, before the answer was known.
    pub fn too_early(action: &Action) -> Self {
        let note = format!("skipped: {} {}", action.op(), action.target());
        let why = "Not done: you wrote it before knowing the answer. Send it again, as the answer \
requires.";
        Self::new(action, false, note, why.into())
    }
}
