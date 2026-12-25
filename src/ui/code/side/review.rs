//! Looking through what was changed, file by file, with the choice to keep it or put it back.

use dioxus::prelude::*;

use crate::agent::edit::diff;
use crate::agent::{undo, workspace::Workspace};
use crate::config::{code_strings as text, work_strings as words};
use crate::state::Ctx;
use crate::storage::repos::code::{self, Place};
use crate::ui::code::desk::Desk;
use crate::ui::code::session::blocks::{blocks, Block};
use crate::ui::code::session::entry::{Ask, Counts, DiffView, PathName};
use crate::ui::components::feedback::skeleton::{Shape, Skeleton};
use crate::ui::components::file_icon::FileIcon;
use crate::ui::components::icon::{Glyph, Icon};

/// Files that start unfolded.
const OPEN: usize = 4;

#[derive(Clone, PartialEq)]
struct Row {
    path: String,
    added: u64,
    removed: u64,
    diff: String,
    /// It is there now and can be opened.
    there: bool,
}

/// What differs now from how it was before request `turn`.
fn since(ctx: &Ctx, at: &Place, turn: i64) -> Vec<Row> {
    let Some(p) = code::get(&ctx.db, &ctx.owner_id, &at.project) else {
        return Vec::new();
    };
    let ws = Workspace::open(&p.root);
    undo::changes(ctx, at, turn, &ws)
        .into_iter()
        .map(|(path, before, now)| {
            let d = diff(
                before.as_deref().unwrap_or_default(),
                now.as_deref().unwrap_or_default(),
            );
            Row {
                path,
                added: d.added as u64,
                removed: d.removed as u64,
                diff: d.text,
                there: now.is_some(),
            }
        })
        .collect()
}

/// What one request changed, as it was noted when it ended.
fn of_one(ctx: &Ctx, at: &Place, turn: i64) -> Vec<Row> {
    let all = code::entries(&ctx.db, &ctx.owner_id, at).unwrap_or_default();
    let found = blocks(&all, false).into_iter().find_map(|(_, b)| match b {
        Block::Finish(f) if f.turn == turn => Some(f),
        _ => None,
    });
    let files = found.map(|f| f.files).unwrap_or_default();
    let mine = files.into_iter().filter(|c| c.ok && !c.undone);
    mine.map(|c| Row {
        there: !matches!(c.op.as_str(), "delete" | "deleted"),
        path: c.path,
        added: c.added,
        removed: c.removed,
        diff: c.diff,
    })
    .collect()
}

/// A line of a change that was tapped: its file, its number there and its words.
type Marked = (String, usize, String);

/// Longest part of a line that is quoted.
const QUOTED: usize = 160;

/// The marked lines for the message box, file by file.
fn quote(mut lines: Vec<Marked>) -> String {
    lines.sort();
    let mut out = String::new();
    let mut last = String::new();
    for (path, _, line) in lines {
        if path != last {
            out.push_str(&format!("{path}\n"));
            last = path;
        }
        let words: String = line.chars().take(QUOTED).collect();
        out.push_str(&format!("> {}\n", words.trim_end()));
    }
    out
}

/// "1 line" or "3 lines".
fn count_of(lines: usize) -> String {
    let word = match lines {
        1 => words::REVIEW_LINE,
        _ => words::REVIEW_LINES,
    };
    format!("{lines} {word}")
}

#[component]
fn One(
    row: Row,
    first: bool,
    turn: i64,
    desk: Desk,
    mut marked: Signal<Vec<Marked>>,
    on_ask: EventHandler<Ask>,
) -> Element {
    let mut open = use_signal(|| first);
    let mut sure = use_signal(|| false);
    let (path, back) = (row.path.clone(), row.path.clone());
    let busy = desk.live.read().running;
    let mine = marked.read();
    let mine = mine.iter().filter(|m| m.0 == row.path).map(|m| m.1);
    let mine: Vec<usize> = mine.collect();
    let of = row.path.clone();
    let tap = move |(at, line): (usize, String)| {
        let mut all = marked.write();
        match all.iter().position(|m| m.0 == of && m.1 == at) {
            Some(there) => {
                all.remove(there);
            }
            None => all.push((of.clone(), at, line)),
        }
    };
    rsx! {
        section { class: "review-file",
            div { class: "review-row",
                button { class: "review-main", "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                    FileIcon { name: row.path.clone() }
                    PathName { path: row.path.clone() }
                    Counts { added: row.added, removed: row.removed }
                }
                if row.there { button { class: "icon", "aria-label": "{text::OPEN_FILE} {row.path}", title: text::OPEN_FILE, onclick: move |_| desk.open_file(path.clone()), Icon { glyph: Glyph::Eye } } }
                button { class: if sure() { "review-back sure" } else { "icon review-back" }, disabled: busy, "aria-label": "{words::REVERT_FILE} {row.path}", title: words::REVERT_FILE, onclick: move |_| {
                        if sure() { on_ask.call(Ask::Revert(turn, back.clone())); } else { sure.set(true); }
                    }, if sure() { "{words::REVERT_SURE}" } else { Icon { glyph: Glyph::RotateLeft } } }
            }
            if open() && !row.diff.is_empty() { DiffView { diff: row.diff.clone(), marked: mine, on_line: tap } }
        }
    }
}

