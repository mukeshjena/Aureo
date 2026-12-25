//! What is going on right now: the reply as it streams, the file being written, the plan,
//! messages waiting to be read, a change or a question waiting for an answer, and the hint to
//! start afresh.

use std::collections::HashSet;

use dioxus::prelude::*;

use super::entry::{Counts, DiffView, PathName, PlanCard};
use super::steps::{LiveShell, Typed};
use crate::agent::context::{self, window_for};
use crate::agent::protocol::{self, Step};
use crate::agent::run::{self, Decision};
use crate::config::code_strings as text;
use crate::markdown::Markdown;
use crate::state::Ctx;
use crate::storage::repos::code::{self, Entry, Kind};
use crate::storage::repos::settings;
use crate::ui::chat::thinking::Thinking;
use crate::ui::code::desk::{models, span_of, Desk};
use crate::ui::components::feedback::ask::AskCard;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::Mark;

/// Lines of the file being written that stay in view.
const TAIL: usize = 8;
/// Share of the model's memory, and number of requests, from which a fresh start is suggested.
const FULL: u64 = 60;
const MANY: usize = 30;
/// Words shorter than this say little about the topic.
const TELLING: usize = 4;

/// The file being written: its path, how many lines so far, and the newest of them.
fn writing(reply: &str) -> Option<(String, usize, String)> {
    let (path, body) = protocol::arriving(reply)?;
    let lines: Vec<&str> = body.lines().collect();
    let tail = lines[lines.len().saturating_sub(TAIL)..].join("\n");
    Some((path, lines.len(), tail))
}

/// Streams the reply. `plan` is the plan so far, from the stored history.
#[component]
pub fn Working(desk: Desk, elapsed: Signal<i64>, plan: Memo<Vec<Step>>) -> Element {
    let live = (desk.live)();
    if !live.running {
        return rsx! {};
    }
    let parsed = protocol::parse(&live.text);
    let ready: Vec<String> = parsed
        .actions
        .iter()
        .filter(|a| a.changes_files() && !live.condensing)
        .map(|a| a.target().to_string())
        .collect();
    let steps = if parsed.plan.is_empty() {
        plan()
    } else {
        parsed.plan
    };
    let prose = if live.condensing {
        String::new()
    } else {
        parsed.prose
    };
    let answering = !live.text.is_empty();
    let time = span_of(u64::try_from(elapsed()).unwrap_or_default());
    let mut draft = desk.draft;
    rsx! {
        if !live.thought.is_empty() || !prose.is_empty() {
            div { class: "msg assistant step said", key: "live-{live.step}",
                if !live.thought.is_empty() { Thinking { text: live.thought.clone(), streaming: true, answering } }
                if !prose.is_empty() { div { class: "body streaming", Markdown { text: prose, writing: true } } }
            }
        }
        // Files of this reply that are complete, and are saved when the reply ends.
        if !ready.is_empty() {
            for (i, path) in ready.into_iter().enumerate() {
                div { key: "ready-{i}", class: "step", div { class: "step-line", span { class: "step-tool", "{text::TOOL_WRITE}" } span { class: "step-title code", "{path}" } span { class: "step-side", "{text::READY}" } } }
            }
        }
        if let Some((path, count, tail)) = writing(&live.text).filter(|_| !live.condensing) {
            div { class: "step going",
                div { class: "step-line", span { class: "step-tool", "{text::TOOL_WRITE}" } span { class: "step-title code", "{path}" } span { class: "step-side", "{count} {text::LINES}" } }
                if !tail.trim().is_empty() { div { class: "step-box live-file", pre { "{tail}" } } }
            }
        }
        if let Some(command) = live.command.clone() { LiveShell { job: live.job.clone(), about: live.about.clone(), command, output: live.output.clone(), time: time.clone() } }
        if !steps.is_empty() { PlanCard { steps, live: true } }
        if !live.waits() && live.command.is_none() {
            div { class: "code-status step going", role: "status",
                // One sign moves at a time: while it thinks, that is the one beside "Thinking".
                Mark { live: live.thought.is_empty() || answering }
                span { class: "label", if live.condensing { "{text::CONDENSING}" } else { "{live.status}" } }
                span { class: "elapsed", "{time}" }
            }
        }
        for (i, words) in live.queued.iter().cloned().enumerate() {
            {
                let (a, b, again) = (desk.place(), desk.place(), words.clone());
                let gone = words.clone();
                rsx! {
                    div { class: "msg user waiting-msg", key: "q{i}",
                        div { class: "bubble", "{words}" }
                        div { class: "waiting-line",
                            small { class: "muted", "{text::QUEUED}" }
                            button { class: "icon", "aria-label": text::EDIT_QUEUED, onclick: move |_| {
                                if run::unsend(&a, i, &again) {
                                    let typed = draft.peek().trim().to_string();
                                    draft.set(if typed.is_empty() { again.clone() } else { format!("{again}\n\n{typed}") });
                                }
                            }, Icon { glyph: Glyph::Edit } }
                            button { class: "icon", "aria-label": text::DROP_QUEUED, onclick: move |_| { run::unsend(&b, i, &gone); }, Icon { glyph: Glyph::Close } }
                        }
                    }
                }
            }
        }
    }
}

