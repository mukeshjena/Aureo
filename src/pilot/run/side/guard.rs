//! Small checks around a step: that it is not done again and again, that a picture is taken
//! once, and whether a message really went.

use super::super::act::Flow;
use super::super::task::{End, Task};
use super::super::Pilot;
use crate::config::pilot_strings as text;
use crate::pilot::brain::screen::signature;
use crate::pilot::command::Command;
use crate::pilot::gate::{unsent, Draft};

/// Times one action may be done on one screen.
const SAME: u32 = 3;

impl Task {
    /// A message this request wrote still waits in its box, and nobody said no to it.
    pub fn not_sent(&mut self, pilot: &Pilot) -> bool {
        if self.draft.text.is_empty() || !self.denied.is_empty() {
            return false;
        }
        if self.dirty && self.read_screen(pilot).is_err() {
            return false;
        }
        unsent(&self.screen, &self.draft)
    }

    /// Whether this takes a picture: with the camera's button (true) or by `shutter` (false).
    pub fn takes_picture(&self, command: &Command) -> Option<bool> {
        if *command == Command::Shutter {
            return Some(false);
        }
        let Command::Tap(_) = command else {
            return None;
        };
        let item = self
            .screen
            .items
            .iter()
            .find(|i| Some(i.n) == command.number())?;
        let label = item.text.to_lowercase();
        [
            "take picture",
            "take photo",
            "take a p",
            "shutter",
            "capture",
        ]
        .iter()
        .any(|w| label.contains(w))
        .then_some(true)
    }

    /// Stops an action that keeps being done on a screen that does not change.
    pub fn going_round(&mut self, command: &Command) -> Option<Flow> {
        let key = (command.clone(), signature(&self.screen));
        let times = self.counts.entry(key).or_insert(0);
        *times += 1;
        if *times < SAME {
            return None;
        }
        if self.warned {
            return Some(Flow::End(End::Failed(text::GOING_ROUND.into())));
        }
        self.warned = true;
        self.note(command, "done too often on this screen; try another way");
        Some(Flow::EndReply)
    }

    /// Keeps who is written to and what, for the question before it is sent. The name holds
    /// only while nothing else was touched: after that another chat may be open.
    pub fn remember(&mut self, command: &Command) {
        match command {
            Command::Sms { who, text } | Command::Whatsapp { who, text } => {
                let app = match command {
                    Command::Sms { .. } => "SMS",
                    _ => "WhatsApp",
                };
                self.draft = Draft {
                    who: who.clone(),
                    text: text.clone(),
                    app: app.into(),
                };
            }
            Command::Call(who) => self.draft.who.clone_from(who),
            Command::Type { text, .. } => self.draft.text.clone_from(text),
            Command::Scroll { .. } => {}
            _ => self.draft.who.clear(),
        }
    }
}
