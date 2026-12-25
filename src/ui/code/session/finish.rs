//! What stands under a finished request, and the bar with changes that wait for a decision.

use std::collections::HashMap;

use dioxus::prelude::*;

use super::blocks::{Change, Finish};
use super::entry::{Ask, ChangeRow, Counts, TestedLine};
use crate::config::{code_strings as text, work_strings as words};
use crate::markdown::code_block::copy_to_clipboard;
use crate::state::now_secs;
use crate::ui::chat::under::files::WorkFiles;
use crate::ui::code::desk::{span_of, Desk};
use crate::ui::code::sheets::talks::ago;
use crate::ui::components::file_icon::FileIcon;
use crate::ui::components::icon::{Glyph, Icon};

/// Thumbs given in this project, by the entry of the request.
#[derive(Clone, Copy)]
pub struct Votes(pub Signal<HashMap<i64, bool>>);

/// "12+,30-" as it is kept.
pub fn votes_of(kept: &str) -> HashMap<i64, bool> {
    kept.split(',')
        .filter_map(|v| {
            let good = v.ends_with('+');
            let id = v.trim_end_matches(['+', '-']).parse().ok()?;
            Some((id, good))
        })
        .collect()
}

pub fn votes_kept(all: &HashMap<i64, bool>) -> String {
    let one = |(id, good): (&i64, &bool)| format!("{id}{}", if *good { '+' } else { '-' });
    all.iter().map(one).collect::<Vec<_>>().join(",")
}

fn sums(files: &[Change]) -> (u64, u64) {
    let mine = files.iter().filter(|c| !c.undone);
    mine.fold((0, 0), |(a, r), c| (a + c.added, r + c.removed))
}

/// Tokens in short, such as "345k", and in words for the hint: "about 345k tokens, 85% reused".
fn cost(spent: &[u64], guessed: bool) -> Option<(String, String)> {
    let [sent, known, wrote] = *spent else {
        return None;
    };
    let short = match sent + wrote {
        0 => return None,
        n if n < 1_000 => n.to_string(),
        n if n < 10_000 => format!("{:.1}k", n as f64 / 1_000.0),
        n if n < 1_000_000 => format!("{}k", n / 1_000),
        n => format!("{:.1}M", n as f64 / 1_000_000.0),
    };
    let mut long = format!("{short} {}", text::TOKENS);
    if guessed {
        long = format!("{} {long}", text::ABOUT);
    }
    let reused = known * 100 / sent.max(1);
    if reused > 0 {
        long = format!("{long}, {reused}% {}", text::REUSED);
    }
    Some((short, long))
}

/// The card and the buttons under a finished request.
#[component]
pub fn FinishCard(
    finish: Finish,
    last: bool,
    busy: bool,
    desk: Desk,
    on_ask: EventHandler<Ask>,
) -> Element {
    let mut open = use_signal(|| false);
    let mut sure = use_signal(|| false);
    let votes = use_context::<Votes>();
    let f = finish;
    let time = span_of(f.secs.max(1));
    let resume = last && !busy && matches!(f.end.as_str(), "stopped" | "paused" | "failed");
    let build = last && !busy && f.end == "plan";
    let n = f.files.len();
    let (added, removed) = sums(&f.files);
    let paths: Vec<String> = f.files.iter().map(|c| c.path.clone()).collect();
    let web = paths.iter().any(|p| {
        [".html", ".css", ".js", ".svg"]
            .iter()
            .any(|e| p.ends_with(e))
    });
    let (id, turn, later) = (f.id, f.turn, f.later);
    let said = f.said.clone();
    let vote = votes.0.read().get(&id).copied();
    let thumb =
        move |good: bool| move |_| on_ask.call(Ask::Vote(id, (vote != Some(good)).then_some(good)));
    rsx! {
        if !f.made.is_empty() { WorkFiles { files: f.made.clone() } }
        if n > 0 {
            section { class: if f.undone { "finish undone" } else { "finish" },
                div { class: "finish-row",
                    button { class: "finish-main", "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                        span { "{n} " if n == 1 { "{text::FILE_CHANGED}" } else { "{text::FILES_CHANGED}" } }
                        Counts { added, removed }
                        span { class: "step-turn", Icon { glyph: Glyph::Chevron } }
                    }
                    if !f.undone {
                        if web { button { class: "icon finish-play", "aria-label": text::PREVIEW, title: text::PREVIEW, onclick: move |_| on_ask.call(Ask::Preview(paths.clone())), Icon { glyph: Glyph::Play } } }
                        button { class: "finish-review", onclick: move |_| on_ask.call(Ask::Review(turn, false)), "{words::REVIEW}" }
                    }
                }
                if open() {
                    div { class: "finish-files",
                        for c in f.files.iter() { ChangeRow { key: "{c.path}", change: c.clone(), desk } }
                    }
                }
                if let Some((pressed, faults, which)) = f.tested.clone().filter(|_| !f.undone) { TestedLine { pressed, faults, which } }
                if f.undone { p { class: "muted", "{text::UNDONE}" } }
            }
        }
        if resume { button { class: "outline go-on", onclick: move |_| on_ask.call(Ask::Continue), Icon { glyph: Glyph::Rotate } "{text::CONTINUE}" } }
        if build { button { class: "primary go-on", onclick: move |_| on_ask.call(Ask::Build), Icon { glyph: Glyph::Check } "{text::START_BUILDING}" } }
        if sure() {
            div { class: "finish-sure",
                span { class: "muted", if later > 0 { "{text::UNDO_LATER}" } else { "{text::UNDO_SURE}" } }
                button { class: "outline", onclick: move |_| sure.set(false), "{text::KEEP}" }
                button { class: "danger", disabled: busy, onclick: move |_| { sure.set(false); on_ask.call(Ask::Undo(turn)); }, "{text::UNDO}" }
            }
        } else {
            div { class: "reply-acts",
                if !said.is_empty() { button { class: "icon", "aria-label": words::COPY_REPLY, title: words::COPY_REPLY, onclick: move |_| { copy_to_clipboard(&said); crate::ui::copied(); }, Icon { glyph: Glyph::Copy } } }
                button { class: "icon", disabled: busy, "aria-label": words::FORK, title: words::FORK, onclick: move |_| on_ask.call(Ask::Fork(id + 1, String::new())), Icon { glyph: Glyph::Fork } }
                if n > 0 && !f.undone { button { class: "icon", disabled: busy, "aria-label": text::UNDO, title: text::UNDO, onclick: move |_| sure.set(true), Icon { glyph: Glyph::RotateLeft } } }
                button { class: if vote == Some(true) { "icon on" } else { "icon" }, "aria-pressed": "{vote == Some(true)}", "aria-label": words::GOOD, title: words::GOOD, onclick: thumb(true), Icon { glyph: Glyph::ThumbUp } }
                button { class: if vote == Some(false) { "icon on" } else { "icon" }, "aria-pressed": "{vote == Some(false)}", "aria-label": words::BAD, title: words::BAD, onclick: thumb(false), Icon { glyph: Glyph::ThumbDown } }
                if let Some((short, long)) = cost(&f.spent, f.guessed) {
                    span { class: "muted", title: "{text::WORKED_FOR} {time}, {long}. {text::REUSED_HINT}", "{time} \u{b7} {short} \u{b7} {ago(f.at, now_secs())}" }
                } else {
                    span { class: "muted", title: "{text::WORKED_FOR} {time}", "{time} \u{b7} {ago(f.at, now_secs())}" }
                }
            }
        }
    }
}

