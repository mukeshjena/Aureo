//! The agent's steps as a timeline: a dot, the tool, what it was for, and how it went. A tap
//! shows the details; a step that failed shows them by itself until the work is done.

mod data;
mod job;
mod read;

use dioxus::prelude::*;

use super::entry::{Counts, DiffView};
use crate::agent::jobs;
use crate::config::code_strings as text;
use crate::markdown::Markdown;
use crate::state::session::Page;
use crate::terminal::session;
use crate::ui::chat::thinking::looked::Sites;
use crate::ui::code::desk::Desk;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::terminal::use_sessions;
pub use data::{job_of, step, Body, StepRow};
use data::{parts, without_verb, Side};
pub use job::{use_jobs, JobCard, Jobs};

/// Lines in view while a command runs, and of a finished one before "Show more".
const LIVE: usize = 10;
const FIRST: usize = 8;
/// Files of a command named below its line.
const SHOWN_FILES: usize = 4;
/// Instructions that are read like a file, but are none.
const SKILL: &str = "skill:";

/// The last `keep` lines.
fn end_of(printed: &str, keep: usize) -> String {
    let lines: Vec<&str> = printed.trim_end().lines().collect();
    lines[lines.len().saturating_sub(keep)..].join("\n")
}

/// A command as typed, its programs standing out.
#[component]
pub fn Typed(command: String) -> Element {
    rsx! {
        code { class: "cmd-line", span { class: "sign", "aria-hidden": "true", "$" }
            for (i, (name, words)) in parts(&command).into_iter().enumerate() {
                if name { b { key: "{i}", "{words}" } } else { span { key: "{i}", "{words}" } }
            }
        }
    }
}

/// Output, cut to a few lines until all of it is asked for. Of a failure the end counts.
#[component]
pub fn Printed(printed: String, end: bool) -> Element {
    let mut all = use_signal(|| false);
    let lines = printed.trim_end().lines().count();
    let shown = match (all(), end) {
        (true, _) => printed.trim_end().to_string(),
        (_, true) => end_of(&printed, FIRST * 2),
        _ => printed.lines().take(FIRST).collect::<Vec<_>>().join("\n"),
    };
    let more = lines > if end { FIRST * 2 } else { FIRST };
    rsx! {
        if !shown.trim().is_empty() { pre { tabindex: "0", "{shown}" } }
        if more {
            button { class: "cmd-more", "aria-expanded": "{all()}", onclick: move |_| all.set(!all()),
                if all() { "{text::SHOW_LESS}" } else { "{text::SHOW_MORE}" }
                span { class: "fold", Icon { glyph: Glyph::ChevronDown } }
            }
        }
    }
}

/// The command that is running now, with the newest of what it prints. One of the agent has the
/// name of its `job`, and can be sent to the background.
#[component]
pub fn LiveShell(
    about: String,
    command: String,
    output: String,
    time: String,
    #[props(default)] job: String,
) -> Element {
    let newest = end_of(&output, LIVE);
    let title = if about.is_empty() {
        command.lines().next().unwrap_or_default().to_string()
    } else {
        without_verb(&about)
    };
    rsx! {
        div { class: "step going", role: "status",
            div { class: "step-line", span { class: "step-tool", "{text::TOOL_RUN}" } span { class: "step-title", "{title}" } span { class: "step-side", "{time}" } }
            div { class: "step-box",
                div { class: "cmd-head", Typed { command } }
                if !newest.trim().is_empty() { pre { class: "newest", "{newest}" } }
            }
            if !job.is_empty() {
                div { class: "cmd-foot job-foot",
                    button { class: "outline", onclick: move |_| jobs::push(&job), Icon { glyph: Glyph::ArrowDown } "{text::TO_BACKGROUND}" }
                }
            }
        }
    }
}

/// One step, in the way that suits it.
#[component]
pub fn AnyStep(row: StepRow, desk: Desk) -> Element {
    if row.job.is_some() {
        return rsx! { job::JobStep { row, desk } };
    }
    match row
        .file
        .clone()
        .filter(|p| row.tool == text::TOOL_READ && !p.starts_with(SKILL))
    {
        Some(path) => rsx! { read::ReadStep { row, path, desk } },
        None => rsx! { StepView { row, desk } },
    }
}

