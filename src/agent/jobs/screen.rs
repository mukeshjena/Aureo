//! Jobs as the screen sees them, and what a person can do with them.

use std::sync::Arc;

use super::{all, find, of, End, Ender, Job};
use crate::storage::repos::code::Place;

/// What the screen shows about one.
#[derive(Debug, Clone, PartialEq)]
pub struct JobRow {
    pub name: String,
    pub title: String,
    pub line: String,
    /// Its output, as `files` opens it.
    pub file: String,
    pub url: Option<String>,
    pub since: i64,
    pub end: Option<End>,
}

impl Job {
    fn row(&self) -> JobRow {
        JobRow {
            name: self.name.clone(),
            title: self.title(),
            line: self.line.clone(),
            file: self.shown(),
            url: self.url(),
            since: self.since,
            end: self.end(),
        }
    }
}

/// Sends the command that runs in the foreground to the background.
pub fn push(name: &str) {
    if let Some(job) = find(name) {
        job.push.notify_one();
    }
}

/// Ends a job because the person wants it.
pub fn stop(name: &str) {
    if let Some(job) = find(name) {
        job.stop(Ender::Person);
    }
}

/// The jobs of a conversation for the screen, oldest first. What another conversation of the project
/// left running comes along: it can be stopped from here too.
pub fn rows(at: &Place) -> Vec<JobRow> {
    let other = |j: &Arc<Job>| {
        let s = super::lock(&j.state);
        j.at != *at && j.at.project == at.project && s.background && s.end.is_none()
    };
    let others = all().into_iter().filter(other);
    others.chain(of(at)).map(|j| j.row()).collect()
}

/// The newest output of a job, in whole lines; `None` when it is known only from its file.
pub fn newest(name: &str, bytes: usize) -> Option<String> {
    let size = |j: &Arc<Job>| j.log.size().0 > 0;
    Some(find(name).filter(size)?.log.after(0, bytes).text)
}

/// Bytes a running job has printed so far, by the path of its file; `None` when none runs there.
pub fn printed(path: &str) -> Option<u64> {
    let jobs = all();
    let job = jobs.iter().find(|j| j.shown() == path)?;
    job.end().is_none().then(|| job.log.size().0)
}
