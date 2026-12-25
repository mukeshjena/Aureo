//! Putting files back to how they were before a request.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use super::workspace::Workspace;
use crate::agent::run;
use crate::config::code_strings as text;
use crate::state::Ctx;
use crate::storage::repos::code::{self, Kind, Place, Project};

/// Requests per conversation whose changes can be undone.
const KEPT: u32 = 60;

/// Remembers a file as it is now, before request `turn` changes it.
pub fn keep(ctx: &Ctx, at: &Place, turn: i64, ws: &Workspace, path: &str) {
    let before = ws.read(path).ok();
    if before.is_none() && ws.has_file(path) {
        // Not text, so it cannot be put back; the agent cannot write such files anyway.
        return;
    }
    let _ = code::keep_before(&ctx.db, &ctx.owner_id, at, turn, path, before.as_deref());
    let _ = code::trim_before(&ctx.db, &ctx.owner_id, at, KEPT);
}

/// Files that differ from how they were before request `turn`: path, text before, text now.
/// `None` stands for no file.
pub fn changes(
    ctx: &Ctx,
    at: &Place,
    turn: i64,
    ws: &Workspace,
) -> Vec<(String, Option<String>, Option<String>)> {
    code::before(&ctx.db, &ctx.owner_id, at, turn)
        .unwrap_or_default()
        .into_iter()
        .map(|(path, before)| {
            let now = ws.read(&path).ok();
            (path, before, now)
        })
        .filter(|(_, before, now)| before != now)
        .collect()
}

/// Undoes request `turn` of a conversation and everything after it. Returns the files put back,
/// or what failed.
pub fn restore(ctx: &Ctx, project: &Project, at: &Place, turn: i64) -> Result<Vec<String>, String> {
    let ws = Workspace::open(&project.root);
    let list = code::before(&ctx.db, &ctx.owner_id, at, turn).map_err(|e| e.to_string())?;
    let paths: Vec<&str> = list.iter().map(|(path, _)| path.as_str()).collect();
    if run::clash(at, &paths) {
        return Err(text::OTHER_SESSION.into());
    }
    let mut done = Vec::new();
    for (path, text) in list {
        match text {
            Some(t) => ws.write(&path, &t)?,
            None if ws.has_file(&path) => ws.delete(&path)?,
            None => {}
        }
        done.push(path);
    }
    let _ = code::forget_before(&ctx.db, &ctx.owner_id, at, turn);
    Ok(done)
}

/// Puts one file back to how it was before request `turn`.
pub fn restore_one(
    ctx: &Ctx,
    project: &Project,
    at: &Place,
    turn: i64,
    path: &str,
) -> Result<(), String> {
    let ws = Workspace::open(&project.root);
    let (db, me) = (&ctx.db, &ctx.owner_id);
    if run::clash(at, &[path]) {
        return Err(text::OTHER_SESSION.into());
    }
    let list = code::before(db, me, at, turn).map_err(|e| e.to_string())?;
    match list.into_iter().find(|(p, _)| p == path) {
        Some((_, Some(text))) => ws.write(path, &text)?,
        Some((_, None)) if ws.has_file(path) => ws.delete(path)?,
        Some(_) => {}
        None => return Err(text::NOTHING_TO_UNDO.into()),
    }
    let _ = code::forget_file(db, me, at, turn, path);
    Ok(())
}

/// The request that begins with entry `first`. In a conversation that was made from another one
/// its changes are still kept under the number they had there.
pub fn turn_at(all: &[code::Entry], first: i64) -> i64 {
    let ends = all.iter().find(|e| e.id > first && e.kind == Kind::Done);
    let told = ends.and_then(|e| serde_json::from_str::<serde_json::Value>(&e.meta).ok());
    let turn = told.and_then(|m| m.get("turn")?.as_i64());
    turn.filter(|t| *t > 0).map_or(first, |t| t.min(first))
}

/// Goes back to the point before entry `from`: the conversation ends there, and with `files`
/// every file it changed is as it was. Returns the words of that entry.
pub fn rewind(
    ctx: &Ctx,
    project: &Project,
    at: &Place,
    from: i64,
    files: bool,
) -> Result<String, String> {
    let (db, me) = (&ctx.db, &ctx.owner_id);
    let all = code::entries(db, me, at).map_err(|e| e.to_string())?;
    let words = all.iter().find(|e| e.id == from).map(|e| e.content.clone());
    if files {
        restore(ctx, project, at, turn_at(&all, from))?;
    }
    code::cut_talk(db, me, at, from).map_err(|e| e.to_string())?;
    Ok(words.unwrap_or_default())
}

