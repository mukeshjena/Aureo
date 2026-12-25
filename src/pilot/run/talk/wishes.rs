//! Wishes besides the running task: some wait until it is over, some come first, and
//! questions are seen to at the same time.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::super::act::Flow;
use super::super::side::look::best;
use super::super::task::{End, Task};
use super::super::{lock, Pilot};
use crate::agent::run::stamp;
use crate::config::pilot_strings as text;
use crate::pilot::brain::Stop;
use crate::pilot::command::{App, Command};
use crate::pilot::gate::words;
use crate::pilot::live::{Choices, State, Wish};
use crate::pilot::tongue::{self, strings as said};
use crate::platform;
use crate::state::session::Target;

/// Questions seen to at the same time beside a task; more of them wait.
const SIDES: usize = 3;
/// How long a stopped task can go on.
const PARKED: Duration = Duration::from_secs(600);

/// A task that was stopped, with the wishes that waited behind it.
pub struct Parked {
    task: Box<Task>,
    wishes: Vec<Wish>,
    at: Instant,
}

impl Pilot {
    /// Puts a wish behind the task and says so.
    pub(in crate::pilot::run) fn put_behind(self: &Arc<Self>, wish: &str) {
        let runs = {
            let mut s = lock(&self.shared);
            if s.run.is_some() {
                s.live.queue.push(Wish {
                    id: stamp(),
                    words: wish.to_string(),
                });
                s.live.stamp = stamp();
            }
            s.run.is_some()
        };
        if runs {
            self.chat(tongue::of(wish).pick(said::NEXT));
        } else {
            self.begin(wish, false);
        }
    }

    pub fn drop_wish(&self, id: u64) {
        self.change(|s| s.live.queue.retain(|w| w.id != id));
    }

    /// Interrupts the task: this is done first, then the task goes on.
    pub(in crate::pilot::run) fn put_before(&self, wish: &str) {
        self.change(|s| {
            s.first.push_back(wish.to_string());
            s.held = false;
            s.renew();
        });
        self.chat(tongue::of(wish).pick(said::THAT_FIRST));
    }

    /// Sees to a question while the task goes on.
    pub(in crate::pilot::run) fn see_beside(self: &Arc<Self>, wish: &str) {
        let stop = Arc::new(Stop::default());
        {
            let mut s = lock(&self.shared);
            if s.sides.len() >= SIDES {
                drop(s);
                return self.put_behind(wish);
            }
            s.sides.push(stop.clone());
        }
        let (pilot, words, run) = (self.clone(), wish.to_string(), stop.clone());
        let spawned = std::thread::Builder::new()
            .name("pilot-beside".into())
            .spawn(move || {
                let mut task = Task::new(&pilot, &run, &words);
                task.beside = true;
                let end = task.think(&pilot);
                pilot.end_beside(&task, end);
            });
        if spawned.is_err() {
            self.change(|s| s.sides.retain(|r| !Arc::ptr_eq(r, &stop)));
            self.put_behind(wish);
        }
    }

    fn end_beside(self: &Arc<Self>, task: &Task, end: End) {
        let over = {
            let mut s = lock(&self.shared);
            s.sides.retain(|r| !Arc::ptr_eq(r, &task.run));
            task.run.is_stopped()
        };
        if over {
            return;
        }
        let (ok, words) = match end {
            // It was about the task after all.
            End::Same => return self.pass_on(&task.request),
            End::After => return self.put_behind(&task.request),
            End::Done(words) => (true, words),
            End::Failed(words) => (false, words),
            End::Stopped | End::Declined => return,
        };
        let words = if words.is_empty() && task.told.is_empty() {
            text::DONE.to_string()
        } else {
            words
        };
        let whole = [task.told.join("\n"), words.clone()].join("\n");
        self.keep(task, whole.trim(), ok);
        self.say(&task.run, &words, task.choices.speak);
        self.show_answer(task);
        // The task it stood beside may be over by now.
        if lock(&self.shared).run.is_none() && task.choices.follow_up {
            self.keep_listening();
        }
    }

