//! Doing what the model asked for, after asking the person when that is needed.

mod command;
mod helper;
mod job;
mod question;
mod reach;

use serde_json::json;

use super::part::{self, numbered};
use super::Session;
use crate::agent::context::skills;
use crate::agent::edit::{self, Diff};
use crate::agent::eye::{marks, review::Original};
use crate::agent::jobs::{self, told};
use crate::agent::protocol::Action;
use crate::agent::run::{Approval, Decision};
use crate::agent::undo;
use crate::agent::workspace::Workspace;
use crate::config::code_strings as text;
use crate::storage::repos::code;

/// Lines shown of a file around a change that was just made to it.
const SHOWN_AFTER: usize = 40;
/// Matches returned by one search.
const MATCHES: usize = 80;
/// Bytes of a command's output kept for the screen, and of what was read or found.
const PRINTED: usize = 12_000;
const LOOKED: usize = 3_000;

/// One finished action: a short line for the person and the output for the model.
pub struct Done {
    op: &'static str,
    path: String,
    about: String,
    pub ok: bool,
    /// The person said no.
    pub rejected: bool,
    pub note: String,
    pub output: String,
    /// Set when a file's text changed.
    change: Option<Diff>,
    /// Of a command: how it ended, and what it printed.
    printed: Option<(String, String)>,
    /// Of a command that was left running: where it serves, if it does.
    left: Option<Option<String>>,
    /// Of a command: files it changed.
    touched: Vec<String>,
    /// Of a command: its name, the file with its output, and its end when it was a job.
    job: Option<(String, String, Option<serde_json::Value>)>,
    /// A page of others that was looked at, which may be the one to rebuild.
    pub original: Option<Original>,
}

impl Done {
    pub fn new(action: &Action, ok: bool, note: String, output: String) -> Self {
        Self {
            op: action.op(),
            path: action.target().to_string(),
            about: action.about().to_string(),
            ok,
            rejected: false,
            note,
            output,
            change: None,
            printed: None,
            left: None,
            touched: Vec::new(),
            job: None,
            original: None,
        }
    }

    /// Something the app did by itself.
    pub fn aside(op: &'static str, about: &str, output: String) -> Self {
        let mut d = Self::new(
            &Action::List { path: about.into() },
            true,
            about.into(),
            output,
        );
        d.op = op;
        d
    }

    /// Files it changed.
    pub fn changed(&self) -> Vec<String> {
        let own = self.ok && matches!(self.op, "write" | "append" | "edit" | "move");
        let own = own.then(|| self.path.clone());
        own.into_iter()
            .chain(self.touched.iter().cloned())
            .collect()
    }

    /// Notes which job this is about, for the screen.
    fn of_job(&mut self, job: &jobs::Job) {
        self.job = Some((job.name.clone(), job.shown(), told::end_meta(job)));
    }

    /// A change left out because the person rejected one before it.
    pub fn skipped(action: &Action) -> Self {
        let note = format!("skipped: {} {}", action.op(), action.target());
        let why = "Not done, because an earlier change was rejected.";
        Self::new(action, false, note, why.into())
    }

    /// Details kept for the screen.
    pub fn meta(&self) -> serde_json::Value {
        let c = self.change.clone().unwrap_or_default();
        let output = marks::without(&self.output);
        // The person sees why something failed, not only that it did.
        let why: String = match self.ok {
            true => String::new(),
            false => output
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(240)
                .collect(),
        };
        let looked = matches!(
            self.op,
            "read" | "list" | "search" | "find" | "web" | "look" | "mcp" | "agent" | "job"
        );
        let (ended, printed) = match &self.printed {
            Some(p) => p.clone(),
            None if looked && self.ok => {
                let part = capped(output.clone(), LOOKED);
                (String::new(), part)
            }
            None => Default::default(),
        };
        let counts = |l: &&str| match self.op {
            "search" => is_match(l),
            _ => !l.starts_with('['),
        };
        let lines = output.lines().filter(counts).count();
        let (left, url) = (self.left.is_some(), self.left.clone().flatten());
        let mut meta = json!({"about": self.about, "lines": lines, "touched": self.touched, "left": left, "url": url, "ended": ended, "printed": printed, "op": self.op, "path": self.path, "ok": self.ok, "note": self.note, "why": why,
            "added": c.added, "removed": c.removed, "diff": c.text});
        if let Some((name, file, end)) = &self.job {
            (meta["job"], meta["file"]) = (json!(name), json!(file));
            meta["end"] = json!(end);
        }
        meta
    }
}

/// "Editing app.js" and the like, while it happens.
pub fn doing(op: &str, path: &str) -> String {
    let verb = match op {
        "write" => text::WRITING,
        "append" | "edit" => text::EDITING,
        "delete" => text::DELETING,
        "move" => text::MOVING,
        "mkdir" => text::CREATING,
        "search" | "find" => text::SEARCHING,
        "run" | "mcp" => text::RUNNING_COMMAND,
        "web" => text::SEARCHING_WEB,
        "look" => text::LOOKING_AT,
        "agent" => text::HELPER,
        _ => text::READING,
    };
    format!("{verb} {path}").trim_end().to_string()
}

