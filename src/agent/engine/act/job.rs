//! Commands in the background: looking at them, waiting for them, ending them, reading what
//! commands printed, and hearing of their end.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::time::Instant;

use super::super::{part, Session};
use super::{capped, Done, MATCHES};
use crate::agent::jobs::{self, files, told, Ender, Job};
use crate::agent::protocol::Action;
use crate::agent::workspace;
use crate::config::code_strings as text;
use crate::storage::repos::code::Kind;

/// A look at a job that has printed nothing new waits this long for something, so that looking
/// again and again costs little.
const PATIENT: Duration = Duration::from_secs(10);
/// Longest until a stopped job has ended.
const ENDS: Duration = Duration::from_secs(6);
const TICK: Duration = Duration::from_millis(200);
/// Most bytes one look gives.
const LOOK: usize = 20_000;

impl Session<'_> {
    /// Waits until `done`, for `most` time. Something the agent should hear of ends it early.
    async fn wait_for(&self, most: Duration, done: impl Fn() -> bool) {
        let until = Instant::now() + most;
        while !done()
            && Instant::now() < until
            && !self.run.is_stopped()
            && !self.run.has_queue()
            && jobs::news(self.at).is_empty()
        {
            tokio::time::sleep(TICK).await;
        }
    }

    pub(super) async fn job(&self, action: &Action, cap: usize) -> Done {
        let Action::Job { name, wait, stop } = action else {
            return Done::new(action, false, String::new(), String::new());
        };
        let job = match jobs::named(self.at, name) {
            Ok(job) => job,
            Err(why) => {
                let why = match files::find(self.at, name) {
                    Some(Ok(f)) if f.len() == 1 => format!(
                        "{name} does not run any more. Its output is in {}.",
                        files::shown(&f[0])
                    ),
                    _ => why,
                };
                return Done::new(action, false, format!("no job {name}"), why);
            }
        };
        let ended = || job.end().is_some();
        let about = if *stop {
            job.stop(Ender::Agent);
            let until = Instant::now() + ENDS;
            while !ended() && Instant::now() < until {
                tokio::time::sleep(TICK).await;
            }
            "stop"
        } else if let Some(secs) = wait {
            let line = format!("{} {}", text::WAITING_FOR, job.title());
            self.run.update(|l| l.status = line);
            self.wait_for(Duration::from_secs(*secs), ended).await;
            "wait"
        } else {
            self.run
                .update(|l| l.status = super::doing("job", &job.title()));
            self.wait_for(PATIENT, || ended() || job.has_new()).await;
            "look"
        };
        job.tell();
        let note = format!("job {} ({}): {}", job.name, job.title(), told::stand(&job));
        let output = told::looked(&job, cap.min(LOOK));
        let mut d = Done::new(action, true, note, output);
        d.path = job.title();
        d.about = about.to_string();
        d.of_job(&job);
        d
    }

    /// Reads or searches what commands printed, when that is what `action` names. A file of the
    /// project goes first.
    pub(super) fn output_of(
        &self,
        action: &Action,
        in_project: impl Fn(&str) -> bool,
        cap: usize,
    ) -> Option<Done> {
        let (Action::Read { path, .. } | Action::Search { path, .. }) = action else {
            return None;
        };
        if in_project(path) {
            return None;
        }
        let failed = |why: String| {
            Done::new(
                action,
                false,
                format!("failed: {} {path}", action.op()),
                why,
            )
        };
        let found = match files::find(self.at, path)? {
            Ok(found) => found,
            Err(why) => return Some(failed(why)),
        };
        Some(match printed(action, &found) {
            Err(why) => failed(why),
            Ok((note, mut output)) => {
                let name = found.first().map(|f| name_of(f)).unwrap_or_default();
                let name = name.strip_suffix(".txt").unwrap_or(&name);
                let running = |j: &Arc<Job>| j.end().is_none();
                if found.len() == 1 && jobs::named(self.at, name).is_ok_and(|j| running(&j)) {
                    output.insert_str(0, "[the command is still running]\n");
                }
                let mut d = Done::new(action, true, note, capped(output, cap));
                if let (Action::Read { .. }, Some(file)) = (action, found.first()) {
                    // The whole path, so a tap opens it even when only its name was given.
                    d.path = files::shown(file);
                }
                d
            }
        })
    }

    /// Tells the agent of jobs that ended, each once.
    pub(in super::super) fn tell_jobs(&self) {
        let mut news = jobs::news(self.at);
        news.retain(|j| j.tell());
        if news.is_empty() {
            return;
        }
        let (bodies, metas): (Vec<String>, Vec<Value>) =
            news.iter().map(|j| told::notice(j)).unzip();
        let meta = Value::Array(metas).to_string();
        self.add(Kind::Result, &bodies.join("\n\n"), &meta);
    }

    /// Tells of everything that ended while nothing went on here. Returns the entry it stands
    /// in when it is what this work is about, and not a message of the person.
    pub(in super::super) fn woken(&self) -> Option<i64> {
        let before = self.entries();
        if let Some((body, meta)) = told::lost(&before) {
            self.add(Kind::Result, &body, &meta.to_string());
        }
        self.tell_jobs();
        let last = before.last().map_or(0, |e| e.id);
        let first = self.entries().iter().find(|e| e.id > last)?.id;
        let open = before
            .iter()
            .rev()
            .find(|e| matches!(e.kind, Kind::User | Kind::Assistant | Kind::Done))?;
        (open.kind != Kind::User).then_some(first)
    }
}

fn name_of(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// What a read or a search finds in these files: the note, and the text for the model.
fn printed(action: &Action, found: &[std::path::PathBuf]) -> Result<(String, String), String> {
    if let Action::Search { query, around, .. } = action {
        let texts = found
            .iter()
            .filter_map(|f| Some((name_of(f), files::text(f).ok()?)));
        let hits = workspace::hunt(query, *around, MATCHES, texts)?;
        return Ok((format!("searched \"{query}\" in the output"), hits));
    }
    let (Action::Read { from, to, .. }, [file]) = (action, found) else {
        let names: Vec<String> = found.iter().map(|f| name_of(f)).collect();
        return Err(format!("This is a folder. It holds: {}", names.join(", ")));
    };
    let body = files::text(file)?;
    let (name, all) = (name_of(file), body.lines().count());
    if let Some(from) = from.filter(|f| *f > all) {
        let note = format!("read {name} (from line {from})");
        return Ok((note, format!("[nothing after line {all} yet]")));
    }
    let (which, lines) = part::read(&body, *from, *to);
    Ok((format!("read {name} {which}"), lines))
}

#[cfg(test)]
mod tests;
