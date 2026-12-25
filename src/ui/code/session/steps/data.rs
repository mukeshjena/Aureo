//! What one step of the agent looks like: a tool, what it was for, how it went, and the details.

use serde_json::Value;

use crate::agent::jobs::told;
use crate::config::{code_strings as text, strings};
use crate::ui::code::desk::span_of;

/// Short remark at the end of the line.
#[derive(Debug, Clone, PartialEq)]
pub enum Side {
    Nothing,
    Said(String),
    Counts(u64, u64),
    Failed(String),
}

/// What unfolds below the line.
#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Nothing,
    /// A command and what it printed.
    Shell {
        command: String,
        printed: String,
    },
    Diff(String),
    /// Output of a tool, as it is.
    Plain(String),
    /// An answer in words.
    Words(String),
    /// The pages a search found.
    Sites(Vec<String>),
}

/// How a job ended, as it was stored.
#[derive(Debug, Clone, PartialEq)]
pub struct JobEnd {
    pub code: Option<i64>,
    pub secs: u64,
    /// itself, agent, person, again or closed.
    pub by: String,
}

/// A command that went to the background.
#[derive(Debug, Clone, PartialEq)]
pub struct JobNote {
    pub name: String,
    /// The file with its output.
    pub file: String,
    pub end: Option<JobEnd>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepRow {
    /// The tool, in one word.
    pub tool: &'static str,
    pub title: String,
    /// The title is a command or a path, not a sentence.
    pub code: bool,
    /// Folder of the file, when it has one.
    pub folder: String,
    /// The file, when it can be opened.
    pub file: Option<String>,
    pub side: Side,
    pub ok: bool,
    /// Why it failed, when the details do not say it.
    pub why: String,
    pub body: Body,
    /// The command was left running, and where it answers.
    pub left: Option<String>,
    /// The part of a file that was read: "(from line 60)".
    pub part: String,
    pub job: Option<JobNote>,
    /// Files a command wrote.
    pub wrote: Vec<String>,
    /// The request was finished after it, so a failure was got over.
    pub past: bool,
}

pub fn field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// "Run the tests" stands next to the word Run, which is not said twice.
pub fn without_verb(about: &str) -> String {
    let rest = about.strip_prefix("Run ").unwrap_or(about).trim_start();
    let mut c = rest.chars();
    let first = c.next().map(|f| f.to_uppercase().to_string());
    // The name of a file or program stays as it is.
    match rest.split(' ').next() {
        Some(w) if w.contains(['.', '/', '-']) => rest.to_string(),
        _ => first.unwrap_or_default() + c.as_str(),
    }
}

fn number(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or_default()
}

fn count(n: u64, one: &str, many: &str) -> Side {
    Side::Said(format!("{n} {}", if n == 1 { one } else { many }))
}

/// "exit code 1, 3 s" as "Exit 1".
fn exit(ended: &str) -> Option<String> {
    let code = ended.strip_prefix("exit code ")?;
    let code = code.split([',', ' ']).next()?;
    Some(format!("{} {code}", text::EXIT))
}

/// The job a step is about, and its end once the agent knew of it.
pub fn job_of(v: &Value) -> Option<(String, Option<JobEnd>)> {
    let name = field(v, "job");
    let end = v.get("end").filter(|e| e.is_object()).map(|e| JobEnd {
        code: e.get("code").and_then(Value::as_i64),
        secs: number(e, "secs"),
        by: field(e, "by"),
    });
    (!name.is_empty()).then_some((name, end))
}

/// The remark about an end: "Exit 1", "Stopped", or the time it took.
fn how(end: &JobEnd) -> Side {
    match (end.by.as_str(), end.code) {
        ("itself", Some(0)) => Side::Said(span_of(end.secs)),
        ("itself", Some(c)) => Side::Failed(format!("{} {c}", text::EXIT)),
        ("itself", None) => Side::Failed(text::JOB_NO_CODE.into()),
        _ => Side::Failed(text::WAS_STOPPED.into()),
    }
}

/// The part of a file in the note of a read: "(lines 5–9)", "(from line 60)", "(12 lines)".
fn part_of(note: &str) -> String {
    let at = note.rfind(" (").map(|i| &note[i + 1..]);
    let part = at.filter(|p| p.ends_with(')'));
    let inner = part.map(|p| p.trim_matches(['(', ')'])).unwrap_or_default();
    let known = inner.starts_with("lines ")
        || inner.starts_with("from line ")
        || inner
            .strip_suffix(" lines")
            .is_some_and(|n| n.parse::<u64>().is_ok());
    if known {
        format!("({inner})")
    } else {
        String::new()
    }
}

/// A step from its stored details.
pub fn step(v: &Value) -> StepRow {
    let (op, path, note) = (field(v, "op"), field(v, "path"), field(v, "note"));
    let (printed, ended, why) = (field(v, "printed"), field(v, "ended"), field(v, "why"));
    let ok = v.get("ok").and_then(Value::as_bool).unwrap_or(false);
    let (added, removed) = (number(v, "added"), number(v, "removed"));
    // The output of a command on a computer may have a path with the other slash.
    let (folder, name) = match path.rsplit_once(['/', '\\']) {
        Some((d, n)) if !n.is_empty() => (d.to_string(), n.to_string()),
        _ => (String::new(), path.clone()),
    };
    let lines = number(v, "lines");
    let nothing = printed.trim() == "no matches";
    let mut row = StepRow {
        tool: text::TOOL_EDIT,
        title: name,
        code: true,
        folder,
        file: ok.then(|| path.clone()),
        side: Side::Nothing,
        ok,
        why: String::new(),
        body: match printed.trim() {
            "" => Body::Nothing,
            _ => Body::Plain(printed.clone()),
        },
        left: None,
        part: String::new(),
        job: None,
        past: false,
        wrote: Vec::new(),
    };
    let plain = |row: &mut StepRow, title: String| {
        (row.title, row.folder, row.file) = (title, String::new(), None);
    };
    match op.as_str() {
        "run" => {
            let about = without_verb(&field(v, "about"));
            row.tool = text::TOOL_RUN;
            row.code = about.is_empty();
            let first = path.lines().next().unwrap_or_default().to_string();
            plain(&mut row, if about.is_empty() { first } else { about });
            row.side = match printed.trim_end().lines().count() as u64 {
                0 => Side::Said(text::DONE.into()),
                n => count(n, text::LINE, text::LINES),
            };
            let files = v.get("touched").and_then(Value::as_array);
            let files = files.into_iter().flatten().filter_map(Value::as_str);
            row.wrote = files.map(str::to_string).collect();
            if !row.wrote.is_empty() && printed.trim().is_empty() {
                row.side = count(row.wrote.len() as u64, text::FILE, text::FILES_WORD);
            }
            if v.get("left").and_then(Value::as_bool) == Some(true) {
                row.left = Some(field(v, "url"));
                row.side = Side::Nothing;
                row.job = job_of(v).map(|(name, end)| JobNote {
                    name,
                    file: field(v, "file"),
                    end,
                });
            }
            if !ok {
                let short = exit(&ended).unwrap_or_else(|| failed(&note));
                row.side = Side::Failed(short);
                row.why = if exit(&ended).is_some() {
                    String::new()
                } else if ended.is_empty() {
                    why.clone()
                } else {
                    ended
                };
            }
            row.body = Body::Shell {
                command: path,
                printed,
            };
            return row;
        }
        "read" if path.starts_with(super::SKILL) => {
            row.tool = text::TOOL_SKILL;
            row.code = false;
            plain(&mut row, crate::agent::context::skills::name_of(&path));
            return row;
        }
        "read" => {
            row.tool = text::TOOL_READ;
            row.part = part_of(&note);
        }
        told::ENDED => {
            row.tool = text::TOOL_ENDED;
            row.code = false;
            plain(&mut row, without_verb(&path));
            row.side = job_of(v)
                .and_then(|(_, end)| end)
                .map_or(Side::Nothing, |e| how(&e));
            return row;
        }
        "job" => {
            row.tool = match field(v, "about").as_str() {
                "wait" => text::TOOL_WAIT,
                "stop" => text::TOOL_STOP,
                _ => text::TOOL_JOB,
            };
            row.code = false;
            plain(&mut row, without_verb(&path));
            // The first line says for the model how it stands.
            let news = printed.split_once('\n').map_or("", |(_, rest)| rest);
            row.body = match news.trim() {
                "" => Body::Nothing,
                t if t.starts_with('(') && !t.contains('\n') => Body::Nothing,
                _ => Body::Plain(news.to_string()),
            };
            row.side = match job_of(v).and_then(|(_, end)| end) {
                Some(end) => how(&end),
                None => Side::Said(text::STILL_RUNNING.into()),
            };
        }
        "search" | "find" | "list" => {
            row.tool = match op.as_str() {
                "search" => text::TOOL_SEARCH,
                "find" => text::TOOL_FIND,
                _ => text::TOOL_LIST,
            };
            let title = if path.is_empty() {
                text::PROJECT_FOLDER.into()
            } else {
                path
            };
            plain(&mut row, title);
            row.side = match (nothing, op.as_str()) {
                (true, _) => Side::Said(text::NOTHING_FOUND.into()),
                _ if lines == 0 => Side::Nothing,
                (_, "search") => count(lines, text::MATCH, text::MATCHES),
                _ => count(lines, text::ITEM, text::ITEMS),
            };
        }
        "web" => {
            row.tool = text::TOOL_WEB;
            row.code = false;
            let urls: Vec<&str> = printed
                .lines()
                .filter(|l| crate::online::web::is_page(l) && !l.contains(' '))
                .collect();
            let urls = crate::online::web::sites(urls.into_iter());
            let searched = ok && !crate::online::web::is_page(&path) && !urls.is_empty();
            plain(&mut row, path);
            if searched {
                let n = urls.len() as u64;
                row.side = count(n, strings::WEBSITE, strings::WEBSITES);
                row.body = Body::Sites(urls);
            }
        }
        "look" => {
            row.tool = text::TOOL_LOOK;
            row.code = false;
            plain(&mut row, path);
        }
        "kit" | "photos" => {
            row.tool = match op.as_str() {
                "kit" => text::TOOL_KIT,
                _ => text::TOOL_PHOTOS,
            };
            row.code = false;
            plain(&mut row, path);
        }
        "mcp" => {
            row.tool = text::TOOL_MCP;
            let name = note.trim_start_matches("used ").trim_end_matches(" failed");
            plain(&mut row, name.to_string());
        }
        "ask" => {
            row.tool = text::TOOL_ASK;
            row.code = false;
            plain(&mut row, path);
            if ok {
                row.body = Body::Words(field(v, "about"));
            }
        }
        "agent" => {
            row.tool = text::TOOL_AGENT;
            row.code = false;
            plain(&mut row, path);
            if ok {
                row.body = Body::Words(printed);
            }
        }
        _ => {
            row.tool = match op.as_str() {
                "write" | "new" => text::TOOL_WRITE,
                "delete" | "deleted" => text::TOOL_DELETE,
                "move" => text::TOOL_MOVE,
                "mkdir" => text::TOOL_FOLDER,
                _ => text::TOOL_EDIT,
            };
            if matches!(op.as_str(), "delete" | "mkdir" | "move") {
                row.file = None;
            }
            if let (true, "move") = (ok, op.as_str()) {
                row.title = note
                    .trim_start_matches("moved ")
                    .replace(" to ", " \u{2192} ");
                row.folder.clear();
            }
            if added + removed > 0 {
                row.side = Side::Counts(added, removed);
            }
            row.body = match field(v, "diff") {
                d if d.is_empty() => Body::Nothing,
                d => Body::Diff(d),
            };
        }
    }
    if !ok {
        row.side = Side::Failed(failed(&note));
        row.why = why;
    }
    row
}

fn failed(note: &str) -> String {
    let word = match note.to_lowercase() {
        n if n.starts_with("rejected") => text::WAS_REJECTED,
        n if n.starts_with("the person stopped") => text::WAS_STOPPED,
        n if n.starts_with("skipped") || n.starts_with("not ") => text::WAS_SKIPPED,
        _ => text::WAS_FAILED,
    };
    word.to_string()
}

/// A command in parts, the names of its programs marked.
pub fn parts(command: &str) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = Vec::new();
    // A program's name stands at the beginning, and after what joins commands.
    let (mut name, mut quote) = (true, None);
    let mut word = String::new();
    let mut end = |word: &mut String, name: &mut bool| {
        if word.is_empty() {
            return;
        }
        let setting = *name && word.contains('=');
        out.push((*name && !setting, std::mem::take(word)));
        *name &= setting;
    };
    let mut gaps: Vec<(usize, char)> = Vec::new();
    let mut at = 0;
    for c in command.chars() {
        match (quote, c) {
            (Some(q), _) => {
                word.push(c);
                if c == q {
                    quote = None;
                }
            }
            (None, '"' | '\'') => {
                word.push(c);
                quote = Some(c);
            }
            (None, ' ' | '\n' | ';' | '|' | '&') => {
                if !word.is_empty() {
                    at += 1;
                }
                end(&mut word, &mut name);
                gaps.push((at, c));
                name |= c != ' ';
            }
            _ => word.push(c),
        }
    }
    end(&mut word, &mut name);
    // The gaps go back between the words they stood between.
    let mut all = Vec::new();
    let mut gaps = gaps.into_iter().peekable();
    for (i, part) in out.into_iter().enumerate() {
        let mut gap = String::new();
        while let Some((_, c)) = gaps.next_if(|(n, _)| *n <= i) {
            gap.push(c);
        }
        if !gap.is_empty() {
            all.push((false, gap));
        }
        all.push(part);
    }
    let rest: String = gaps.map(|(_, c)| c).collect();
    if !rest.is_empty() {
        all.push((false, rest));
    }
    all
}

#[cfg(test)]
mod tests;
