//! Carries out one line: checks that it still fits the screen, asks the gate and does it.

use std::sync::Arc;

use serde_json::Value;

use super::side::screen::Hoped;
use super::task::{End, Task};
use super::{Answer, Pilot};
use crate::config::pilot_strings as text;
use crate::pilot::brain::screen::{same_item, same_window};
use crate::pilot::command::{label, parse_line, saved, Command, Line};
use crate::pilot::gate::{judge, Facts, Verdict};
use crate::pilot::live::{Question, State, Step};

/// What happens to the rest of the reply.
pub(super) enum Flow {
    Go,
    EndReply,
    End(End),
}

const NO_PICTURE: &str =
    "There is no picture this turn. Use a #number, or write look to get a picture.";
const STALE: &str = "The screen changed, so the item numbers are old. Look again.";
const NO_ITEM: &str = "There is no item #";
const NEWS: &str = "not done, because the person said something new: see to that first";

impl Task {
    pub(super) fn note(&mut self, what: &Command, result: &str) {
        self.log
            .push(format!("- {} -> {result}", label(what, Some(&self.screen))));
    }

    /// A step that was not done, with the reason.
    pub(super) fn refused(&mut self, pilot: &Pilot, command: &Command, why: &str) -> Flow {
        self.failed = true;
        self.note(command, why);
        // A slip of the model, which it puts right in its next reply. Nothing was done, and
        // the hint is written for the model, so the person does not get to see it.
        if why == NO_PICTURE || why == STALE || why.starts_with(NO_ITEM) {
            return Flow::EndReply;
        }
        // Words refused for being secret are not kept either.
        if why == text::NO_SECRET_FIELD || why == text::NO_SECRET_WORDS {
            self.private = true;
            self.steps.push((text::PRIVATE.into(), false));
        } else {
            self.steps.push((saved(command), false));
        }
        let step = Step {
            text: label(command, Some(&self.screen)),
            ok: Some(false),
            detail: why.to_string(),
        };
        pilot.update(&self.run, |l| l.steps.push(step));
        Flow::EndReply
    }

    /// The person pressed Cancel or said no.
    fn declined(&mut self, pilot: &Pilot, command: &Command, question: String) -> Flow {
        // The question may hold the message itself, which the history never keeps.
        let words = format!("{}: {}", text::NOT_DONE, saved(command));
        self.steps.push((words, false));
        let step = Step {
            text: question,
            ok: Some(false),
            detail: text::SAID_NO.into(),
        };
        pilot.update(&self.run, |l| l.steps.push(step));
        Flow::End(End::Declined)
    }

    /// Closes the longer answer that is being written.
    pub(super) fn wrote(&mut self, pilot: &Pilot) {
        let Some(block) = self.writing.take() else {
            return;
        };
        self.written = block.trim().to_string();
        let written = self.written.clone();
        pilot.update(&self.run, |l| l.written = written);
        self.log
            .push("- wrote the longer answer on the screen".into());
    }

    pub(super) fn line(&mut self, pilot: &Arc<Pilot>, line: &str) -> Flow {
        let parsed = parse_line(line);
        if let Some(block) = &mut self.writing {
            // Some models forget to write `end`.
            let over = matches!(&parsed, Line::Command(Command::Done(_) | Command::Fail(_)));
            if !over && line.trim() != "end" {
                block.push_str(line.trim_end());
                block.push('\n');
                let so_far = block.clone();
                pilot.update(&self.run, |l| l.written = so_far);
                return Flow::Go;
            }
            self.wrote(pilot);
            if !over {
                return Flow::Go;
            }
        }
        match parsed {
            Line::Skip => Flow::Go,
            Line::Unknown(what) => {
                let what: String = what.chars().take(80).collect();
                self.log.push(format!(
                    "- \"{what}\" is not a command; write only commands"
                ));
                Flow::Go
            }
            Line::Command(command) => {
                self.understood += 1;
                self.command(pilot, command)
            }
        }
    }

    /// A request that needed no model.
    pub(super) fn plain(&mut self, pilot: &Arc<Pilot>, command: &Command) -> End {
        if command.needs_service() {
            let state = pilot.hands.call("state", serde_json::json!({}));
            self.service = state.is_ok_and(|s| s["service"].as_bool() == Some(true));
        }
        match self.command(pilot, command.clone()) {
            Flow::End(end) => end,
            _ if self.failed => {
                let why = self.log.last().and_then(|l| l.split_once(" -> "));
                End::Failed(why.map_or_else(String::new, |(_, w)| w.to_string()))
            }
            // Heard by someone who may not be looking. Scrolling and the like is seen anyway,
            // and talking over music that just started would be a nuisance.
            _ => End::Done(match command {
                Command::Open(_)
                | Command::Torch(_)
                | Command::Camera(_)
                | Command::Timer { .. }
                | Command::Alarm { .. } => label(command, None),
                Command::App(_) => self.answer.take().unwrap_or_default(),
                _ => String::new(),
            }),
        }
    }