/// The text a file will hold after `action`, when the action writes text.
fn outcome(ws: &Workspace, action: &Action) -> Result<Option<String>, String> {
    Ok(match action {
        Action::Write { content, .. } => Some(content.clone()),
        Action::Append { path, content } => {
            let mut body = if ws.has_file(path) {
                ws.read(path)?
            } else {
                String::new()
            };
            if !body.is_empty() && !body.ends_with('\n') {
                body.push('\n');
            }
            body.push_str(content);
            Some(body)
        }
        Action::Edit { path, hunks } => Some(edit::apply_edits(&ws.read(path)?, hunks)?),
        _ => None,
    })
}

/// A line of a search that was looked for, not one around it: `path:12: text`.
fn is_match(line: &str) -> bool {
    let mut parts = line.splitn(3, ':');
    let (path, n) = (parts.next(), parts.next());
    path.is_some_and(|p| !p.is_empty())
        && n.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        && parts.next().is_some()
}

/// The part of a file that differs from what it was, with a little around it.
fn now_reads(old: &str, new: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (from, to) = (
        head.saturating_sub(2) + 1,
        (b.len() - tail + 2).min(b.len()),
    );
    if from > to || to - from >= SHOWN_AFTER {
        return String::new();
    }
    format!("Lines {from}-{to} now read:\n{}", numbered(&b, from, to))
}

/// Problems in a finished file that can be seen without running it.
fn warn(path: &str, body: &str) -> String {
    if !path.to_lowercase().ends_with(".json") || body.trim().is_empty() {
        return String::new();
    }
    match serde_json::from_str::<serde_json::Value>(body) {
        Err(e) if !body.contains("//") => format!("Warning: {path} is not valid JSON: {e}"),
        _ => String::new(),
    }
}

/// Does the action on the folder, returning (note, output for the model).
fn execute(
    ws: &Workspace,
    action: &Action,
    body: Option<&str>,
    before: &str,
) -> Result<(String, String), String> {
    if let Some(body) = body {
        let path = action.target();
        ws.write(path, body)?;
        let mut said = warn(path, body);
        if matches!(action, Action::Edit { .. }) {
            said = format!("{said}\n{}", now_reads(before, body));
        }
        let verb = match action {
            Action::Write { .. } => "wrote",
            Action::Append { .. } => "added to",
            _ => "edited",
        };
        let lines = body.lines().count();
        return Ok((
            format!("{verb} {path} ({lines} lines)"),
            said.trim().to_string(),
        ));
    }
    Ok(match action {
        Action::List { path } => {
            let body: String = ws
                .list(path)?
                .iter()
                .map(|e| match e.dir {
                    true => format!("{}/\n", e.name),
                    false => format!("{} ({} bytes)\n", e.name, e.size),
                })
                .collect();
            let shown = if path.is_empty() {
                "the project folder"
            } else {
                path
            };
            (format!("listed {shown}"), body)
        }
        Action::Read { path, from, to } => match skills::text_of(path) {
            Some(text) => (format!("read {path}"), text?),
            None => {
                let (which, lines) = part::read(&ws.read(path)?, *from, *to);
                (format!("read {path} {which}"), lines)
            }
        },
        Action::Search {
            query,
            path,
            around,
        } => {
            let place = if path.is_empty() {
                String::new()
            } else {
                format!(" in {path}")
            };
            let hits = ws.search(query, path, *around, MATCHES)?;
            (format!("searched \"{query}\"{place}"), hits)
        }
        Action::Find { pattern } => (format!("looked for {pattern}"), ws.find(pattern, MATCHES)?),
        Action::Mkdir { path } => {
            ws.mkdir(path)?;
            (format!("created folder {path}"), String::new())
        }
        Action::Move { path, to } => {
            ws.rename(path, to)?;
            (format!("moved {path} to {to}"), String::new())
        }
        Action::Delete { path } => {
            ws.delete(path)?;
            (format!("deleted {path}"), String::new())
        }
        _ => return Err("nothing to do".into()),
    })
}

/// The last lines of a cut-off file, so the model can carry on from the right place.
fn tail(content: &str) -> String {
    let lines: Vec<&str> = content.lines().collect();
    lines[lines.len().saturating_sub(3)..].join("\n")
}

/// Output no longer than `cap` bytes.
pub(super) fn capped(mut output: String, cap: usize) -> String {
    if output.len() > cap {
        let end = (0..=cap).rev().find(|i| output.is_char_boundary(*i));
        output.truncate(end.unwrap_or(0));
        output.push_str("\n[cut: too long for the context window; read a range or search]");
    }
    output
}

