//! Work in the background: a row for each piece, to open it or to stop it.

use dioxus::prelude::*;

use crate::agent::jobs;
use crate::config::pilot_strings as text;
use crate::pilot::{self, How, Phase, Work};
use crate::state::now_secs;
use crate::ui::components::icon::{Glyph, Icon};

/// Work that ended stays on the page this long, in seconds.
const STAYS: i64 = 30 * 60;

fn phase(work: &Work) -> (&'static str, &'static str) {
    match work.phase {
        Phase::Working => ("on", text::WORK_RUNS),
        Phase::Waits => ("waits", text::WORK_WAITS),
        Phase::Ended(How::Done) => ("ok", text::WORK_DONE),
        Phase::Ended(How::Stopped) => ("", text::WORK_STOPPED),
        Phase::Ended(How::Paused) => ("waits", text::WORK_PAUSED),
        Phase::Ended(How::Failed) => ("failed", text::WORK_FAILED),
    }
}

/// Short enough to stand beside the name; seconds only matter at the beginning.
fn took(secs: i64) -> String {
    match secs.max(0) {
        s @ 0..60 => format!("{s} s"),
        s @ 60..3600 => format!("{} min", s / 60),
        s => format!("{} h {} min", s / 3600, s % 3600 / 60),
    }
}

/// The rows that are shown at this time.
fn shown(works: Vec<Work>, now: i64) -> Vec<Work> {
    let fresh = |w: &Work| w.ended.is_none_or(|at| now - at < STAYS) || jobs::running(&w.at) > 0;
    works.into_iter().filter(fresh).collect()
}

#[component]
pub fn Tasks(works: Vec<Work>) -> Element {
    // The time that has passed goes on by itself while something works.
    let mut now = use_signal(now_secs);
    let busy = use_memo(use_reactive!(|works| works
        .iter()
        .any(|w| w.ended.is_none())));
    use_future(move || async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            if busy() {
                now.set(now_secs());
            }
        }
    });
    // A build or a server can go on after the work itself has ended.
    let mut beside = use_signal(|| 0u64);
    use_future(move || async move {
        let mut changes = jobs::changes();
        while changes.changed().await.is_ok() {
            beside += 1;
        }
    });
    let _ = beside();
    let now = now_secs().max(now());
    let works = shown(works, now);
    if works.is_empty() {
        return rsx! {};
    }
    rsx! {
        section { class: "pilot-works", "aria-label": text::BACKGROUND,
            div { class: "section-title", "{text::BACKGROUND}" }
            div { class: "card-list",
                for w in works { Row { key: "{w.at.project}#{w.at.session}", left: jobs::running(&w.at), work: w.clone(), now } }
            }
        }
    }
}

#[component]
fn Row(work: Work, now: i64, left: usize) -> Element {
    let left = work.ended.is_some() && left > 0;
    let (class, state) = match left {
        true => ("on", text::WORK_LEFT),
        false => phase(&work),
    };
    let long = took(work.ended.unwrap_or(now) - work.since);
    let (open, stop) = (work.at.clone(), work.at.clone());
    let name = work.name.clone();
    rsx! {
        div { class: "pilot-work {class}",
            i { class: "job-dot", "aria-hidden": "true" }
            button { class: "pilot-work-open", "aria-label": "{text::OPEN} {name}: {state}, {long}", onclick: move |_| pilot::open_work(&open),
                strong { "{name}" }
                small { class: "muted", span { class: "pilot-work-state", "{state}" } " · {long}" }
                if !work.doing.is_empty() { small { class: "muted pilot-work-doing", "{work.doing}" } }
            }
            if work.ended.is_none() || left {
                button { class: "icon", "aria-label": "{text::STOP} {name}", title: text::STOP, onclick: move |_| pilot::stop_work(&stop), Icon { glyph: Glyph::Stop } }
            } else {
                Icon { glyph: Glyph::Chevron }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::code::Place;

    #[test]
    fn work_that_ended_long_ago_is_not_shown() {
        let work = |ended| Work {
            at: Place::new("p", 1),
            name: "Shop".into(),
            phase: Phase::Working,
            doing: String::new(),
            since: 0,
            ended,
        };
        let now = 10_000;
        let all = vec![work(None), work(Some(now - 60)), work(Some(1))];
        assert_eq!(shown(all, now).len(), 2);
        assert_eq!(took(59), "59 s");
        assert_eq!(took(125), "2 min");
        assert_eq!(took(3_720), "1 h 2 min");
    }
}
