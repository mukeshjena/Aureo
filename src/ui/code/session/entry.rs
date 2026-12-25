//! The rows of the transcript.

use dioxus::prelude::*;

use super::blocks::{Block, Change};
use super::finish::FinishCard;
use super::steps::AnyStep;
use crate::agent::protocol::{Step, StepState};
use crate::config::{code_strings as text, work_strings};
use crate::failover::notice;
use crate::markdown::code_block::copy_to_clipboard;
use crate::markdown::Markdown;
use crate::state::session::Sheet;
use crate::ui::chat::thinking::Thinking;
use crate::ui::code::desk::Desk;
use crate::ui::components::feedback::wave::{CompactedWave, Wave};
use crate::ui::components::forms::folded::Folded;
use crate::ui::components::icon::{Glyph, Icon};

/// Shorter thoughts than this say nothing the answer does not; they are left out.
const THOUGHT_SHOWN: usize = 160;

/// What a finished request can be asked to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Undo(i64),
    Preview(Vec<String>),
    /// Leave plan mode and do the plan.
    Build,
    Continue,
    /// A new conversation with everything before this entry, and the words for its message box.
    Fork(i64, String),
    /// Back to before this entry, and with `true` the files as well.
    Rewind(i64, bool),
    /// A thumb for the request that ended with this entry.
    Vote(i64, Option<bool>),
    /// Show the changes of a request, and with `true` of all after it.
    Review(i64, bool),
    /// Keep every change made so far.
    Accept,
    /// Put one file back as it was before a request.
    Revert(i64, String),
}

/// Diff lines, coloured.
#[component]
pub fn DiffView(
    diff: String,
    /// The lines that are marked, by number.
    #[props(default)]
    marked: Vec<usize>,
    /// Lines can be marked with a tap.
    on_line: Option<EventHandler<(usize, String)>>,
) -> Element {
    rsx! {
        pre { class: if on_line.is_some() { "diff pick" } else { "diff" }, tabindex: "0",
            for (i, line) in diff.lines().enumerate() {
                span { key: "{i}", class: match line.chars().next() {
                    Some('+') => "add",
                    Some('-') => "del",
                    Some('\u{2026}') => "gap",
                    _ => "",
                }, "aria-current": marked.contains(&i).then_some("true"),
                    onclick: {
                        let line = line.to_string();
                        move |_| if let Some(tell) = on_line.filter(|_| !line.starts_with('\u{2026}')) { tell.call((i, line.clone())) }
                    },
                    "{line}" }
            }
        }
    }
}

/// "+12 −3".
#[component]
pub fn Counts(added: u64, removed: u64) -> Element {
    rsx! {
        span { class: "counts", "aria-label": "{added} added, {removed} removed",
            if added > 0 || removed == 0 { span { class: "plus", "+{added}" } }
            if removed > 0 { span { class: "minus", "\u{2212}{removed}" } }
        }
    }
}

/// A path with its folder in a quieter colour.
#[component]
pub fn PathName(path: String) -> Element {
    let (dir, name) = path
        .rsplit_once('/')
        .map_or(("", path.as_str()), |(d, n)| (d, n));
    rsx! {
        span { class: "path", title: "{path}",
            if !dir.is_empty() { span { class: "dir", "{dir}/" } }
            span { class: "base", "{name}" }
        }
    }
}

/// One change: a line that unfolds into what changed.
#[component]
pub fn ChangeRow(change: Change, desk: Desk) -> Element {
    let mut open = use_signal(|| false);
    let c = change;
    let (glyph, verb) = match c.op.as_str() {
        _ if !c.ok => (Glyph::Close, ""),
        "write" | "new" => (Glyph::File, text::DID_WRITE),
        "append" => (Glyph::Edit, text::DID_ADD),
        "delete" | "deleted" => (Glyph::Trash, text::DID_DELETE),
        "move" => (Glyph::ArrowRight, text::DID_MOVE),
        "mkdir" => (Glyph::Folder, text::DID_MKDIR),
        _ => (Glyph::Edit, text::DID_EDIT),
    };
    let unfolds = !c.diff.is_empty();
    let readable = c.ok && !matches!(c.op.as_str(), "delete" | "deleted" | "mkdir" | "move");
    let path = c.path.clone();
    rsx! {
        div { class: match (c.ok, c.undone) { (false, _) => "change failed", (_, true) => "change undone", _ => "change" },
            div { class: "change-row",
                button { class: "change-main", disabled: !unfolds, "aria-expanded": "{open()}", onclick: move |_| open.set(!open()),
                    Icon { glyph }
                    if c.ok {
                        span { class: "verb", "{verb}" }
                        PathName { path: c.path.clone() }
                    } else {
                        span { class: "said", span { "{c.note}" } if !c.why.is_empty() { small { "{c.why}" } } }
                    }
                    if c.ok && c.added + c.removed > 0 { Counts { added: c.added, removed: c.removed } }
                    if unfolds { span { class: "fold", Icon { glyph: Glyph::ChevronDown } } }
                }
                if readable {
                    button { class: "icon open-file", "aria-label": "{text::OPEN_FILE} {c.path}", title: text::OPEN_FILE, onclick: move |_| desk.open_file(path.clone()), Icon { glyph: Glyph::Eye } }
                }
            }
            if open() { DiffView { diff: c.diff.clone() } }
        }
    }
}