/// Files watched while a command runs, the largest of them, and all of their text together.
const WATCHED: usize = 1500;
const WATCHED_SIZE: u64 = 400_000;
const WATCHED_ALL: usize = 16_000_000;
/// A command that adds more files than this has unpacked something, which is not undone.
const TOUCHED: usize = 300;

/// A project's files as they were: size, time and text of each.
#[derive(Debug, Clone, Default)]
pub struct Before(BTreeMap<String, Known>);

#[derive(Debug, Clone, PartialEq)]
struct Known {
    size: u64,
    at: Option<SystemTime>,
    text: Option<Arc<str>>,
}

/// Looks at the project before a command runs. Only plain folders can be watched.
pub fn look(ws: &Workspace) -> Before {
    // Files that did not change since the last look are not read again.
    static LAST: Mutex<Option<(PathBuf, Before)>> = Mutex::new(None);
    let Workspace::Dir(root) = ws else {
        return Before::default();
    };
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let known = last.take().filter(|(of, _)| of == root);
    let known = known.map(|(_, b)| b).unwrap_or_default();
    let mut room = WATCHED_ALL;
    let now = scan(ws, |path, size, at| {
        if size > WATCHED_SIZE || size as usize > room {
            return None;
        }
        room -= size as usize;
        match known.0.get(path) {
            Some(k) if at.is_some() && k.size == size && k.at == at => k.text.clone(),
            _ => ws.read(path).ok().map(Arc::from),
        }
    });
    *last = Some((root.clone(), now.clone()));
    now
}

fn scan(
    ws: &Workspace,
    mut text: impl FnMut(&str, u64, Option<SystemTime>) -> Option<Arc<str>>,
) -> Before {
    let Workspace::Dir(root) = ws else {
        return Before::default();
    };
    let files = ws.files(WATCHED).unwrap_or_default();
    let known = files.into_iter().map(|(path, size)| {
        let at = std::fs::metadata(root.join(&path))
            .and_then(|m| m.modified())
            .ok();
        let text = text(&path, size, at);
        (path, Known { size, at, text })
    });
    Before(known.collect())
}

/// Remembers, for request `turn`, every file that differs from `before`, but for those that
/// are `theirs`. Returns their paths.
pub fn keep_changed(
    ctx: &Ctx,
    at: &Place,
    turn: i64,
    ws: &Workspace,
    before: &Before,
    theirs: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut changed = changed(ws, before);
    changed.retain(|(path, _)| !theirs(path));
    for (path, text) in &changed {
        let (db, me) = (&ctx.db, &ctx.owner_id);
        let _ = code::keep_before(db, me, at, turn, path, text.as_deref());
    }
    let _ = code::trim_before(&ctx.db, &ctx.owner_id, at, KEPT);
    changed.into_iter().map(|(path, _)| path).collect()
}

/// Files that differ from `before`, with their text then; `None` when they are new. A file
/// whose old text is unknown is left out, because it could not be put back.
fn changed(ws: &Workspace, before: &Before) -> Vec<(String, Option<String>)> {
    let now = scan(ws, |_, _, _| None);
    let full = before.0.len() >= WATCHED || now.0.len() >= WATCHED;
    let mut out = Vec::new();
    for (path, k) in &now.0 {
        match before.0.get(path) {
            Some(b) if b.size == k.size && b.at == k.at => {}
            Some(b) => {
                let same = b.text.is_some() && ws.read(path).ok().as_deref() == b.text.as_deref();
                if let Some(t) = b.text.as_ref().filter(|_| !same) {
                    out.push((path.clone(), Some(t.to_string())));
                }
            }
            // In a very large folder "new" may only mean that it was not looked at before.
            None if !full => out.push((path.clone(), None)),
            None => {}
        }
    }
    for (path, b) in &before.0 {
        if let (false, Some(t)) = (now.0.contains_key(path) || ws.has_file(path), &b.text) {
            out.push((path.clone(), Some(t.to_string())));
        }
    }
    if out.iter().filter(|(_, t)| t.is_none()).count() > TOUCHED {
        out.retain(|(_, t)| t.is_some());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_command_changed_is_found() {
        let dir = std::env::temp_dir().join(format!("aureo-undo-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let ws = Workspace::Dir(dir.clone());
        for (name, text) in [("same", "1"), ("edited", "old"), ("gone", "bye")] {
            ws.write(name, text).expect("write");
        }
        let before = look(&ws);
        assert!(changed(&ws, &before).is_empty());
        std::fs::write(dir.join("edited"), "newer").expect("edit");
        std::fs::write(dir.join("made"), "x").expect("make");
        std::fs::remove_file(dir.join("gone")).expect("remove");
        let old = |t: &str| Some(t.to_string());
        assert_eq!(
            changed(&ws, &before),
            [
                ("edited".into(), old("old")),
                ("made".into(), None),
                ("gone".into(), old("bye"))
            ]
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
