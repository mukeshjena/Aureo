//! Commands in the background: the line over the message box that says how many run, and the
//! popup with each of them.

use dioxus::prelude::*;

use super::desk::Desk;
use super::session::steps::{use_jobs, JobCard, Jobs};
use crate::agent::jobs::{self, JobRow};
use crate::config::code_strings as text;
use crate::state::session::Sheet;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::SheetFrame;

/// "2 commands running in the background".
fn count(running: usize) -> String {
    let words = if running == 1 {
        text::JOB_LINE
    } else {
        text::JOBS_RUNNING
    };
    format!("{running} {words}")
}

/// Shown while something runs; opens the list.
#[component]
pub fn JobsLine(desk: Desk) -> Element {
    let list = use_context::<Jobs>();
    let running = use_memo(move || list.read().iter().filter(|j| j.end.is_none()).count());
    if running() == 0 {
        return rsx! {};
    }
    rsx! {
        div { class: "jobs-row",
            button { class: "jobs-line", "aria-haspopup": "dialog", onclick: move |_| desk.sheet(Sheet::CodeJobs),
                i { class: "job-dot", "aria-hidden": "true" }
                span { "{count(running())}" }
                Icon { glyph: Glyph::Chevron }
            }
            button { class: "jobs-stop", "aria-label": text::STOP_JOBS, title: text::STOP_JOBS, onclick: move |_| stop_all(&list.peek()),
                Icon { glyph: Glyph::Stop } "{text::STOP}"
            }
        }
    }
}

fn stop_all(list: &[JobRow]) {
    for job in list.iter().filter(|j| j.end.is_none()) {
        jobs::stop(&job.name);
    }
}

/// The running ones first, then those that ended, the newest of each on top.
fn in_order(mut list: Vec<JobRow>) -> Vec<JobRow> {
    list.reverse();
    list.sort_by_key(|j| j.end.is_some());
    list
}

#[component]
pub fn JobsSheet(desk: Desk) -> Element {
    let list = use_jobs(&desk.place());
    let rows = in_order(list());
    rsx! {
        SheetFrame { page: desk.page, title: text::JOBS_TITLE.to_string(), wide: true,
            div { class: "jobs-list",
                if rows.is_empty() { p { class: "muted center", "{text::JOBS_NONE}" } }
                for job in rows {
                    JobCard { key: "{job.name}", job, desk }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::jobs::{End, Ender};

    #[test]
    fn what_runs_stands_first() {
        let job = |name: &str, ended: bool| JobRow {
            name: name.into(),
            title: String::new(),
            line: String::new(),
            file: String::new(),
            url: None,
            since: 0,
            end: ended.then_some(End {
                code: Some(0),
                secs: 1,
                by: Ender::Itself,
            }),
        };
        let list = vec![
            job("a", false),
            job("b", true),
            job("c", false),
            job("d", true),
        ];
        let names: Vec<String> = in_order(list).into_iter().map(|j| j.name).collect();
        assert_eq!(names, ["c", "a", "d", "b"]);
        assert_eq!(count(1), "1 command running in the background");
        assert_eq!(count(2), "2 commands running in the background");
    }
}