/// Everything that was changed and not decided on yet, over the message box.
#[component]
pub fn ChangesBar(turn: i64, files: Vec<Change>, desk: Desk, on_ask: EventHandler<Ask>) -> Element {
    let mut open = use_signal(|| false);
    let mut sure = use_signal(|| false);
    let n = files.len();
    let ways = files.iter().map(|c| {
        let (dir, name) = c.path.rsplit_once('/').unwrap_or(("", &c.path));
        (c.clone(), name.to_string(), dir.to_string())
    });
    rsx! {
        section { class: "changes-bar", "aria-label": words::REVIEW_TITLE,
            if open() {
                div { class: "changes-list",
                    for (c, name, dir) in ways {
                        button { key: "{c.path}", class: "changes-row", title: "{c.path}", onclick: move |_| on_ask.call(Ask::Review(turn, true)),
                            FileIcon { name: name.clone() }
                            span { class: "counts", if c.added > 0 || c.removed == 0 { b { class: "plus", "+{c.added}" } } if c.removed > 0 { b { class: "minus", "-{c.removed}" } } }
                            span { class: "changes-name", "{name}" }
                            span { class: "changes-dir", "{dir}" }
                        }
                    }
                }
            }
            div { class: "changes-head",
                button { class: "changes-main", "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                    Icon { glyph: Glyph::File }
                    span { "{n} " if n == 1 { "{words::WITH_CHANGE}" } else { "{words::WITH_CHANGES}" } }
                    span { class: "fold", Icon { glyph: Glyph::ChevronDown } }
                }
                button { class: if sure() { "changes-no sure" } else { "changes-no" }, onclick: move |_| {
                        if sure() { sure.set(false); on_ask.call(Ask::Undo(turn)); } else { sure.set(true); }
                    }, if sure() { "{words::REJECT_SURE}" } else { "{words::REJECT_ALL}" } }
                button { class: "changes-yes", onclick: move |_| on_ask.call(Ask::Accept), "{words::ACCEPT_ALL}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{cost, votes_kept, votes_of};

    #[test]
    fn tokens_are_short_and_the_hint_says_more() {
        let said = |spent: &[u64], guessed| cost(spent, guessed).unwrap_or_default();
        let both = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            said(&[900, 450, 100], false),
            both("1.0k", "1.0k tokens, 50% reused")
        );
        assert_eq!(
            said(&[344_000, 0, 1_000], true),
            both("345k", "about 345k tokens")
        );
        assert_eq!(said(&[2_300_000, 0, 0], false).0, "2.3M");
        assert_eq!(cost(&[], false), None);
    }

    #[test]
    fn votes_survive_being_kept() {
        let all = votes_of("12+,30-,x");
        assert_eq!((all.len(), all[&12], all[&30]), (2, true, false));
        assert_eq!(votes_of(&votes_kept(&all)), all);
        assert!(votes_of("").is_empty());
    }
}
