//! A command in the background: that it runs and for how long, later how it ended, and its
//! output as it comes.

use std::time::Duration;

use dioxus::prelude::*;

use super::data::{JobEnd, JobNote};
use super::{end_of, without_verb, Body, StepRow, Typed, LIVE};
use crate::agent::jobs::{self, files, Ender, JobRow};
use crate::config::code_strings as text;
use crate::state::now_secs;
use crate::storage::repos::code::Place;
use crate::ui::code::desk::{span_of, Desk};
use crate::ui::components::icon::{Glyph, Icon};

/// How often new output is looked for.
const LOOK: Duration = Duration::from_millis(700);
/// Bytes of the newest output that are read for it.
const READ: usize = 6_000;

/// The jobs of the conversation on screen.
pub type Jobs = Signal<Vec<JobRow>>;

/// The jobs of a conversation, kept up to date.
pub fn use_jobs(at: &Place) -> Jobs {
    let first = at.clone();
    let mut rows = use_signal(move || jobs::rows(&first));
    let at = at.clone();
    use_future(move || {
        let at = at.clone();
        async move {
            let mut changes = jobs::changes();
            loop {
                let now = jobs::rows(&at);
                if *rows.peek() != now {
                    rows.set(now);
                }
                if changes.changed().await.is_err() {
                    break;
                }
            }
        }
    });
    rows
}

/// How it ended, for the screen.
fn stored(row: &JobRow) -> Option<JobEnd> {
    row.end.map(|e| JobEnd {
        code: e.code.map(i64::from),
        secs: e.secs,
        by: match e.by {
            Ender::Itself => "itself",
            Ender::Agent => "agent",
            Ender::Person => "person",
            Ender::Again => "again",
        }
        .to_string(),
    })
}

/// How a job stands: the look of its dot, and the words beside it.
fn state_of(end: Option<&JobEnd>) -> (&'static str, String) {
    let Some(end) = end else {
        return ("on", text::STILL_RUNNING.to_string());
    };
    let time = span_of(end.secs);
    match (end.by.as_str(), end.code) {
        ("itself", Some(0)) => ("ok", format!("{} \u{b7} {time}", text::JOB_DONE)),
        ("itself", Some(c)) => ("failed", format!("{} {c} \u{b7} {time}", text::EXIT)),
        ("itself", None) => ("failed", format!("{} \u{b7} {time}", text::JOB_NO_CODE)),
        ("again", _) => ("skipped", text::JOB_AGAIN.to_string()),
        ("closed", _) => ("skipped", text::JOB_CLOSED.to_string()),
        _ => ("skipped", format!("{} \u{b7} {time}", text::WAS_STOPPED)),
    }
}

/// The time since something began, counting.
#[component]
fn Clock(since: i64) -> Element {
    let mut now = use_signal(now_secs);
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            now.set(now_secs());
        }
    });
    let secs = u64::try_from(now() - since).unwrap_or_default();
    rsx! { "{span_of(secs)}" }
}

/// The newest output. While the job runs it is kept up to date; give it another key at the end.
#[component]
fn JobOutput(name: String, file: String, running: bool) -> Element {
    let look = move || {
        let new = jobs::newest(&name, READ).or_else(|| files::tail(&file, READ as u64));
        end_of(&new.unwrap_or_default(), LIVE)
    };
    let mut out = use_signal(look.clone());
    use_future(move || {
        let look = look.clone();
        async move {
            if !running {
                return;
            }
            loop {
                tokio::time::sleep(LOOK).await;
                let now = look();
                if *out.peek() != now {
                    out.set(now);
                }
            }
        }
    });
    let empty = out.read().trim().is_empty();
    rsx! {
        if empty {
            p { class: "job-quiet muted", if running { "{text::JOB_QUIET}" } else { "{text::JOB_SILENT}" } }
        } else {
            pre { class: "newest", tabindex: "0", "{out}" }
        }
    }
}