#[component]
pub fn ReviewPane(
    ctx: Ctx,
    turn: i64,
    /// Everything since that request, and not only what it did itself.
    all: bool,
    /// Raised when the conversation changed.
    news: u32,
    desk: Desk,
    /// The first request that waits for a decision.
    waits: Option<i64>,
    on_ask: EventHandler<Ask>,
) -> Element {
    let mut nav = desk.page;
    let mut marked = use_signal(Vec::<Marked>::new);
    let mut told = use_reactive((&turn, &all, &news), |x| x);
    let mut other = use_reactive((&turn, &all, &news), |x| x);
    use_effect(move || {
        // Other changes have other lines.
        let _ = other();
        marked.set(Vec::new());
    });
    let list = use_resource(move || {
        let ((turn, all, _), ctx, at) = (told(), ctx.clone(), desk.place());
        async move {
            let read = move || {
                if all {
                    since(&ctx, &at, turn)
                } else {
                    of_one(&ctx, &at, turn)
                }
            };
            tokio::task::spawn_blocking(read).await.unwrap_or_default()
        }
    });
    let rows = list.read().clone();
    let count = |f: fn(&Row) -> u64| rows.iter().flatten().map(f).sum::<u64>();
    let (added, removed) = (count(|r| r.added), count(|r| r.removed));
    rsx! {
        div { class: "cover", role: "dialog", "aria-label": words::REVIEW_TITLE,
            header { class: "cover-head",
                button { class: "icon", "aria-label": text::CLOSE, onclick: move |_| nav.cover.set(None), Icon { glyph: Glyph::Close } }
                strong { class: "cover-title", "{words::REVIEW_TITLE}" }
                Counts { added, removed }
            }
            div { class: "cover-body",
                match rows {
                    None => rsx! { Skeleton { rows: 10, shape: Shape::Code } },
                    Some(l) if l.is_empty() => rsx! { p { class: "muted center", "{words::NOTHING_LEFT}" } },
                    Some(l) => rsx! {
                        p { class: "muted review-hint", "{words::REVIEW_HINT}" }
                        for (i, r) in l.into_iter().enumerate() {
                            One { key: "{r.path}", first: i < OPEN, row: r, turn, desk, marked, on_ask }
                        }
                    },
                }
            }
            if !marked.read().is_empty() {
                footer { class: "cover-foot",
                    button { class: "outline", onclick: move |_| marked.set(Vec::new()), "{words::REVIEW_CLEAR}" }
                    button { class: "primary", onclick: move |_| { desk.add(&quote(marked.take())); nav.cover.set(None); }, "{words::REVIEW_ASK} {count_of(marked.read().len())}" }
                }
            } else if let Some(first) = waits.filter(|_| all) {
                footer { class: "cover-foot",
                    button { class: "outline", onclick: move |_| { nav.cover.set(None); on_ask.call(Ask::Undo(first)); }, "{words::REJECT_ALL}" }
                    button { class: "primary", onclick: move |_| { nav.cover.set(None); on_ask.call(Ask::Accept); }, "{words::ACCEPT_ALL}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn marked_lines_are_quoted_in_the_order_of_the_file() {
        let line = |p: &str, n, w: &str| (p.to_string(), n, w.to_string());
        let lines = vec![
            line("b.css", 1, "+x"),
            line("a.js", 9, "-two "),
            line("a.js", 2, "+one"),
        ];
        assert_eq!(quote(lines), "a.js\n> +one\n> -two\nb.css\n> +x\n");
    }
}
