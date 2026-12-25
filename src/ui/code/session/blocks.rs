//! Turns the stored history into what the screen shows: a line for every
//! step, one card for each finished request.

use serde_json::Value;

use super::steps::{job_of, step, Body, StepRow};

use crate::agent::jobs::told;
use crate::agent::protocol::{self, Step};
use crate::failover::notice::joined;
use crate::storage::repos::code::{Entry, Kind};

/// One change to a file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Change {
    pub op: String,
    pub path: String,
    /// Only for changes that failed or were refused.
    pub note: String,
    /// Why it failed.
    pub why: String,
    pub ok: bool,
    pub added: u64,
    pub removed: u64,
    pub diff: String,
    /// This file was put back.
    pub undone: bool,
}

/// How a request ended and what it left behind.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Finish {
    /// The entry it stands in.
    pub id: i64,
    pub at: i64,
    /// What was answered.
    pub said: String,
    pub turn: i64,
    pub end: String,
    pub secs: u64,
    /// Tokens sent, the part the service still knew, and tokens written.
    pub spent: Vec<u64>,
    /// The service did not tell the tokens, so they are a guess.
    pub guessed: bool,
    pub steps: u64,
    pub files: Vec<Change>,
    /// Documents and pictures it made for the person.
    pub made: Vec<String>,
    /// Buttons pressed and faults left when the pages were tried, and which faults.
    pub tested: Option<(u64, u64, Vec<String>)>,
    /// The changes were taken back.
    pub undone: bool,
    /// Requests that changed files after this one.
    pub later: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    User {
        id: i64,
        words: String,
    },
    Text {
        prose: String,
        thought: String,
        secs: u64,
    },
    /// Something the agent did.
    Step(StepRow),
    Plan(Vec<Step>),
    Note(String),
    /// Another model took over.
    Model(String),
    Summary {
        words: String,
        auto: bool,
        from: u64,
        to: u64,
    },
    Finish(Finish),
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn number(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or_default()
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

fn change(v: &Value) -> Change {
    Change {
        op: text(v, "op"),
        path: text(v, "path"),
        note: capital(&text(v, "note")),
        why: text(v, "why"),
        ok: v.get("ok").and_then(Value::as_bool).unwrap_or(false),
        added: number(v, "added"),
        removed: number(v, "removed"),
        diff: text(v, "diff"),
        undone: false,
    }
}

/// Files of a finished request, read from the entry's details.
pub fn finish(meta: &str) -> Finish {
    let v: Value = serde_json::from_str(meta).unwrap_or_default();
    let files = v.get("files").and_then(Value::as_array);
    Finish {
        id: 0,
        at: 0,
        said: String::new(),
        turn: v.get("turn").and_then(Value::as_i64).unwrap_or_default(),
        end: text(&v, "end"),
        secs: number(&v, "secs"),
        spent: serde_json::from_value(v["spent"].clone()).unwrap_or_default(),
        guessed: v["guessed"].as_bool().unwrap_or_default(),
        steps: number(&v, "steps"),
        files: files
            .into_iter()
            .flatten()
            .map(|f| Change {
                op: text(f, "state"),
                ok: true,
                ..change(f)
            })
            .collect(),
        made: serde_json::from_value(v["made"].clone()).unwrap_or_default(),
        tested: v.get("tested").map(|t| {
            let which = serde_json::from_value(t["which"].clone()).unwrap_or_default();
            (number(t, "pressed"), number(t, "faults"), which)
        }),
        undone: false,
        later: 0,
    }
}

/// Notes the end of a job at the step that started it. Returns whether the end is worth a line
/// of its own: when the job came to it by itself, or the person stopped it.
fn ended(out: &mut [(String, Block)], v: &Value) -> bool {
    let Some((name, Some(end))) = job_of(v) else {
        return false;
    };
    let worth = matches!(end.by.as_str(), "itself" | "person");
    let started = out.iter_mut().rev().find_map(|(_, b)| match b {
        Block::Step(row) => row.job.as_mut().filter(|j| j.name == name),
        _ => None,
    });
    if let Some(job) = started {
        job.end = Some(end);
    }
    worth
}

/// The blocks with a key that stays the same while history grows. While the agent works its
/// plan is shown with the live status, so `working` leaves it out here.
pub fn blocks(entries: &[Entry], working: bool) -> Vec<(String, Block)> {
    let mut out: Vec<(String, Block)> = Vec::new();
    // The newest plan of the request, and where it belongs.
    let mut plan: Option<(usize, i64, Vec<Step>)> = None;
    for e in entries {
        let key = |n: usize| format!("{}-{n}", e.id);
        match e.kind {
            Kind::User => {
                place(&mut out, &mut plan);
                out.push((
                    key(0),
                    Block::User {
                        id: e.id,
                        words: e.content.clone(),
                    },
                ));
            }
            Kind::Assistant => {
                let parsed = protocol::parse(&e.content);
                if !parsed.plan.is_empty() {
                    plan = Some((out.len(), e.id, parsed.plan));
                }
                if !parsed.prose.is_empty() {
                    let meta: Value = serde_json::from_str(&e.meta).unwrap_or_default();
                    out.push((
                        key(0),
                        Block::Text {
                            prose: parsed.prose,
                            thought: text(&meta, "thought"),
                            secs: number(&meta, "secs"),
                        },
                    ));
                }
            }
            Kind::Result => {
                let list: Vec<Value> = serde_json::from_str(&e.meta).unwrap_or_default();
                for (i, v) in list.iter().enumerate() {
                    let c = change(v);
                    let worth = ended(&mut out, v);
                    match c.op.as_str() {
                        told::ENDED if !worth => {}
                        "undo" => {
                            let turn = v.get("turn").and_then(Value::as_i64).unwrap_or_default();
                            for (_, b) in &mut out {
                                let Block::Finish(f) = b else { continue };
                                if f.turn < turn {
                                    continue;
                                }
                                // Without a path the whole request was taken back.
                                f.undone |= c.path.is_empty();
                                for x in f.files.iter_mut().filter(|x| x.path == c.path) {
                                    x.undone = true;
                                }
                            }
                            out.push((key(i), Block::Note(c.note)));
                        }
                        "check" => out.push((key(i), Block::Note(c.note))),
                        _ => out.push((key(i), Block::Step(step(v)))),
                    }
                }
            }
            Kind::Note if e.is_model_note() => {
                // Trying out several models in a row leaves one line, from the first to the last.
                let mut line = e.content.clone();
                if let Some((_, Block::Model(before))) = out.last() {
                    if let Some(one) = joined(before, &line) {
                        out.pop();
                        if one.is_empty() {
                            continue;
                        }
                        line = one;
                    }
                }
                out.push((key(0), Block::Model(line)));
            }
            Kind::Note => out.push((key(0), Block::Note(e.content.clone()))),
            Kind::Summary => {
                let meta: Value = serde_json::from_str(&e.meta).unwrap_or_default();
                let auto = meta.get("auto").and_then(Value::as_bool).unwrap_or(false);
                let (from, to) = (number(&meta, "from"), number(&meta, "to"));
                let words = e.content.clone();
                out.push((
                    key(0),
                    Block::Summary {
                        words,
                        auto,
                        from,
                        to,
                    },
                ));
            }
            Kind::Done => {
                let mut f = finish(&e.meta);
                if let Some((.., steps)) = plan.as_mut().filter(|_| f.end == "done") {
                    protocol::settle(steps);
                }
                place(&mut out, &mut plan);
                if f.end == "done" {
                    got_over(&mut out);
                }
                (f.id, f.at) = (e.id, e.at);
                f.said = answer(&out);
                if !f.files.is_empty() {
                    for (_, b) in &mut out {
                        if let Block::Finish(before) = b {
                            before.later += 1;
                        }
                    }
                }
                out.push((key(0), Block::Finish(f)));
            }
        }
    }
    if !working {
        place(&mut out, &mut plan);
    }
    out
}

/// Marks the steps of the request that just ended as things of the past.
fn got_over(out: &mut [(String, Block)]) {
    let blocks = out.iter_mut().rev().map(|(_, b)| b);
    for b in blocks.take_while(|b| !matches!(b, Block::User { .. } | Block::Finish(_))) {
        if let Block::Step(row) = b {
            row.past = true;
        }
    }
}

/// The last words of the agent in the request that just ended.
fn answer(out: &[(String, Block)]) -> String {
    out.iter()
        .rev()
        .map(|(_, b)| b)
        .take_while(|b| !matches!(b, Block::User { .. } | Block::Finish(_)))
        .find_map(|b| match b {
            Block::Text { prose, .. } => Some(prose.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Changes nobody has accepted or taken back yet: the first request they belong to, and one
/// entry for each file. Requests up to `kept` were accepted.
pub fn pending(list: &[(String, Block)], kept: i64) -> Option<(i64, Vec<Change>)> {
    let mut first = None;
    let mut files: Vec<Change> = Vec::new();
    for (_, b) in list {
        let Block::Finish(f) = b else { continue };
        if f.turn <= kept || f.undone {
            continue;
        }
        for c in f.files.iter().filter(|c| c.ok && !c.undone) {
            first.get_or_insert(f.turn);
            match files.iter_mut().find(|x| x.path == c.path) {
                Some(x) => {
                    x.added += c.added;
                    x.removed += c.removed;
                    if x.op != "new" || c.op == "deleted" {
                        x.op.clone_from(&c.op);
                    }
                }
                None => files.push(c.clone()),
            }
        }
    }
    first.map(|turn| (turn, files))
}

/// Puts the request's plan where it was last written.
fn place(out: &mut Vec<(String, Block)>, plan: &mut Option<(usize, i64, Vec<Step>)>) {
    if let Some((at, id, steps)) = plan.take() {
        out.insert(
            at.min(out.len()),
            (format!("{id}-plan"), Block::Plan(steps)),
        );
    }
}

/// The plan of the request that is running.
pub fn open_plan(entries: &[Entry]) -> Vec<Step> {
    entries
        .iter()
        .rev()
        .take_while(|e| e.kind != Kind::Done)
        .filter(|e| e.kind == Kind::Assistant)
        .map(|e| protocol::parse(&e.content).plan)
        .find(|p| !p.is_empty())
        .unwrap_or_default()
}

/// The files changed last: by the request at work, or else by the newest one that changed any.
pub fn newest(list: &[(String, Block)]) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    for (_, b) in list.iter().rev() {
        match b {
            Block::Step(row) if row.ok && matches!(row.body, Body::Diff(_)) => {
                files.extend(row.file.clone());
            }
            Block::Finish(_) if !files.is_empty() => break,
            Block::Finish(f) if !f.undone && !f.files.is_empty() => {
                return f.files.iter().map(|c| c.path.clone()).collect();
            }
            // What was taken back is not there any more.
            Block::User { .. } if !files.is_empty() => break,
            _ => {}
        }
    }
    files
}

/// The newest entry that tells how the work stands.
pub fn latest(entries: &[Entry]) -> Option<&Entry> {
    entries.iter().rev().find(|e| !e.is_model_note())
}

/// True when the last request did not reach its end.
pub fn unfinished(entries: &[Entry]) -> bool {
    let Some(last) = latest(entries) else {
        return false;
    };
    match last.kind {
        Kind::User => true,
        // It asked for something and the app was gone before that was done.
        Kind::Assistant => !protocol::parse(&last.content).actions.is_empty(),
        Kind::Result => !last.meta.contains("\"undo\""),
        Kind::Done => matches!(
            finish(&last.meta).end.as_str(),
            "stopped" | "paused" | "failed"
        ),
        Kind::Note => entries.len() > 1 && !last.content.starts_with("There is nothing"),
        Kind::Summary => false,
    }
}

/// The address of a server that request `turn` left running, the newest one.
pub fn served(entries: &[Entry], turn: i64) -> Option<String> {
    entries
        .iter()
        .rev()
        .take_while(|e| e.id >= turn)
        .filter(|e| e.kind == Kind::Result)
        .filter_map(|e| serde_json::from_str::<Vec<Value>>(&e.meta).ok())
        .find_map(|list| {
            list.iter()
                .rev()
                .map(|v| text(v, "url"))
                .find(|u| !u.is_empty())
        })
}

#[cfg(test)]
mod tests;