    fn command(&mut self, pilot: &Arc<Pilot>, command: Command) -> Flow {
        pilot.hold(&self.run);
        if self.run.is_stopped() {
            return Flow::End(End::Stopped);
        }
        let closing = matches!(command, Command::Done(_) | Command::Fail(_));
        if self.last && !closing {
            return Flow::Go;
        }
        // Written in one go with a search, so without knowing what it finds.
        if self.asked_now && (closing || command.touches_screen() || command.changes_a_lot()) {
            self.log
                .push("- the rest was ignored: first see what the search finds".into());
            return Flow::EndReply;
        }
        match command {
            Command::Say(words) => {
                if let Some(flow) = self.going_round(&Command::Say(words.clone())) {
                    return flow;
                }
                pilot.show(&self.run, State::Speaking, &words);
                pilot.say(&self.run, &words, self.choices.speak);
                self.log.push(format!("- said: {words}"));
                self.told.push(words);
                Flow::Go
            }
            Command::Note(words) => {
                self.log.push(format!("- note: {words}"));
                Flow::Go
            }
            // Something just failed, so the model cannot know that all is well.
            Command::Done(_) if self.failed => {
                self.log
                    .push("- done was ignored: something did not work".into());
                Flow::EndReply
            }
            Command::Done(_) if self.not_sent(pilot) => {
                if self.doubted {
                    return Flow::End(End::Done(text::NOT_SENT.into()));
                }
                self.doubted = true;
                self.log.push(
                    "- done was ignored: the message is still in the box, so it is NOT sent. \
                     Press the Send button by its #number"
                        .into(),
                );
                Flow::EndReply
            }
            // New words of the person were seen to while a search still goes on.
            Command::Done(words) if !self.looks.is_empty() && !self.last => {
                pilot.say(&self.run, &words, self.choices.speak);
                self.log.push(format!("- answered: {words}"));
                self.told.push(words);
                Flow::EndReply
            }
            Command::Done(words) => Flow::End(End::Done(words)),
            Command::Fail(words) => Flow::End(End::Failed(words)),
            Command::Look | Command::Seek(_) if self.beside => Flow::End(End::After),
            Command::Look | Command::Seek(_) if !self.service => {
                Flow::End(End::Failed(text::NO_SERVICE.into()))
            }
            Command::Look => {
                // The first time the words of the screen come; a picture the next time.
                self.look = self.sees;
                self.sees = true;
                self.log.push("- looked at the screen".into());
                Flow::EndReply
            }
            Command::Seek(wanted) => {
                self.sees = true;
                self.seek(pilot, &wanted)
            }
            Command::Write(words) => {
                self.writing = Some(words.clone());
                // Given whole in one line.
                if !words.is_empty() {
                    self.wrote(pilot);
                }
                Flow::Go
            }
            Command::Wait(ms) => {
                self.wait(pilot, ms);
                Flow::Go
            }
            // Only the task at hand can wait for an answer; this one ends with its question.
            Command::Ask { question, .. } if self.beside => Flow::End(End::Done(question)),
            Command::Ask { question, options } => {
                let asked = Question {
                    text: question.clone(),
                    options,
                    ..Question::default()
                };
                match pilot.ask_person(&self.run, asked, self.choices.speak) {
                    Answer::Words(answer) => {
                        self.log.push(format!("- asked: {question}"));
                        self.hear(answer);
                        Flow::EndReply
                    }
                    Answer::Stopped => Flow::End(End::Stopped),
                    Answer::Yes | Answer::No => Flow::End(End::Declined),
                }
            }
            other => self.on_phone(pilot, other),
        }
    }

    /// The command for the screen as it is now; `None` when what it meant is gone.
    fn fitted(&mut self, pilot: &Pilot, command: &Command) -> Result<Command, String> {
        if command.points() && !self.pictured {
            return Err(NO_PICTURE.into());
        }
        let pointed = command.number().is_some() || command.points();
        if pointed && !self.sees {
            self.sees = true;
            return Err(STALE.into());
        }
        if pointed && self.moved {
            return Err(STALE.into());
        }
        if command.touches_screen() && self.dirty {
            self.read_screen(pilot)?;
        }
        if pointed && !self.seen.package.is_empty() && !same_window(&self.seen, &self.screen) {
            return Err(STALE.into());
        }
        let Some(n) = command.number() else {
            return Ok(command.placed((self.screen.w, self.screen.h)));
        };
        let old = self.seen.items.iter().find(|i| i.n == n);
        let old = old.ok_or_else(|| format!("{NO_ITEM}{n}"))?;
        let now = same_item(old, &self.screen).ok_or(STALE)?;
        Ok(command.renumbered(now))
    }

    fn judged(&self, command: &Command) -> Verdict {
        judge(
            command,
            &Facts {
                screen: &self.screen,
                said: &self.said.join("\n"),
                confirm_send: self.choices.confirm_send,
                draft: &self.draft,
                codes: &self.codes,
                strange: self.strange,
                known: &self.known,
                personal: &self.personal(),
            },
        )
    }