impl Session<'_> {
    /// Asks when needed, then does one action. Changes can be undone up to request `turn`.
    pub async fn perform(&self, ws: &Workspace, action: &Action, cap: usize, turn: i64) -> Done {
        let (op, path) = (action.op(), action.target().to_string());
        let failed = |why: String| Done::new(action, false, format!("failed: {op} {path}"), why);
        let Some(mut project) = self.project() else {
            return failed("the project is gone".into());
        };
        match action {
            Action::Run { .. } => return self.command(ws, action, &project, cap, turn).await,
            Action::Job { .. } => return self.job(action, cap).await,
            Action::Look { .. } => return self.look(ws, action, &project).await,
            Action::Web { .. } | Action::Mcp { .. } | Action::Agent { .. } => {
                return self.reach(ws, action, &project, cap, turn).await;
            }
            _ => {}
        }
        if let Action::Ask(question) = action {
            return self.question(action, question).await;
        }
        let in_project = |p: &str| ws.has_file(p);
        if let Some(d) = self.output_of(action, in_project, cap) {
            return d;
        }
        let changes = action.changes_files();
        if changes && project.plan {
            return failed("Plan mode is on, so nothing can be changed. Finish the plan.".into());
        }
        self.run.update(|l| l.status = doing(op, &path));
        // Worked out first, so the person is never asked about a change that cannot be made.
        let mut body = match outcome(ws, action) {
            Ok(b) => b,
            Err(e) => return failed(e),
        };
        let mut before = changes.then(|| ws.read(&path).unwrap_or_default());
        let mut change = match (&before, &body, action) {
            (Some(old), Some(new), _) => Some(edit::diff(old, new)),
            (Some(old), None, Action::Delete { .. }) => Some(edit::diff(old, "")),
            _ => None,
        };
        if changes && !project.auto {
            let shown = change.clone().unwrap_or_default();
            let approval = Approval {
                op,
                path: match action {
                    Action::Move { to, .. } => format!("{path} \u{2192} {to}"),
                    _ => path.clone(),
                },
                added: shown.added,
                removed: shown.removed,
                preview: shown.text,
            };
            match self.run.ask(approval).await {
                Decision::Allow => {}
                Decision::AllowAll => {
                    // Read again: the person may have changed it while they were asked.
                    project = self.project().unwrap_or(project);
                    project.auto = true;
                    let _ = code::update(&self.ctx.db, &self.ctx.owner_id, &project);
                }
                Decision::Reject => {
                    let mut d = failed("This change was rejected.".into());
                    d.note = format!("rejected: {op} {path}");
                    d.rejected = true;
                    return d;
                }
            }
        }
        // Another conversation may have changed the file while the person was asked.
        let now = changes.then(|| ws.read(&path).unwrap_or_default());
        if now != before {
            body = match outcome(ws, action) {
                Ok(b) => b,
                Err(e) => return failed(e),
            };
            before = now;
            change = match (&before, &body) {
                (Some(old), new) => Some(edit::diff(old, new.as_deref().unwrap_or_default())),
                _ => None,
            };
        }
        if changes {
            self.run.wrote(&path);
            if let Action::Move { to, .. } = action {
                self.run.wrote(to);
            }
        }
        if changes && !matches!(action, Action::Mkdir { .. }) {
            undo::keep(self.ctx, self.at, turn, ws, &path);
            if let Action::Move { to, .. } = action {
                undo::keep(self.ctx, self.at, turn, ws, to);
            }
        }
        match execute(
            ws,
            action,
            body.as_deref(),
            before.as_deref().unwrap_or_default(),
        ) {
            Ok((note, output)) => {
                if changes {
                    self.run.update(|l| l.changed += 1);
                }
                let mut d = Done::new(action, true, note, capped(output, cap));
                d.change = change;
                d
            }
            Err(e) => failed(e),
        }
    }

    /// Does the change a broken-off reply stopped inside, and says where to go on.
    pub async fn perform_cut(&self, ws: &Workspace, cut: &Action, cap: usize, turn: i64) -> Done {
        let path = cut.target().to_string();
        let content = match cut {
            Action::Write { content, .. } | Action::Append { content, .. } => content.as_str(),
            _ => "",
        };
        if content.is_empty() {
            let why = "Your output was cut off before any line arrived. Send smaller pieces.";
            return Done::new(cut, false, format!("cut off: {path}"), why.into());
        }
        let mut d = self.perform(ws, cut, cap, turn).await;
        if d.ok {
            d.output = format!(
                "Your output was cut off. {path} holds what arrived and ends with:\n{}\n\
Continue with <aureo:append path=\"{path}\"> containing only the lines that come after these.",
                tail(content)
            );
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_answers_with_the_new_lines() {
        let old = "a\nb\nc\nd\ne\nf";
        assert_eq!(
            now_reads(old, "a\nb\nc\nX\ne\nf"),
            "Lines 2-6 now read:\n2\tb\n3\tc\n4\tX\n5\te\n6\tf"
        );
        assert!(now_reads("", "").is_empty());
    }

    #[test]
    fn broken_json_is_pointed_out() {
        assert!(warn("a.json", "{\"a\":}").contains("not valid JSON"));
        assert_eq!(warn("a.json", "{\"a\":1}"), "");
        assert_eq!(warn("a.js", "{"), "");
        assert!(capped("é".repeat(10), 5).starts_with("éé\n"));
    }
}
