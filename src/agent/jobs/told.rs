//! What the model reads about jobs, and what is stored of them for the screen.

use std::sync::Arc;

use serde_json::{json, Value};

use super::{files, is_known, lock, End, Ender, Job};
use crate::storage::repos::code::{Entry, Kind};

/// Bytes of output told together with the end of a job.
const LAST: usize = 3_000;
/// The step that says a job ended.
pub const ENDED: &str = "ended";

/// How a job ended.
fn ended(end: &End) -> String {
    let code = match end.code {
        Some(c) => format!("exit code {c}"),
        None => "no exit code".to_string(),
    };
    let how = match end.by {
        Ender::Itself => format!("ended, {code}"),
        Ender::Agent => "you stopped it".to_string(),
        Ender::Person => "the person stopped it".to_string(),
        Ender::Again => "it was ended because the same server was started again".to_string(),
    };
    format!("{how}, {} s", end.secs)
}

/// How a job stands.
pub fn stand(job: &Job) -> String {
    match job.end() {
        Some(end) => ended(&end),
        None => format!("still running, {} s so far", job.secs()),
    }
}

/// The end for the screen.
pub fn end_meta(job: &Job) -> Option<Value> {
    let end = job.end()?;
    let by = match end.by {
        Ender::Itself => "itself",
        Ender::Agent => "agent",
        Ender::Person => "person",
        Ender::Again => "again",
    };
    Some(json!({"code": end.code, "secs": end.secs, "by": by}))
}

fn size(bytes: u64) -> String {
    match bytes / 1024 {
        0 => format!("{bytes} bytes"),
        kb => format!("{kb} KB"),
    }
}

/// The line that says how long the output is and which file has all of it; nothing when the
/// model was given all of it.
pub fn all_of_it(job: &Job, given: usize) -> Option<String> {
    let (bytes, lines) = job.log.size();
    if bytes <= given as u64 {
        return None;
    }
    if !job.log.is_kept() {
        return Some("[only the newest part; the rest could not be kept]".into());
    }
    Some(format!(
        "[only the newest part; all {lines} lines ({}) are in {}: read the lines you need with from \
and to, or search in it]",
        size(bytes),
        job.shown()
    ))
}

/// Output for the model, no longer than `cap`: its newest part, and where the rest is.
pub fn output(job: &Job, printed: &str, cap: usize) -> String {
    let printed = printed.trim_end();
    let part = super::ending(printed, cap);
    let part = if part.trim().is_empty() {
        "(no output)"
    } else {
        part
    };
    // Blank lines at the end are no loss.
    let given = part.len() + (job.log.size().0 as usize).min(8);
    match all_of_it(job, given) {
        Some(line) => format!("{line}\n{part}"),
        None => part.to_string(),
    }
}

/// How a job stands and what it printed since the last look.
pub fn looked(job: &Job, cap: usize) -> String {
    let part = job.look(cap);
    let head = format!("{} ({}): {}.", job.name, job.title(), stand(job));
    if part.text.trim().is_empty() {
        return format!("{head}\n(nothing new was printed)");
    }
    let last = part.first + part.text.trim_end().lines().count() as u64 - 1;
    let more = match (part.cut, job.log.is_kept()) {
        (true, true) => format!(", the newest of it; the rest is in {}", job.shown()),
        (true, false) => ", the newest of it".to_string(),
        _ => String::new(),
    };
    format!(
        "{head}\nNew output, lines {}-{last}{more}:\n{}",
        part.first,
        part.text.trim_end()
    )
}

/// What a job that ended leaves in the history: the text for the model, and the step.
pub fn notice(job: &Job) -> (String, Value) {
    let part = job.look(LAST).text;
    let how = stand(job);
    let mut body = format!("## background job {} ({}): {how}\n", job.name, job.title());
    body.push_str(match part.trim() {
        "" => "(nothing new was printed)",
        _ => part.trim_end(),
    });
    if job.log.is_kept() {
        body.push_str(&format!("\n[all output is in {}]", job.shown()));
    }
    let changed = lock(&job.state).changed.clone();
    if !changed.is_empty() {
        let named = &changed[..changed.len().min(12)];
        body.push_str(&format!("\nFiles changed by it: {}", named.join(", ")));
        if changed.len() > named.len() {
            body.push_str(&format!(" and {} more", changed.len() - named.len()));
        }
    }
    let ok = job.end().is_some_and(|e| e.code == Some(0));
    let meta = json!({"op": ENDED, "path": job.title(), "about": job.title(), "ok": ok,
        "job": job.name, "file": job.shown(), "end": end_meta(job), "printed": part,
        "touched": changed, "note": format!("job {} ({}): {how}", job.name, job.title())});
    (body, meta)
}

/// Jobs as a list for the model.
pub fn list(jobs: &[&Arc<Job>]) -> String {
    let one = |j: &&Arc<Job>| {
        let line = j.line.lines().next().unwrap_or_default();
        format!("- {}: {line} (output in {})", j.name, j.shown())
    };
    jobs.iter().map(one).collect::<Vec<_>>().join("\n")
}

/// What runs in the background, for the instructions of the model; empty when nothing does.
pub fn running(at: &crate::storage::repos::code::Place) -> String {
    let jobs = super::of(at);
    let going: Vec<_> = jobs.iter().filter(|j| j.end().is_none()).collect();
    if going.is_empty() {
        return String::new();
    }
    format!("\n\nRunning in the background now:\n{}", list(&going))
}

/// The steps of an entry, when it is about jobs.
fn steps(e: &Entry) -> Vec<Value> {
    // Most entries hold long changes and no job, so they are not read.
    if e.kind != Kind::Result || !e.meta.contains("\"job\":\"") {
        return Vec::new();
    }
    serde_json::from_str(&e.meta).unwrap_or_default()
}

fn word<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Whether an entry begins with the end of a job.
pub fn is_end(e: &Entry) -> bool {
    steps(e).first().is_some_and(|v| word(v, "op") == ENDED)
}

/// Jobs that ran when the app was closed: they ended with it, and nobody was told.
pub fn lost(entries: &[Entry]) -> Option<(String, Value)> {
    let mut open: Vec<(String, String, String)> = Vec::new();
    for v in entries.iter().flat_map(steps) {
        let name = word(&v, "job").to_string();
        if v.get("end").is_some_and(|e| !e.is_null()) {
            open.retain(|(n, ..)| *n != name);
        } else if v.get("left").and_then(Value::as_bool) == Some(true) {
            let title = match word(&v, "about") {
                "" => word(&v, "path"),
                about => about,
            };
            open.push((name, title.to_string(), word(&v, "file").to_string()));
        }
    }
    open.retain(|(name, ..)| !is_known(name));
    if open.is_empty() {
        return None;
    }
    let mut body = String::from(
        "These background jobs ended because the app was closed. Start again what is still needed:",
    );
    let mut metas = Vec::new();
    for (name, title, file) in open {
        body.push_str(&format!("\n- {name} ({title})"));
        if files::whole(&file).is_ok() {
            body.push_str(&format!(", output until then in {file}"));
        }
        metas.push(
            json!({"op": ENDED, "path": title, "ok": false, "job": name, "file": file,
            "end": {"code": null, "secs": 0, "by": "closed"},
            "note": format!("job {name} ({title}) ended with the app")}),
        );
    }
    Some((body, Value::Array(metas)))
}
