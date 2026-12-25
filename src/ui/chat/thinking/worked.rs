//! Everything a reply did before its answer, folded into one line: "Worked for 1m 5s".

use std::time::{Duration, Instant};

use dioxus::prelude::*;

use super::looked::{websites, Looks};
use super::ran::RanStep;
use super::Thinking;
use crate::config::strings;
use crate::learn::Part;
use crate::online::ran::is_aside;
use crate::online::web::sites;
use crate::ui::components::icon::{Glyph, Icon};

fn is_step(part: &Part) -> bool {
    matches!(part, Part::Ran(_) | Part::Looks(_))
}

/// The work and the answer. To the work belong the steps and the remarks between them, not what
/// was explained before a later step.
pub fn split(parts: Vec<Part>) -> (Vec<Part>, Vec<Part>) {
    let end = parts.iter().rposition(is_step).map_or(0, |last| last + 1);
    let mut work = Vec::new();
    let mut answer = Vec::new();
    for (i, part) in parts.into_iter().enumerate() {
        let aside = match &part {
            Part::Words(_, w) => is_aside(w),
            other => is_step(other),
        };
        if i < end && aside {
            work.push(part);
        } else {
            answer.push(part);
        }
    }
    (work, answer)
}

/// Steps that follow each other together, everything else by itself.
pub fn grouped(parts: Vec<Part>) -> Vec<Vec<Part>> {
    let mut out: Vec<Vec<Part>> = Vec::new();
    for part in parts {
        match out.last_mut() {
            Some(group) if is_step(&part) && is_step(&group[0]) => group.push(part),
            _ => out.push(vec![part]),
        }
    }
    out
}

/// "45s", "1m 5s", "2h 3m".
pub fn span(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs}s"),
        60..3600 => format!("{}m {}s", secs / 60, secs % 60),
        _ => format!("{}h {}m", secs / 3600, secs % 3600 / 60),
    }
}

/// The line over the work. While it goes on the work is in view, afterwards the answer is.
#[component]
pub fn Worked(
    live: bool,
    /// How long it took, once that is known.
    secs: Option<u64>,
    /// When it was asked for, while it goes on.
    since: Option<Instant>,
    /// Whether an answer stands below. Work that led to none stays open.
    answered: bool,
    /// What the model thought; empty when that is not shown.
    thoughts: String,
    children: Element,
) -> Element {
    let started = use_hook(|| since.unwrap_or_else(Instant::now));
    let mut now = use_signal(|| 0u64);
    let mut going = use_signal(|| live);
    if *going.peek() != live {
        going.set(live);
    }
    use_future(move || async move {
        while *going.peek() {
            now.set(started.elapsed().as_secs());
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    let mut manual = use_signal(|| None::<bool>);
    let open = manual().unwrap_or(live || !answered);
    let time = if live { Some(now()) } else { secs };
    let label = match (live, time) {
        (true, Some(n)) if n > 0 => format!("{} {}", strings::WORKING_FOR, span(n)),
        (true, _) => strings::WORKING.to_string(),
        (_, Some(n)) => format!("{} {}", strings::WORKED_FOR, span(n.max(1))),
        _ => strings::WORKED.to_string(),
    };
    rsx! {
        div { class: "worked",
            button { class: "worked-line", "aria-expanded": "{open}", onclick: move |_| manual.set(Some(!open)),
                span { "{label}" } span { class: "look-turn", Icon { glyph: Glyph::Chevron } }
            }
            if open {
                div { class: "worked-list",
                    if !thoughts.is_empty() { Thinking { text: thoughts, streaming: false, answering: true } }
                    {children}
                }
            }
        }
    }
}

/// What a group of different steps did, in a few words.
fn told(steps: &[Part]) -> String {
    let ran = steps.iter().filter(|p| matches!(p, Part::Ran(_))).count();
    let looks = steps.iter().filter_map(|p| match p {
        Part::Looks(looks) => Some(looks),
        _ => None,
    });
    let urls = looks.flatten().flat_map(|l| l.hits.iter());
    let found = sites(urls.map(|h| h.1.as_str())).len();
    let commands = match ran {
        1 => strings::RAN_ONE.to_string(),
        n => format!("{} {n} {}", strings::RAN, strings::COMMANDS_WORD),
    };
    match (ran, ran < steps.len()) {
        (0, _) => format!("{} {}", strings::SEARCHED, websites(found)),
        (_, false) => commands,
        _ => format!("{commands} {}", strings::AND_SEARCHED),
    }
}

/// Steps made one after the other. Several of different kinds fold into one line once the
/// reply has gone on.
#[component]
pub fn Steps(steps: Vec<Part>, settled: bool) -> Element {
    let mut open = use_signal(|| false);
    let ran = steps.iter().any(|p| matches!(p, Part::Ran(_)));
    let each = |steps: Vec<Part>| {
        rsx! {
            for (i, step) in steps.into_iter().enumerate() {
                match step {
                    Part::Ran(ran) => rsx! { RanStep { key: "{i}", ran } },
                    Part::Looks(looks) => rsx! { Looks { key: "{i}", looks } },
                    _ => rsx! {},
                }
            }
        }
    };
    if !settled || steps.len() < 2 || !ran {
        return rsx! { div { class: "steps", {each(steps)} } };
    }
    rsx! {
        div { class: "steps",
            button { class: "look-line", "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                span { class: "site-icon bare", Icon { glyph: Glyph::Terminal } }
                span { class: "look-words", "{told(&steps)}" }
                span { class: "look-turn", Icon { glyph: Glyph::Chevron } }
            }
            if open() { div { class: "steps-in", {each(steps)} } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::ran::Ran;
    use crate::online::web::Look;

    fn words() -> Part {
        Part::Words(0, "x".into())
    }

    fn look(urls: &[&str]) -> Part {
        let hits = urls.iter().map(|u| ("t".into(), (*u).into(), "x".into()));
        Part::Looks(vec![Look {
            hits: hits.collect(),
            ..Look::default()
        }])
    }

    #[test]
    fn the_answer_begins_after_the_last_step() {
        let ran = || Part::Ran(Ran::default());
        let sizes = |p: Vec<Part>| {
            let (work, answer) = split(p);
            (work.len(), answer.len())
        };
        assert_eq!(sizes(vec![words()]), (0, 1));
        let all = vec![words(), ran(), words(), look(&[]), words()];
        assert_eq!(sizes(all), (4, 1));
        // An explanation written before a search stays in view.
        let told = Part::Words(0, "# Queues\nThey hold work.".into());
        assert_eq!(sizes(vec![told, look(&[]), words()]), (1, 2));
        let groups = grouped(vec![words(), ran(), look(&[]), words(), ran()]);
        let sizes: Vec<usize> = groups.iter().map(Vec::len).collect();
        assert_eq!(sizes, [1, 2, 1, 1]);
    }

    #[test]
    fn steps_are_told_in_a_few_words() {
        let ran = || Part::Ran(Ran::default());
        let two = look(&["https://a.b/1", "https://a.b/2", "https://c.d"]);
        assert_eq!(
            told(&[ran(), two.clone()]),
            "Ran 1 command and searched the web"
        );
        assert_eq!(told(&[ran(), ran()]), "Ran 2 commands");
        assert_eq!(told(&[two]), "Searched 2 websites");
        assert_eq!([span(45), span(65), span(7400)], ["45s", "1m 5s", "2h 3m"]);
    }
}
