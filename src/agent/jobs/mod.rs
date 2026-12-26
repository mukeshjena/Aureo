//! The commands of the agent. Each writes its output to a file of its own, and those that take
//! long go on in the background as jobs: the agent works on, looks at them when it wants to, and
//! is told once when they end.

pub mod files;
mod log;
mod screen;
pub mod told;

use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::{watch, Notify};

use crate::agent::shell::plain;
use crate::config::code_strings as text;
use crate::platform;
use crate::state::now_secs;
use crate::state::session::Target;
use crate::storage::repos::code::Place;
use crate::terminal::session::{self, Session};
use crate::terminal::{address, RUNTIME};
pub use log::{ending, Log, Part};
pub use screen::*;

/// Ended jobs of a conversation that stay on its list.
const LISTED: usize = 12;
/// How often old output is cleaned up.
const TIDY: Duration = Duration::from_secs(3600);
/// How long a program may take to name the address it serves at.
const NAMES: Duration = Duration::from_secs(180);
const LOOK: Duration = Duration::from_secs(1);
/// Bytes of the newest output an address is looked for in.
const RECENT: usize = 3_000;
/// What stands before several lines, so those after one that failed are not run.
pub const STRICT: &str = "set -e\n";

/// Who ended a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ender {
    /// It came to its end.
    Itself,
    Agent,
    Person,
    /// The same server was started again.
    Again,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct End {
    /// `None` when it has no exit code.
    pub code: Option<i32>,
    pub secs: u64,
    pub by: Ender,
}

#[derive(Default)]
struct State {
    process: Option<Arc<Session>>,
    background: bool,
    /// Where it answers, when it is a server.
    url: Option<String>,
    /// Output the agent has seen.
    looked: u64,
    /// Someone asked for its end.
    ender: Option<Ender>,
    end: Option<End>,
    /// The agent knows that it ended.
    told: bool,
    /// Files it changed after it went to the background.
    changed: Vec<String>,
    /// Its conversation was deleted.
    gone: bool,
}

/// One command of the agent.
pub struct Job {
    /// Also the name of its file.
    pub name: String,
    pub at: Place,
    pub line: String,
    about: String,
    /// The request it was started for.
    pub turn: i64,
    since: i64,
    began: Instant,
    pub log: Log,
    state: Mutex<State>,
    push: Notify,
}

/// What is done when a job in the background has ended.
pub struct After {
    /// Finds the files it changed.
    pub changed: Box<dyn FnOnce() -> Vec<String> + Send>,
    /// Goes on with the conversation, if that waits for it.
    pub wake: Box<dyn FnOnce(End) + Send>,
}

static JOBS: LazyLock<Mutex<Vec<Arc<Job>>>> = LazyLock::new(Mutex::default);
/// Raised whenever a job goes to the background, names its address or ends.
static CHANGES: LazyLock<watch::Sender<u64>> = LazyLock::new(|| watch::channel(0).0);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn changed() {
    CHANGES.send_modify(|n| *n += 1);
}

/// Tells when the jobs change.
pub fn changes() -> watch::Receiver<u64> {
    CHANGES.subscribe()
}

fn all() -> Vec<Arc<Job>> {
    lock(&JOBS).clone()
}

fn find(name: &str) -> Option<Arc<Job>> {
    lock(&JOBS).iter().find(|j| j.name == name).cloned()
}

/// The jobs of a conversation, oldest first. Commands in the foreground are not among them.
fn of(at: &Place) -> Vec<Arc<Job>> {
    let mut list = all();
    list.retain(|j| j.at == *at && lock(&j.state).background);
    list
}

/// Makes ready for a command: its name and the file for its output.
pub fn open(at: &Place, line: &str, about: &str, turn: i64) -> Arc<Job> {
    let (name, path, file) = files::make(at);
    let job = Arc::new(Job {
        name,
        at: at.clone(),
        line: line.to_string(),
        about: about.to_string(),
        turn,
        since: now_secs(),
        began: Instant::now(),
        log: Log::new(path, file),
        state: Mutex::default(),
        push: Notify::new(),
    });
    let mut jobs = lock(&JOBS);
    let over = |j: &Job| j.at == *at && lock(&j.state).told;
    let mut many = jobs.iter().filter(|j| over(j)).count();
    jobs.retain(|j| {
        let drop = many > LISTED && over(j);
        many -= usize::from(drop);
        !drop
    });
    jobs.push(job.clone());
    let busy: Vec<PathBuf> = jobs
        .iter()
        .filter(|j| lock(&j.state).end.is_none())
        .map(|j| j.log.path.clone())
        .collect();
    drop(jobs);
    tidy(busy);
    job
}

