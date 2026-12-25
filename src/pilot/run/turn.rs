//! One reply of the model, carried out line by line while it is still being written.

use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::time::Duration;

use super::act::Flow;
use super::task::{End, Task};
use super::{lock, Pilot};
use crate::config::pilot_strings as text;
use crate::pilot::brain::feed::Feed;
use crate::pilot::brain::{News, Request, Stop};
use crate::pilot::live::State;
use crate::pilot::tongue::strings as said;

/// After this long without a word the person hears that it is being done.
const ACK: Duration = Duration::from_millis(if cfg!(test) { 500 } else { 2_300 });

/// The reply as it is being carried out.
#[derive(Default)]
struct Reading {
    feed: Feed,
    /// Nothing more of this reply is carried out.
    over: bool,
    end: Option<End>,
}

impl Reading {
    fn take(&mut self, task: &mut Task, pilot: &Arc<Pilot>, reply: &str) {
        let lines = match self.feed.push(reply) {
            Ok(lines) => lines,
            // The request was made again. What was done must not be done twice, so once
            // something was, the new reply is left and the next turn sees where things are.
            Err(_) => {
                self.over |= task.understood > 0;
                self.feed.push(reply).unwrap_or_default()
            }
        };
        for line in lines {
            if task.run.is_stopped() {
                self.end = Some(End::Stopped);
                self.over = true;
            }
            // The rest was written before the person said what they said now.
            self.over |= self.end.is_none() && task.out_of_date(pilot);
            if self.over {
                return;
            }
            match task.line(pilot, &line) {
                Flow::Go => {}
                Flow::EndReply => self.over = true,
                Flow::End(end) => {
                    self.end = Some(end);
                    self.over = true;
                }
            }
        }
    }
}

impl Pilot {
    /// What ends the reply that is asked for now: Stop, or new words of the person.
    fn new_turn(&self, task: &Task) -> Arc<Stop> {
        if task.beside {
            return task.run.clone();
        }
        let turn = Arc::new(Stop::default());
        let mut s = lock(&self.shared);
        // Said while the screen was being read.
        if task.run.is_stopped() || !task.last && (!s.inbox.is_empty() || !s.first.is_empty()) {
            turn.stop();
        }
        s.turn = Some(turn.clone());
        turn
    }
}

impl Task {
    /// The person said something this task does not know yet.
    pub(super) fn out_of_date(&self, pilot: &Pilot) -> bool {
        !self.beside && !self.last && pilot.has_news()
    }

    /// A few words when it takes a while until something can be heard or seen.
    fn soothe(&mut self, pilot: &Pilot) {
        self.hinted = true;
        if self.choices.speak && !self.beside {
            let words = if self.sees {
                said::ON_IT
            } else {
                said::CHECKING
            };
            pilot.murmur(&self.run, self.tongue.pick(words));
        }
    }

    /// Asks the model and does what it writes. `Ok(Some)` when the request is finished.
    pub(super) fn reply(
        &mut self,
        pilot: &Arc<Pilot>,
        request: &Request,
    ) -> Result<Option<End>, String> {
        (self.moved, self.failed, self.understood) = (false, false, 0);
        self.writing = None;
        self.snapped = None;
        self.cut = false;
        let run = self.run.clone();
        let turn = pilot.new_turn(self);
        let mut reading = Reading::default();
        let result = std::thread::scope(|scope| {
            let (tx, rx) = channel::<News>();
            let (model, stop) = (pilot.model.clone(), turn.clone());
            let asking = scope.spawn(move || {
                model.reply(request, &stop, &mut |news| {
                    let _ = tx.send(news);
                })
            });
            // Ends when the model is done and its sender is gone.
            loop {
                let quiet = !self.hinted && self.told.is_empty() && self.steps.is_empty();
                let news = if quiet && !self.last {
                    let left = ACK.saturating_sub(self.began.elapsed());
                    match rx.recv_timeout(left) {
                        Err(RecvTimeoutError::Timeout) => {
                            self.soothe(pilot);
                            continue;
                        }
                        other => other.ok(),
                    }
                } else {
                    rx.recv().ok()
                };
                let Some(news) = news else { break };
                match news {
                    News::Text(so_far) => reading.take(self, pilot, &so_far),
                    News::Waiting(why) => pilot.show(&self.run, State::Thinking, why),
                }
            }
            asking
                .join()
                .unwrap_or_else(|_| Err(text::NO_WORDS.to_string()))
        });
        if run.is_stopped() {
            return Ok(Some(End::Stopped));
        }
        // New words came while it was written: what was done stays, the rest is left out.
        if self.out_of_date(pilot) || turn.is_stopped() {
            self.cut = reading.end.is_none();
            if self.writing.take().is_some() {
                pilot.update(&self.run, |l| l.written.clear());
            }
            return Ok(reading.end);
        }
        match result {
            Ok(full) => {
                reading.take(self, pilot, &format!("{full}\n"));
                self.wrote(pilot);
            }
            // Half a line may be cut anywhere; only the finished ones were done.
            Err(why) if self.understood == 0 => return Err(why),
            Err(why) => self.log.push(format!("The reply broke off: {why}")),
        }
        Ok(reading.end)
    }
}