/// One finished step.
#[component]
pub fn StepView(row: StepRow, desk: Desk) -> Element {
    let failed = matches!(&row.side, Side::Failed(s) if ![text::WAS_REJECTED, text::WAS_SKIPPED, text::WAS_STOPPED].contains(&s.as_str()));
    // What the person answered is in view without a tap.
    let answered = row.tool == text::TOOL_ASK;
    let shows = answered || (failed && !row.past && matches!(row.body, Body::Shell { .. }));
    let mut tapped = use_signal(|| None::<bool>);
    let open = tapped().unwrap_or(shows);
    let unfolds = row.body != Body::Nothing || !row.why.is_empty();
    let class = match (&row.side, row.left.is_some()) {
        (_, true) => "step runs",
        (Side::Failed(_), _) if failed && row.past => "step failed past",
        (Side::Failed(_), _) if failed => "step failed",
        (Side::Failed(_), _) => "step skipped",
        _ => "step ok",
    };
    let file = row.file.clone();
    rsx! {
        div { class,
            button { class: "step-line", disabled: !unfolds, "aria-expanded": "{open}", onclick: move |_| tapped.set(Some(!open)),
                span { class: "step-tool", "{row.tool}" }
                span { class: if row.code { "step-title code" } else { "step-title" }, "{row.title}"
                    if !row.folder.is_empty() { small { "{row.folder}" } }
                }
                match &row.side {
                    Side::Nothing => rsx! {},
                    Side::Said(s) => rsx! { span { class: "step-side", "{s}" } },
                    Side::Counts(a, r) => rsx! { span { class: "step-side", Counts { added: *a, removed: *r } } },
                    Side::Failed(s) => rsx! { span { class: "step-side step-bad", "{s}" } },
                }
                if unfolds { span { class: "step-turn", Icon { glyph: Glyph::Chevron } } }
            }
            if open {
                div { class: "step-box",
                    match row.body.clone() {
                        Body::Shell { command, printed } => rsx! {
                            div { class: "cmd-head", Typed { command } }
                            Printed { printed, end: failed }
                        },
                        Body::Diff(diff) => rsx! { DiffView { diff } },
                        Body::Plain(printed) => rsx! { Printed { printed, end: false } },
                        Body::Words(words) => rsx! { div { class: "step-words", Markdown { text: words } } },
                        Body::Sites(urls) => rsx! { div { class: "step-sites", Sites { urls } } },
                        Body::Nothing => rsx! {},
                    }
                    if !row.why.is_empty() { p { class: "cmd-why", "{row.why}" } }
                    if let Some(path) = file.filter(|p| !p.is_empty()) {
                        button { class: "cmd-more", onclick: move |_| desk.open_file(path.clone()), "{text::OPEN_FILE}" }
                    }
                }
            }
            if !row.wrote.is_empty() {
                div { class: "step-files",
                    for path in row.wrote.iter().take(SHOWN_FILES).cloned() {
                        button { key: "{path}", title: "{path}", onclick: { let path = path.clone(); move |_| desk.open_file(path.clone()) }, {short_name(&path, row.wrote.len())} }
                    }
                    if row.wrote.len() > SHOWN_FILES { span { "+{row.wrote.len() - SHOWN_FILES} {text::MORE_FILES}" } }
                }
            }
            if let (Some(url), Body::Shell { command, .. }) = (row.left.clone(), &row.body) { LeftRunning { command: command.clone(), url, desk } }
        }
    }
}

/// A program that goes on: where it answers, and what can be done with it.
#[component]
fn LeftRunning(command: String, url: String, desk: Desk) -> Element {
    let rows = use_sessions();
    let mine = (desk.id)();
    let at = rows
        .read()
        .iter()
        .find(|r| r.alive && r.title == command && r.project.as_ref() == Some(&mine))
        .map(|r| r.id);
    let short = url
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();
    let mut nav = desk.page;
    rsx! {
        div { class: "cmd-foot",
            if let Some(id) = at {
                span { class: "cmd-on", i {} if short.is_empty() { "{text::STILL_RUNNING}" } else { "{short}" } }
                if !url.is_empty() { button { class: "primary", onclick: move |_| desk.show(url.clone()), Icon { glyph: Glyph::Play } "{text::OPEN}" } }
                button { class: "outline", onclick: move |_| { nav.terminal.set(Some(id)); nav.set(Page::Terminal); }, "{text::OUTPUT}" }
                button { class: "outline", onclick: move |_| session::close(id), "{text::END}" }
            } else {
                span { class: "muted", "{text::NOT_RUNNING}" }
            }
        }
    }
}

/// Many files are shown by their names alone, so that several fit on a line.
fn short_name(path: &str, count: usize) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    if count > 2 { name } else { path }.to_string()
}

#[cfg(test)]
mod tests {
    use super::end_of;

    #[test]
    fn only_the_end_of_a_long_output_is_in_view() {
        assert_eq!(end_of("a\nb\nc\n", 2), "b\nc");
        assert_eq!(end_of("a", 2), "a");
        assert_eq!(end_of("", 2), "");
    }
}