/// Cleans up old output now and then, where nobody waits for it.
fn tidy(busy: Vec<PathBuf>) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = lock(&LAST);
    if last.is_none_or(|t| t.elapsed() > TIDY) {
        *last = Some(Instant::now());
        RUNTIME.spawn_blocking(move || files::tidy(&busy));
    }
}

impl Job {
    /// What it is for, or the command itself.
    pub fn title(&self) -> String {
        match self.about.trim() {
            "" => self.line.lines().next().unwrap_or_default().to_string(),
            about => about.to_string(),
        }
    }

    /// Its output as commands and the read tool find it.
    pub fn shown(&self) -> String {
        files::shown(&self.log.path)
    }

    /// The program runs now.
    pub fn begin(&self, process: &Arc<Session>) {
        let stopped = {
            let mut s = lock(&self.state);
            s.process = Some(process.clone());
            s.ender.is_some()
        };
        if stopped {
            // Its end was asked for before it had begun.
            process.end_surely();
        }
    }

    /// It ended in the foreground, so its result is all there is to say.
    pub fn over(&self) {
        lock(&self.state).process = None;
        lock(&JOBS).retain(|j| j.name != self.name);
    }

    /// Resolves once the person sends it to the background.
    pub async fn pushed(&self) {
        self.push.notified().await;
    }

    pub fn end(&self) -> Option<End> {
        lock(&self.state).end
    }

    pub fn url(&self) -> Option<String> {
        lock(&self.state).url.clone()
    }

    fn secs(&self) -> u64 {
        self.end()
            .map_or(self.began.elapsed().as_secs(), |e| e.secs)
    }

    /// Whether it printed something the agent has not seen.
    pub fn has_new(&self) -> bool {
        self.log.has_after(lock(&self.state).looked)
    }

    /// The output since the last look. Now it has been seen.
    pub fn look(&self, cap: usize) -> Part {
        let seen = lock(&self.state).looked;
        let part = self.log.after(seen, cap);
        lock(&self.state).looked = part.seen;
        part
    }

    /// The agent knows of the end; `false` when it did before.
    pub fn tell(&self) -> bool {
        let mut s = lock(&self.state);
        s.end.is_some() && !std::mem::replace(&mut s.told, true)
    }

    /// It goes on in the background from now on.
    pub fn leave(self: &Arc<Self>, url: Option<String>, after: After) {
        let process = {
            let mut s = lock(&self.state);
            (s.background, s.url) = (true, url);
            s.process.clone()
        };
        changed();
        let Some(process) = process else { return };
        // Held until the conversation goes on: Android lets nothing begin in the background.
        platform::reply_running(text::JOB_RUNNING, &self.go());
        let job = self.clone();
        RUNTIME.spawn(async move {
            job.follow(&process).await;
            let done = RUNTIME.spawn_blocking(move || job.finish(&process, after));
            let _ = done.await;
            platform::reply_stopped();
        });
    }

    fn go(&self) -> String {
        Target::Code(self.at.project.clone(), Some(self.at.session)).to_string()
    }

    /// Waits for the end, and for the address of a server that is slow to name it.
    async fn follow(&self, process: &Session) {
        let mut end = process.end();
        let mut tick = tokio::time::interval(LOOK);
        while process.alive() {
            tokio::select! {
                _ = end.changed() => {}
                _ = tick.tick() => {
                    if self.url().is_some() || self.began.elapsed() > NAMES {
                        continue;
                    }
                    if let Some(a) = address::serving(&plain(&process.newest(RECENT))).await {
                        lock(&self.state).url = Some(a.url);
                        changed();
                    }
                }
            }
        }
    }

    fn finish(&self, process: &Session, after: After) {
        // Closed by hand in the terminal: that is the person's doing too.
        let closed = session::get(process.id).is_none();
        let (serves, ender) = {
            let s = lock(&self.state);
            (s.url.is_some(), s.ender)
        };
        let by = match ender {
            Some(by) => by,
            None if closed => Ender::Person,
            None => Ender::Itself,
        };
        let changed_files = if serves {
            Vec::new()
        } else {
            (after.changed)()
        };
        let end = End {
            code: process.ended().flatten(),
            secs: self.began.elapsed().as_secs(),
            by,
        };
        let gone = {
            let mut s = lock(&self.state);
            s.end = Some(end);
            s.changed = changed_files;
            s.process = None;
            s.gone
        };
        if !serves {
            // The terminal keeps what a person may look at there, which is servers.
            session::close(process.id);
        }
        changed();
        if gone {
            // Only its own file: the number of the conversation may be in use again.
            let _ = std::fs::remove_file(&self.log.path);
        } else {
            (after.wake)(end);
        }
    }