    /// Keeps the longer answer with the words that were said last.
    pub(in crate::pilot::run) fn show_answer(&self, task: &Task) {
        let sources = best(&task.sources);
        if task.written.is_empty() && sources.is_empty() || task.run.is_stopped() {
            return;
        }
        self.change(|s| {
            if s.live.lines.last().is_none_or(|l| l.mine) {
                s.live.add(false, "");
            }
            if let Some(line) = s.live.lines.last_mut() {
                line.written.clone_from(&task.written);
                line.sources = sources;
            }
        });
    }

    /// Words for the running task, or a request of their own once it is over.
    fn pass_on(self: &Arc<Self>, wish: &str) {
        if lock(&self.shared).run.is_some() {
            self.tell_task(wish);
        } else {
            self.begin(wish, false);
        }
    }

    /// Something new was said that the running task has to take in before it goes on.
    pub(in crate::pilot::run) fn has_news(&self) -> bool {
        let s = lock(&self.shared);
        !s.inbox.is_empty() || !s.first.is_empty()
    }

    /// Keeps a stopped task, so that "go on" can take it up again.
    pub(in crate::pilot::run) fn park(&self, task: Task) {
        let mut s = lock(&self.shared);
        let wishes = std::mem::take(&mut s.dropped);
        if s.run.is_none() {
            s.parked = Some(Parked {
                task: Box::new(task),
                wishes,
                at: Instant::now(),
            });
        }
    }

    /// Goes on with the task that was stopped last. `false` when there is none.
    pub(in crate::pilot::run) fn resume(self: &Arc<Self>) -> bool {
        let run = Arc::new(Stop::default());
        let mut task = {
            let mut s = lock(&self.shared);
            let parked = s.parked.take().filter(|p| p.at.elapsed() < PARKED);
            let Some(parked) = parked.filter(|_| s.run.is_none()) else {
                return false;
            };
            s.run = Some(run.clone());
            s.live.queue = parked.wishes;
            s.live.running = true;
            s.live.state = State::Thinking;
            s.live.stamp = stamp();
            parked.task
        };
        task.take_up(&run);
        platform::reply_running(text::RUNNING_TITLE, &Target::Pilot.to_string());
        let pilot = self.clone();
        let spawned = std::thread::Builder::new()
            .name("pilot".into())
            .spawn(move || {
                let end = task.think(&pilot);
                pilot.finish(*task, end, false);
            });
        if spawned.is_err() {
            self.stop();
            crate::platform::reply_stopped();
        }
        true
    }
}

impl Task {
    /// The person's own words that are meant by `part`, which the model wrote: a piece of what
    /// they said, else all they said last. Nothing else may become a request, for a request is
    /// what the gate believes.
    fn own_words(&self, part: Option<&str>) -> Option<(usize, String)> {
        let found = part.and_then(|part| {
            let want = words(part);
            let holds =
                |s: &String| !want.is_empty() && words(s).windows(want.len()).any(|w| w == want);
            let at = self.said.iter().rposition(holds)?;
            Some((at, part.to_string()))
        });
        found.or_else(|| {
            let at = self.said.len() - 1;
            (at > 0).then(|| (at, self.said[at].clone()))
        })
    }

    /// The model found that words of the person are a wish of their own.
    pub fn put_off(&mut self, pilot: &Arc<Pilot>, app: &App) -> Flow {
        if self.beside {
            return Flow::End(match app {
                App::Forward => End::Same,
                _ => End::After,
            });
        }
        let (App::Later(part) | App::Beside(part)) = app else {
            self.log
                .push("- there is no other task; see to it here".into());
            return Flow::Go;
        };
        let Some((at, wish)) = self.own_words(part.as_deref()) else {
            self.log
                .push("- nothing was said that could be put off; do it yourself now".into());
            return Flow::Go;
        };
        // This task has nothing to do with it any more, and may not act on it.
        if at > 0 && self.said[at].len() <= wish.len() {
            self.said.remove(at);
        }
        self.log.push(format!(
            "- seen to apart from this task, so leave it out here: {wish}"
        ));
        match app {
            App::Beside(_) => pilot.see_beside(&wish),
            _ => pilot.put_behind(&wish),
        }
        Flow::Go
    }