/// The change waiting for an answer, above the message box so it cannot be missed.
#[component]
pub fn ApprovalCard(desk: Desk) -> Element {
    let pending = use_memo(move || desk.live.read().pending.clone());
    let Some(a) = pending() else {
        return rsx! {};
    };
    let answer = |d: Decision| move |_| run::answer(&desk.place(), d);
    let runs = a.op == "run";
    let mcp = a.op == "mcp";
    let title = match a.op {
        "run" if !a.preview.is_empty() => a.preview.as_str(),
        "run" => text::ASK_RUN,
        "mcp" => text::ASK_MCP,
        "write" | "append" => text::ASK_WRITE,
        "delete" => text::ASK_DELETE,
        "move" => text::ASK_MOVE,
        "mkdir" => text::ASK_MKDIR,
        _ => text::ASK_EDIT,
    };
    rsx! {
        div { class: "approval", role: "alertdialog", "aria-label": "{title} {a.path}",
            div { class: "approval-head",
                strong { "{title}" }
                if !runs { PathName { path: a.path.clone() } }
                if a.added + a.removed > 0 { Counts { added: a.added as u64, removed: a.removed as u64 } }
            }
            if runs {
                pre { class: "ask-command", tabindex: "0", Typed { command: a.path.clone() } }
                p { class: "muted ask-hint", "{text::ASK_RUN_HINT}" }
            } else if mcp {
                pre { class: "ask-command", tabindex: "0", "{a.preview}" }
            } else if !a.preview.is_empty() {
                DiffView { diff: a.preview.clone() }
            }
            div { class: "approval-actions",
                button { class: "outline", onclick: answer(Decision::Reject), "{text::REJECT}" }
                button { class: "outline", title: if runs || mcp { text::ALWAYS_THIS } else { text::AUTO_HINT }, onclick: answer(Decision::AllowAll), "{text::ALLOW_ALL}" }
                button { class: "primary", onclick: answer(Decision::Allow), "{text::ALLOW}" }
            }
        }
    }
}

/// The open question of the model, above the message box like a change to approve.
#[component]
pub fn QuestionCard(desk: Desk) -> Element {
    let asked = use_memo(move || desk.live.read().question.clone());
    let Some(asked) = asked() else {
        return rsx! {};
    };
    let number = asked.number;
    rsx! {
        div { class: "asking", role: "region", "aria-live": "polite",
            AskCard { key: "{number}", question: asked.question,
                on_answer: move |words: Option<String>| run::reply(&desk.place(), number, words) }
        }
    }
}