/// What trying the pages showed.
#[component]
pub fn TestedLine(pressed: u64, faults: u64, which: Vec<String>) -> Element {
    let mut open = use_signal(|| false);
    let buttons = match pressed {
        0 => String::new(),
        1 => format!(" \u{b7} 1 {}", text::PRESSED_ONE),
        n => format!(" \u{b7} {n} {}", text::PRESSED),
    };
    let problems = if faults == 1 {
        text::PROBLEM
    } else {
        text::PROBLEMS
    };
    if faults == 0 {
        return rsx! {
            div { class: "tested", Icon { glyph: Glyph::Check } span { "{text::TESTED_OK}{buttons}" } }
        };
    }
    rsx! {
        button { class: "tested bad", disabled: which.is_empty(), "aria-expanded": "{open()}", onclick: move |_| open.set(!open()),
            Icon { glyph: Glyph::Close }
            span { "{text::TESTED_BAD} {faults} {problems}" }
            if !which.is_empty() { span { class: "fold", Icon { glyph: Glyph::ChevronDown } } }
        }
        if open() {
            ul { class: "tested-list",
                for (i, line) in which.iter().enumerate() { li { key: "{i}", "{line}" } }
            }
        }
    }
}

/// The steps with their state.
#[component]
pub fn PlanCard(steps: Vec<Step>, live: bool) -> Element {
    let mut open = use_signal(|| true);
    let done = steps.iter().filter(|s| s.state == StepState::Done).count();
    let all = steps.len();
    rsx! {
        section { class: "plan", "aria-label": text::PLAN,
            button { class: "plan-head", "aria-expanded": "{open()}", onclick: move |_| open.set(!open()),
                Icon { glyph: Glyph::Tasks }
                strong { "{text::PLAN}" }
                span { class: "muted", "{done}/{all}" }
                span { class: "fold", Icon { glyph: Glyph::ChevronDown } }
            }
            if open() {
                ol {
                    for (i, s) in steps.iter().enumerate() {
                        li { key: "{i}", class: match s.state {
                                StepState::Done => "done",
                                StepState::Now if live => "now",
                                _ => "",
                            },
                            span { class: "tick", if s.state == StepState::Done { Icon { glyph: Glyph::Check } } }
                            span { {s.text.replace('`', "")} }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn BlockView(
    block: Block,
    last: bool,
    busy: bool,
    desk: Desk,
    on_ask: EventHandler<Ask>,
) -> Element {
    match block {
        Block::User { id, words } => {
            let copy = words.clone();
            let mut draft = desk.draft;
            let again = words.clone();
            rsx! {
                div { class: "msg user",
                    div { class: "bubble", Folded { text: words } }
                    div { class: "bubble-actions",
                        button { class: "icon", "aria-label": text::COPY_MESSAGE, title: text::COPY_MESSAGE, onclick: move |_| { copy_to_clipboard(&copy); crate::ui::copied(); }, Icon { glyph: Glyph::Copy } }
                        button { class: "icon", "aria-label": text::REUSE, title: text::REUSE, onclick: move |_| draft.set(again.clone()), Icon { glyph: Glyph::Edit } }
                        button { class: "icon", disabled: busy, "aria-label": work_strings::REWIND, title: work_strings::REWIND, onclick: move |_| desk.sheet(Sheet::CodePoint(id)), Icon { glyph: Glyph::RotateLeft } }
                    }
                }
            }
        }
        Block::Text { prose, thought, .. } => rsx! {
            div { class: "msg assistant step said",
                if thought.len() >= THOUGHT_SHOWN { Thinking { text: thought, streaming: false, answering: true } }
                div { class: "body", Markdown { text: prose } }
            }
        },
        Block::Step(row) => rsx! { AnyStep { row, desk } },
        Block::Plan(steps) => rsx! { PlanCard { steps, live: false } },
        Block::Note(note) => rsx! { div { class: "code-note", "{note}" } },
        Block::Model(line) => rsx! { Wave { text: notice::short(&line) } },
        Block::Summary {
            words,
            auto,
            from,
            to,
        } => rsx! { CompactedWave { auto, from, to, summary: words } },
        Block::Finish(finish) => rsx! { FinishCard { finish, last, busy, desk, on_ask } },
    }
}
