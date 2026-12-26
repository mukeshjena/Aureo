//! Skills: written know-how for one kind of work. All are there from the start and each can be
//! switched off in the Market; a project can bring its own. The ones that fit a request are
//! handed over with it, and the agent can read others by itself.

mod calls;
pub mod fit;
mod list;

use super::helpers::Order;
use super::prompt;
use crate::agent::kit;
use crate::agent::workspace::Workspace;
use crate::state::Ctx;
use crate::storage::repos::code::{Entry, Kind};
use crate::storage::repos::settings;

pub use list::ALL;

/// Setting: the ids of the skills that are switched off, with commas between them.
const KEY: &str = "code.skills.off";
/// Begins a result with skills the app handed over.
const GIVEN: &str = "Know-how for this request. Follow it, and do not repeat it to the person.";
/// Stands before know-how about pages when no page is wanted.
const NO_PAGE: &str = "This is no web page. Where a text below speaks of HTML, CSS or a browser, take only \
what it says about the subject, its screens and its states, and build it with the tools of the platform.";
/// How the agent names a skill where a path stands.
const MARK: &str = "skill:";
/// Folders in which a project keeps skills, each in a folder of its own.
const FOLDERS: [&str; 5] = [
    ".aureo/skills",
    ".claude/skills",
    ".agents/skills",
    ".codex/skills",
    ".cursor/skills",
];
/// Skills of a project listed at most.
const LISTED: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skill {
    pub id: &'static str,
    pub name: &'static str,
    /// When it helps.
    pub about: &'static str,
    text: &'static str,
}