/// Says once per conversation that a new topic is cheaper in a new one.
#[component]
pub fn LongHint(
    ctx: Ctx,
    desk: Desk,
    entries: Memo<Vec<Entry>>,
    on_new: EventHandler<()>,
) -> Element {
    let key = format!("code.hint.{}", desk.place().key());
    let mut dismissed = use_signal({
        let (ctx, key) = (ctx.clone(), key.clone());
        move || settings::get_bool(&ctx.db, &ctx.owner_id, &key, false)
    });
    let worth = use_memo({
        let ctx = ctx.clone();
        move || {
            let project = code::get(&ctx.db, &ctx.owner_id, &desk.id.peek());
            let active = project.and_then(|p| models(&ctx, &p).1);
            let window = active.as_ref().map_or(0, |p| window_for(&ctx, p));
            let taken = context::tokens(&entries.read(), ctx.cfg.estimator.chars_per_token);
            let used = taken * 100 / u64::from(window.max(1));
            worth_a_new_one(used, &entries.read(), &desk.draft.read())
        }
    });
    if dismissed() || !worth() {
        return rsx! {};
    }
    let mut dismiss = move || {
        let _ = settings::set(&ctx.db, &ctx.owner_id, &key, "1");
        dismissed.set(true);
    };
    let mut again = dismiss.clone();
    rsx! {
        div { class: "new-hint", role: "status",
            span { class: "grow", "{text::NEW_HINT}" }
            button { class: "outline", onclick: move |_| { again(); on_new.call(()); }, "{text::NEW_TALK}" }
            button { class: "icon", "aria-label": text::DISMISS, title: text::DISMISS, onclick: move |_| dismiss(), Icon { glyph: Glyph::Close } }
        }
    }
}

fn telling(words: &str) -> impl Iterator<Item = String> + '_ {
    words
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= TELLING)
        .map(str::to_lowercase)
}

/// Whether `new` shares no telling word with what was asked before. Too little to go by
/// counts as related.
fn unrelated(new: &str, earlier: &[&str]) -> bool {
    let known: HashSet<String> = earlier.iter().flat_map(|e| telling(e)).collect();
    let mine: Vec<String> = telling(new).collect();
    mine.len() >= TELLING && !known.is_empty() && !mine.iter().any(|w| known.contains(w))
}

/// Whether a fresh conversation would serve better: `used` is the share of the model's memory
/// taken, and `typed` the message being written, if any.
pub fn worth_a_new_one(used: u64, entries: &[Entry], typed: &str) -> bool {
    let mut asked: Vec<&str> = entries
        .iter()
        .filter(|e| e.kind == Kind::User && !e.is_model_note())
        .map(|e| e.content.as_str())
        .collect();
    if asked.len() >= MANY {
        return true;
    }
    let newest = match typed.trim() {
        "" => asked.pop().unwrap_or_default(),
        typed => typed,
    };
    used > FULL && unrelated(newest, &asked)
}

#[cfg(test)]
mod tests {
    use super::{unrelated, writing};

    #[test]
    fn a_new_topic_is_told_from_more_of_the_same() {
        let earlier = ["Build a shop with a cart", "Make the cart remember items"];
        assert!(unrelated(
            "Write python that renames photos by date",
            &earlier
        ));
        assert!(!unrelated(
            "Now the cart should show totals there",
            &earlier
        ));
        // A short remark says nothing about the topic.
        assert!(!unrelated("yes, do that", &earlier));
    }

    #[test]
    fn the_file_on_its_way_is_shown_by_its_newest_lines() {
        assert_eq!(writing("Just words."), None);
        let body: String = (1..=20).map(|i| format!("l{i}\n")).collect();
        let (path, count, tail) =
            writing(&format!("Ok.\n<aureo:write path=\"a/b.js\">\n{body}")).expect("writing");
        assert_eq!((path.as_str(), count), ("a/b.js", 20));
        assert!(tail.starts_with("l13") && tail.ends_with("l20"));
    }
}