    /// Does what the person wants first, as a task of its own, before this one goes on.
    pub fn detour(&mut self, pilot: &Arc<Pilot>) -> Option<End> {
        loop {
            let wish = lock(&pilot.shared).first.pop_front()?;
            let mut first = Task::new(pilot, &self.run, &wish);
            let quick = pilot.plainly(&wish, &first.apps);
            let end = match &quick {
                Some(command) => first.plain(pilot, command),
                None => first.think(pilot),
            };
            let (ok, words) = match end {
                End::Stopped => return Some(End::Stopped),
                End::Done(words) => (true, words),
                End::Failed(words) => (false, words),
                End::Declined | End::After | End::Same => (false, text::DECLINED.to_string()),
            };
            pilot.keep(&first, &words, ok);
            pilot.say(&self.run, &words, self.choices.speak);
            pilot.show_answer(&first);
            self.log.push(format!(
                "- the person wanted something else first: {wish} -> {}. That is over, and the \
phone may show something else now. Go on with the request from where you left it",
                if words.is_empty() {
                    "done"
                } else {
                    words.as_str()
                }
            ));
            // What came out of it may be the words of strangers.
            self.strange |= first.strange;
            self.codes.extend(first.codes);
            self.look_afresh();
        }
    }

    /// Nothing that was seen before counts any more.
    fn look_afresh(&mut self) {
        self.dirty = true;
        self.hoped = None;
        self.asked_now = false;
        self.sees |= self.service && self.touched;
        self.counts.clear();
    }

    /// Goes on after it was stopped, with everything it knows.
    fn take_up(&mut self, run: &Arc<Stop>) {
        self.run = run.clone();
        self.began = Instant::now();
        self.looks.clear();
        self.last = false;
        self.look_afresh();
        self.log.push(
            "- the person stopped you here and now wants you to go on. Look where things stand, \
and do nothing twice"
                .into(),
        );
    }
}

/// Which command takes this one back, where that is plain.
pub fn taken_back(done: &Command) -> Option<Command> {
    use crate::pilot::command::Device;
    let turned = |way: &str| if way == "up" { "down" } else { "up" };
    Some(match done {
        Command::Torch(on) => Command::Torch(!on),
        Command::Volume(way @ ("up" | "down")) => Command::Volume(turned(way)),
        Command::Media("pause" | "stop") => Command::Media("play"),
        Command::Media("play") => Command::Media("pause"),
        Command::Device(Device::Quiet(on)) => Command::Device(Device::Quiet(!on)),
        Command::Device(Device::BrightBy(way @ ("up" | "down"))) => {
            Command::Device(Device::BrightBy(turned(way)))
        }
        Command::Open(_) | Command::Link(_) | Command::Settings(_) => Command::Key("back"),
        _ => return None,
    })
}

impl Pilot {
    /// Remembers how the last thing done can be taken back.
    pub(in crate::pilot::run) fn did(&self, command: &Command) {
        lock(&self.shared).undo = taken_back(command).map(|c| (c, Instant::now()));
    }

    /// The command that takes back the last thing done, when it was done just now.
    pub(in crate::pilot::run) fn undone(&self) -> Option<Command> {
        const JUST: Duration = Duration::from_secs(180);
        let (command, at) = lock(&self.shared).undo.take()?;
        (at.elapsed() < JUST).then_some(command)
    }

    /// Says something for no task in particular, and writes it into the conversation.
    pub(in crate::pilot::run) fn chat(&self, words: &str) {
        self.change(|s| s.live.add(false, words));
        if Choices::load(&self.ctx).speak {
            self.speak(words);
        }
    }
}