    /// Ends it. The first who asks is the one who did it.
    pub fn stop(&self, by: Ender) {
        let process = {
            let mut s = lock(&self.state);
            if s.end.is_some() {
                return;
            }
            s.ender.get_or_insert(by);
            s.process.clone()
        };
        if let Some(p) = process {
            p.end_surely();
            session::close(p.id);
        }
    }
}

/// Ends what still runs in the background of a conversation because the person wants it; `true`
/// when there was something. Servers are left alone unless `servers`: they do no work.
pub fn stop_all(at: &Place, servers: bool) -> bool {
    let mut jobs = of(at);
    jobs.retain(|j| j.end().is_none() && (servers || j.url().is_none()));
    jobs.iter().for_each(|j| j.stop(Ender::Person));
    !jobs.is_empty()
}

/// How many commands of a conversation run in the background.
pub fn running(at: &Place) -> usize {
    of(at).iter().filter(|j| j.end().is_none()).count()
}

/// The job a model means: by name, by its file, or the only one there is.
pub fn named(at: &Place, name: &str) -> Result<Arc<Job>, String> {
    let file = name.trim().rsplit(['/', '\\']).next().unwrap_or_default();
    let name = file.strip_suffix(".txt").unwrap_or(file);
    let jobs = of(at);
    if let Some(job) = jobs.iter().find(|j| j.name == name) {
        return Ok(job.clone());
    }
    let going: Vec<_> = jobs.iter().filter(|j| j.end().is_none()).collect();
    match (name, going.as_slice()) {
        ("", [one]) => Ok((*one).clone()),
        (_, []) => Err("There is no such job, and nothing runs in the background.".into()),
        _ => Err(format!("Which job? These run now:\n{}", told::list(&going))),
    }
}

/// A job that does the same thing right now and will come to an end.
pub fn same(at: &Place, line: &str) -> Option<Arc<Job>> {
    let same = |j: &Arc<Job>| j.line == line && j.end().is_none() && j.url().is_none();
    of(at).into_iter().find(same)
}

/// Ends the servers a project left running, or the one `line` started; `false` when there were
/// none. Other jobs are left alone: they do work that would be lost.
pub fn make_room(project: &str, line: Option<&str>) -> bool {
    let jobs = all();
    let mut found = false;
    for r in session::rows() {
        let own = r.title.strip_prefix(STRICT).unwrap_or(&r.title);
        let meant = !r.typed && r.project.as_deref() == Some(project);
        if !meant || line.is_some_and(|l| l != own) {
            continue;
        }
        let is = |j: &&Arc<Job>| {
            lock(&j.state)
                .process
                .as_ref()
                .is_some_and(|p| p.id == r.id)
        };
        match jobs.iter().find(is) {
            Some(job) if job.url().is_none() => continue,
            Some(job) => job.stop(Ender::Again),
            None => session::close(r.id),
        }
        found |= r.alive;
    }
    found
}

/// Jobs that ended without the agent knowing it.
pub fn news(at: &Place) -> Vec<Arc<Job>> {
    let mut list = of(at);
    list.retain(|j| {
        let s = lock(&j.state);
        s.end.is_some() && !s.told
    });
    list
}

/// Whether one of them came to its end by itself, which is worth going on for.
pub fn calls(at: &Place) -> bool {
    let own = |j: &Arc<Job>| j.end().is_some_and(|e| e.by == Ender::Itself);
    news(at).iter().any(own)
}

/// What still runs and will come to an end.
pub fn awaited(at: &Place) -> Vec<String> {
    let going = |j: &Arc<Job>| j.end().is_none() && j.url().is_none();
    let jobs = of(at);
    jobs.iter()
        .filter(|j| going(j))
        .map(|j| j.title())
        .collect()
}

/// Whether the app knows this job, of any conversation.
pub fn is_known(name: &str) -> bool {
    find(name).is_some()
}

/// Where a server answers that was started for request `turn` or later.
pub fn serving(at: &Place, turn: i64) -> Option<String> {
    let jobs = of(at);
    let mine = |j: &&Arc<Job>| j.turn >= turn && j.end().is_none();
    jobs.iter().rev().filter(mine).find_map(|j| j.url())
}

fn drop_all(which: impl Fn(&Place) -> bool) {
    for job in all().into_iter().filter(|j| which(&j.at)) {
        lock(&job.state).gone = true;
        job.stop(Ender::Person);
        job.over();
    }
    changed();
}

/// Ends the jobs of a deleted conversation and deletes their output.
pub fn forget(at: &Place) {
    drop_all(|p| p == at);
    files::remove(at);
}

/// The same for a project that is taken off the list, or for all of them.
pub fn forget_of(project: Option<&str>) {
    drop_all(|p| project.is_none_or(|id| p.project == id));
    files::remove_of(project);
}

#[cfg(test)]
mod tests;