    /// Everything that is judged first: steps on the phone and work in the app.
    fn on_phone(&mut self, pilot: &Arc<Pilot>, wanted: Command) -> Flow {
        if self.beside && wanted.needs_the_phone() {
            return Flow::End(End::After);
        }
        if !self.service && wanted.needs_service() {
            return Flow::End(End::Failed(text::NO_SERVICE.into()));
        }
        let mut command = match self.fitted(pilot, &wanted) {
            Ok(c) => c,
            Err(why) => return self.refused(pilot, &wanted, &why),
        };
        if let Some(flow) = self.going_round(&command) {
            return flow;
        }
        // Some models write it again instead of saying that it is done.
        if command.leaves().is_some_and(|l| self.made.contains(&l)) {
            self.note(
                &command,
                "it is there already, so nothing was done; write done",
            );
            return Flow::Go;
        }
        if let Some(by_button) = self.takes_picture(&command) {
            // Models like to press the button and write `shutter` too, which makes two.
            if self.snapped.is_some_and(|before| before != by_button) {
                self.note(&command, "left out, the picture is taken already");
                return Flow::Go;
            }
            self.snapped = Some(by_button);
        }
        match self.judged(&command) {
            Verdict::Go => {}
            Verdict::No(why) => return self.refused(pilot, &command, &why),
            // Its question has to wait until the person is asked nothing else.
            Verdict::Ask(_) if self.beside => return Flow::End(End::After),
            Verdict::Ask(question) => {
                if self.denied.contains(&question) {
                    return self.refused(pilot, &command, "The person already said no");
                }
                let asked = Question {
                    text: question.clone(),
                    confirm: true,
                    ..Question::default()
                };
                match pilot.ask_person(&self.run, asked, self.choices.speak) {
                    Answer::Yes => {}
                    Answer::Stopped => return Flow::End(End::Stopped),
                    // Cancel ends it: nobody wants to be asked the same in other words.
                    Answer::No => return self.declined(pilot, &command, question),
                    // They want it another way, and will be asked about that anew.
                    Answer::Words(words) => {
                        self.note(&command, "not done, the person said something else instead");
                        self.hear(words);
                        return Flow::EndReply;
                    }
                }
                // The screen may have moved on while the person thought about it, and a
                // yes counts only for what was asked.
                if command.touches_screen() {
                    self.dirty = true;
                    command = match self.fitted(pilot, &wanted) {
                        Ok(c) => c,
                        Err(why) => return self.refused(pilot, &wanted, &why),
                    };
                    match self.judged(&command) {
                        Verdict::Go => {}
                        Verdict::Ask(again) if again == question => {}
                        Verdict::Ask(_) => return self.refused(pilot, &command, STALE),
                        Verdict::No(why) => return self.refused(pilot, &command, &why),
                    }
                }
            }
        }
        if self.run.is_stopped() {
            return Flow::End(End::Stopped);
        }
        // What was just said may be about this very step.
        if self.out_of_date(pilot) {
            self.note(&command, NEWS);
            return Flow::EndReply;
        }
        match &command {
            Command::App(app) => self.app(pilot, app),
            _ => self.perform(pilot, &command),
        }
    }

    fn perform(&mut self, pilot: &Arc<Pilot>, command: &Command) -> Flow {
        let size = (self.screen.w, self.screen.h);
        // Asked per date, because summer time may differ on the day of an event.
        let Some(data) = command.act(size, crate::platform::utc_offset_secs) else {
            return Flow::Go;
        };
        let words = label(command, Some(&self.screen));
        let step = Step {
            text: words.clone(),
            ..Step::default()
        };
        pilot.update(&self.run, |l| l.steps.push(step));
        pilot.show(&self.run, State::Acting, &words);
        // Stop may have come while the pill was updated.
        if self.run.is_stopped() {
            return Flow::End(End::Stopped);
        }
        if command.is_heard() {
            pilot.rest_ears();
        }
        let result = pilot.hands.call("act", data);
        let ok = result.is_ok();
        if ok {
            pilot.did(command);
        }
        let detail = match &result {
            Ok(v) => v.get("note").and_then(Value::as_str).unwrap_or("done"),
            Err(why) if why == "stale" => STALE,
            Err(why) => why,
        };
        self.note(command, detail);
        self.steps.push((saved(command), ok));
        pilot.update(&self.run, |l| {
            if let Some(step) = l.steps.last_mut() {
                step.ok = Some(ok);
                step.detail = match detail {
                    STALE => text::SCREEN_CHANGED.into(),
                    _ => detail.to_string(),
                };
            }
        });
        self.dirty = true;
        self.touched = true;
        if !ok {
            self.failed = true;
            return Flow::EndReply;
        }
        self.hoped = Hoped::of(command, &self.screen, self.log.len().saturating_sub(1));
        self.remember(command);
        self.made.extend(command.leaves());
        if command.changes_a_lot() {
            // Whatever was written for later was written without seeing where this led.
            self.moved = true;
            self.sees = self.service;
            return Flow::EndReply;
        }
        Flow::Go
    }
}