fn dropped(ctx: &Ctx) -> Vec<String> {
    let kept = settings::get(&ctx.db, &ctx.owner_id, KEY).ok().flatten();
    kept.unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// The skills in use.
pub fn added(ctx: &Ctx) -> Vec<Skill> {
    let ids = dropped(ctx);
    ALL.into_iter()
        .filter(|s| !ids.iter().any(|i| i == s.id))
        .collect()
}

/// Switches a skill on or off.
pub fn set(ctx: &Ctx, id: &str, on: bool) {
    let mut ids = dropped(ctx);
    ids.retain(|i| i != id);
    if !on {
        ids.push(id.to_string());
    }
    let _ = settings::set(&ctx.db, &ctx.owner_id, KEY, &ids.join(","));
}

/// The text behind `skill:NAME`; `None` when `path` is an ordinary path.
pub fn text_of(path: &str) -> Option<Result<String, String>> {
    let id = path.trim().strip_prefix(MARK)?.trim();
    Some(text(id).ok_or_else(|| format!("there is no skill called \"{id}\"")))
}

/// The name of a skill as people read it.
pub fn name_of(path: &str) -> String {
    let id = path.trim().trim_start_matches(MARK);
    let known = ALL.iter().find(|s| s.id == id).map(|s| s.name);
    known.unwrap_or("Making files").to_string()
}

fn text(id: &str) -> Option<String> {
    if id == fit::FILES {
        return Some(prompt::files());
    }
    let found = ALL.iter().find(|s| s.id == id);
    found.map(|s| {
        let text = s.text.replace("{looks}", &kit::looks());
        text.replace("{icons}", &kit::icons())
    })
}

/// The skills among `ids` that are in use, with their texts.
fn texts(ctx: &Ctx, ids: &[&'static str]) -> Vec<(&'static str, String)> {
    let off = dropped(ctx);
    let ids = ids.iter().filter(|i| !off.iter().any(|o| o == *i));
    ids.filter_map(|i| Some((*i, text(i)?))).collect()
}

/// The know-how for a request in a session that does not hold it yet: the text for the model
/// and the steps shown to the person.
pub fn handed(ctx: &Ctx, words: &str, before: &[Entry], files: bool) -> Option<(String, String)> {
    let known = |id: &str| {
        let path = format!("\"{MARK}{id}\"");
        let mut live = before.iter().filter(|e| !e.compacted);
        live.any(|e| e.kind == Kind::Result && e.meta.contains(&path))
    };
    let mut ids = fit::fitting(words);
    ids.retain(|id| !known(id) && (files || *id != fit::FILES));
    let found = texts(ctx, &ids);
    if found.is_empty() {
        return None;
    }
    let mut body = GIVEN.to_string();
    if fit::is_native(words) {
        body.push_str(&format!(" {NO_PAGE}"));
    }
    let mut steps = Vec::new();
    for (id, text) in found {
        body.push_str(&format!("\n\n{}", text.trim()));
        let path = format!("{MARK}{id}");
        steps.push(serde_json::json!({"op": "read", "ok": true, "path": path, "note": format!("read {path}")}));
    }
    Some((body, serde_json::Value::from(steps).to_string()))
}

/// Whether an entry is know-how the app handed over; it stays whole while the work goes on.
pub fn is_handed(e: &Entry) -> bool {
    e.kind == Kind::Result && e.content.starts_with(GIVEN)
}

/// Whether a request asks for a site to be rebuilt after its original.
pub fn is_copy(words: &str) -> bool {
    fit::fitting(words).contains(&fit::CLONE)
}

/// Whether finished work is to be made better as a whole, which deserves the care of new work.
pub fn is_repair(words: &str) -> bool {
    fit::is_repair(words)
}

/// Whether the message `words` of a chat asks for something to be made.
pub fn is_work(words: &str) -> bool {
    !fit::asked_for(words).is_empty()
}

/// The same for a chat: what goes along with the message `words`. `files` when it has a
/// terminal to make them with.
pub fn for_chat(ctx: &Ctx, words: &str, files: bool) -> Option<String> {
    let mut ids = fit::asked_for(words);
    ids.retain(|id| files || *id != fit::FILES);
    let found = texts(ctx, &ids);
    let found: Vec<&str> = found.iter().map(|(_, t)| t.trim()).collect();
    (!found.is_empty()).then(|| format!("({GIVEN})\n\n{}", found.join("\n\n")))
}

/// Skills a project keeps in its own files: name, purpose and where to read it.
fn of_project(ws: &Workspace) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for folder in FOLDERS {
        for e in ws.list(folder).unwrap_or_default() {
            let path = format!("{folder}/{}/SKILL.md", e.name);
            let known = out.iter().any(|(name, _, _)| *name == e.name);
            if !e.dir || known || out.len() >= LISTED {
                continue;
            }
            let Ok(text) = ws.read(&path) else { continue };
            let about = text
                .lines()
                .take(12)
                .find_map(|l| l.strip_prefix("description:"))
                .map(|l| {
                    l.trim()
                        .trim_matches(['"', '\''])
                        .chars()
                        .take(240)
                        .collect()
                })
                .unwrap_or_default();
            out.push((e.name, about, path));
        }
    }
    out
}

/// What the agent is told about the skills it has; empty when there are none.
pub fn told(ctx: &Ctx, ws: &Workspace) -> String {
    // The names say enough, and they go along with every request.
    let own: Vec<&str> = added(ctx).iter().map(|s| s.id).collect();
    let mut list = String::new();
    if !own.is_empty() {
        list.push_str(&format!("- {MARK}NAME with one of: {}\n", own.join(", ")));
    }
    for (name, about, path) in of_project(ws) {
        list.push_str(&format!("- {path}: {name}. {about}\n"));
    }
    if list.is_empty() {
        return list;
    }
    format!(
        "Skills hold know-how for one kind of work. The app hands over the ones that fit a request. When \
another one fits the work and is not above yet, read it once by its name, for example <aureo:read \
path=\"{MARK}react\"/>:\n{list}\n"
    )
}

/// The added skills as commands to type.
pub fn orders(ctx: &Ctx) -> Vec<Order> {
    let of = |s: Skill| Order {
        name: s.id.to_string(),
        about: s.about.to_string(),
        words: format!("Read {MARK}{} and follow it. $ARGUMENTS", s.id),
    };
    added(ctx).into_iter().map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skill_can_be_read_by_its_name() {
        for s in ALL {
            let text = text_of(&format!("skill:{}", s.id)).expect("a skill");
            assert!(text.expect("known").len() > 300, "{}", s.id);
            assert_eq!(ALL.iter().filter(|o| o.id == s.id).count(), 1);
        }
        assert!(text_of("src/skill.rs").is_none());
        assert!(text_of("skill:none").expect("a skill").is_err());
    }
}