/// What can be done with a job: opening where it answers, all of its output, ending it.
#[component]
fn JobFoot(name: String, file: String, url: String, running: bool, desk: Desk) -> Element {
    let mut page = desk.page;
    rsx! {
        div { class: "cmd-foot job-foot",
            if running && !url.is_empty() {
                button { class: "primary", title: "{url}", onclick: move |_| desk.show(url.clone()), Icon { glyph: Glyph::Play } "{text::OPEN}" }
            }
            if !file.is_empty() {
                button { class: "outline", onclick: move |_| { page.sheet.set(None); desk.open_file(file.clone()); }, "{text::OUTPUT}" }
            }
            if running {
                button { class: "outline", onclick: move |_| jobs::stop(&name), "{text::END}" }
            }
        }
    }
}

/// Its row in the conversation.
#[component]
pub fn JobStep(row: StepRow, desk: Desk) -> Element {
    let list = use_context::<Jobs>();
    let Some(JobNote { name, file, end }) = row.job.clone() else {
        return rsx! {};
    };
    let known = list.read().iter().find(|r| r.name == name).cloned();
    // A job the app does not know, and whose end was never told, ended when the app did.
    let end = match &known {
        Some(r) => stored(r),
        // The list on screen is a moment behind.
        None if jobs::is_known(&name) => end,
        None => end.or(Some(JobEnd {
            code: None,
            secs: 0,
            by: "closed".into(),
        })),
    };
    let running = end.is_none();
    let (class, words) = state_of(end.as_ref());
    let mut open = use_signal(|| false);
    let command = match &row.body {
        Body::Shell { command, .. } => command.clone(),
        _ => String::new(),
    };
    let url = known.as_ref().and_then(|r| r.url.clone());
    let url = url.or(row.left.clone()).unwrap_or_default();
    rsx! {
        div { class: "step job {class}",
            button { class: "step-line", "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                span { class: "step-tool", "{row.tool}" }
                span { class: if row.code { "step-title code" } else { "step-title" }, "{row.title}" }
                span { class: if class == "failed" { "step-side step-bad" } else { "step-side" },
                    match known.as_ref().filter(|_| running) {
                        Some(r) => rsx! { Clock { since: r.since } },
                        None => rsx! { "{words}" },
                    }
                }
                span { class: "step-turn", Icon { glyph: Glyph::Chevron } }
            }
            if open() {
                div { class: "step-box",
                    div { class: "cmd-head", Typed { command } }
                    for on in [running] {
                        JobOutput { key: "{on}", name: name.clone(), file: file.clone(), running: on }
                    }
                }
            }
            if running || open() { JobFoot { name, file, url, running, desk } }
        }
    }
}

/// The same in the list of all jobs, always unfolded while it runs.
#[component]
pub fn JobCard(job: JobRow, desk: Desk) -> Element {
    let end = stored(&job);
    let running = end.is_none();
    let (class, words) = state_of(end.as_ref());
    let mut open = use_signal(|| running);
    let title = without_verb(&job.title);
    rsx! {
        section { class: "job-card {class}",
            button { class: "job-head", "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                i { class: "job-dot", "aria-hidden": "true" }
                span { class: "job-title", "{title}" }
                span { class: "step-side", if running { Clock { since: job.since } } else { "{words}" } }
                span { class: "step-turn", Icon { glyph: Glyph::Chevron } }
            }
            if open() {
                div { class: "step-box",
                    div { class: "cmd-head", Typed { command: job.line.clone() } }
                    for on in [running] {
                        JobOutput { key: "{on}", name: job.name.clone(), file: job.file.clone(), running: on }
                    }
                }
                JobFoot { name: job.name.clone(), file: job.file.clone(), url: job.url.clone().unwrap_or_default(), running, desk }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_end_is_said_in_a_few_words() {
        let end = |code: Option<i64>, by: &str| JobEnd {
            code,
            secs: 65,
            by: by.into(),
        };
        assert_eq!(state_of(None).0, "on");
        let said = |code, by: &str| state_of(Some(&end(code, by)));
        assert_eq!(
            said(Some(0), "itself"),
            ("ok", "Finished \u{b7} 1 min 5 s".into())
        );
        assert_eq!(
            said(Some(2), "itself"),
            ("failed", "Exit 2 \u{b7} 1 min 5 s".into())
        );
        assert_eq!(
            said(None, "agent"),
            ("skipped", "Stopped \u{b7} 1 min 5 s".into())
        );
        assert_eq!(said(None, "closed"), ("skipped", text::JOB_CLOSED.into()));
    }
}
