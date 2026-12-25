//! A reply as it is drawn: its words, and the commands it ran between them.

use dioxus::prelude::*;

use crate::agent::protocol::ask;
use crate::agent::run::Decision;
use crate::agent::shell;
use crate::config::code_strings as text;
use crate::learn::marks::words_scope;
use crate::learn::{parts, Part};
use crate::markdown::render::Ticks;
use crate::markdown::Markdown;
use crate::online::content;
use crate::online::ran::{before_tag, on_its_way, Ran};
use crate::ui::chat::thinking::worked::{self, Steps, Worked};
use crate::ui::chat::thinking::Thinking;
use crate::ui::chat::under::files::ChatFiles;
use crate::ui::chat_actions::commands::{installs, Going};
use crate::ui::code::session::steps::{LiveShell, Printed, Typed};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::Mark;
use crate::ui::learn::card::RoadmapCard;
use crate::ui::learn::Kept;

/// A reply: what it did, folded into one line, then its answer with roadmaps and files.
#[component]
pub fn Said(
    content: String,
    sources: Vec<(String, String)>,
    /// The stored message; without it the reply is still being written.
    message: Option<String>,
    /// A reply is being written, so nothing can be sent.
    #[props(default)]
    busy: bool,
    /// Sends a message as the person.
    #[props(default)]
    on_say: Option<EventHandler<String>>,
    /// What the model thought; empty when that is not shown.
    #[props(default)]
    thoughts: String,
    /// How long the finished reply took.
    #[props(default)]
    secs: Option<u64>,
    /// When the one still being written was asked for.
    #[props(default)]
    since: Option<std::time::Instant>,
) -> Element {
    let kept = use_context::<Kept>();
    let streaming = message.is_none();
    let (work, answer) = worked::split(parts(&content, !streaming));
    let answering = !streaming || !content.is_empty();
    let newest = answer.len();
    let one = move |part: Part, last: bool| match part {
        Part::Words(n, w) => {
            let going = (streaming && last).then(|| on_its_way(&w)).flatten();
            let w = before_tag(&w);
            // A question on its way shows as a card once the reply is stored.
            let w = match streaming {
                true => ask::split(w, false).0,
                false => w.to_string(),
            };
            let ticks = message.clone().map(|message| Ticks {
                kept,
                message,
                scope: words_scope(n),
            });
            let writing = streaming && last && going.is_none();
            rsx! {
                if !w.is_empty() || going.is_none() {
                    div { class: if writing { "body streaming" } else { "body" }, Markdown { text: content::cite(&w, &sources), ticks, writing } }
                }
                if let Some(about) = going {
                    div { class: "look going", div { class: "look-line",
                        span { class: "site-icon bare", Icon { glyph: Glyph::Terminal } }
                        span { class: "look-words", span { class: "look-now", if about.is_empty() { "{text::PREPARING}" } else { "{about}" } } }
                    } }
                }
            }
        }
        Part::Roadmap(n, road) => {
            rsx! { RoadmapCard { message: message.clone(), part: n, road: *road, busy, on_say } }
        }
        Part::Made(files) => rsx! { ChatFiles { files } },
        step => rsx! { Steps { steps: vec![step], settled: false } },
    };
    let groups = worked::grouped(work);
    let count = groups.len();
    rsx! {
        if count == 0 {
            if !thoughts.is_empty() { Thinking { text: thoughts, streaming, answering } }
        } else {
            Worked { live: streaming, secs, since, answered: newest > 0, thoughts,
                for (i, mut group) in groups.into_iter().enumerate() {
                    Fragment { key: "{i}",
                        match group.len() {
                            1 if matches!(group[0], Part::Words(..) | Part::Roadmap(..) | Part::Made(_)) => one(group.remove(0), false),
                            _ => rsx! { Steps { steps: group, settled: !streaming || i + 1 < count } },
                        }
                    }
                }
            }
        }
        for (i, part) in answer.into_iter().enumerate() { Fragment { key: "{i}", {one(part, i + 1 == newest)} } }
    }
}

/// Seconds since this came onto the screen.
fn use_seconds() -> u64 {
    let mut secs = use_signal(|| 0u64);
    use_future(move || async move {
        let began = std::time::Instant::now();
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            secs.set(began.elapsed().as_secs());
        }
    });
    secs()
}

/// What the app is waiting for, and after a while for how long.
#[component]
pub fn Busy(label: &'static str) -> Element {
    /// A wait that needs no number.
    const SHORT: u64 = 9;
    let secs = use_seconds();
    rsx! {
        span { class: "think-line live", role: "status", Mark { live: true } span { class: "think-label", "{label}" }
            if secs > SHORT { span { class: "think-time", "aria-hidden": "true", {worked::span(secs)} } }
        }
    }
}

/// A command that runs now, with what it prints. After a few seconds it says for how long, so
/// that one that prints nothing does not seem stuck.
#[component]
fn Running(going: Going) -> Element {
    let time = match use_seconds() {
        0..=2 => String::new(),
        n => worked::span(n),
    };
    rsx! { div { class: "chat-step", LiveShell { about: going.about, command: going.line, output: going.out, time } } }
}

/// One finished command. A tap shows what it printed; one that failed shows it by itself.
#[component]
pub fn RanStep(ran: Ran) -> Element {
    // Ended by the person, which is no fault of the command.
    let refused = ran.head == text::RUN_REFUSED || ran.head == text::RUN_STOPPED;
    let failed = !ran.ok && !refused;
    let mut open = use_signal(|| false);
    // What the model is told is worded for the model.
    let end = match ran.head.as_str() {
        text::RUN_STOPPED => text::WAS_STOPPED,
        text::RUN_REFUSED => text::WAS_REJECTED,
        other => other,
    };
    let looks = ran.line.starts_with(crate::online::ran::EYE);
    let title = if ran.about.is_empty() {
        ran.line.lines().next().unwrap_or_default().to_string()
    } else {
        ran.about.clone()
    };
    rsx! {
        div { class: if failed { "look failed" } else { "look" },
            button { class: "look-line", "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                span { class: "site-icon bare", Icon { glyph: if looks { Glyph::Eye } else { Glyph::Terminal } } }
                span { class: "look-words", "{title}" if !ran.ok { span { class: "step-bad", "{end}" } } }
                span { class: "look-turn", Icon { glyph: Glyph::Chevron } }
            }
            if open() {
                div { class: "look-more",
                    div { class: "step-box",
                        div { class: "cmd-head", Typed { command: ran.line.clone() } }
                        Printed { printed: if ran.out.is_empty() { end.to_string() } else { ran.out.clone() }, end: failed }
                    }
                }
            }
        }
    }
}

/// The command that waits for a yes, or runs now.
#[component]
pub fn GoingStep(going: Going, on_answer: EventHandler<Decision>) -> Element {
    if !going.asks {
        return rsx! { Running { key: "{going.line}", going } };
    }
    let title = if going.about.is_empty() {
        text::ASK_RUN.to_string()
    } else {
        going.about.clone()
    };
    rsx! {
        div { class: "approval in-chat", role: "alertdialog", "aria-label": "{title}",
            div { class: "approval-head", strong { "{title}" } }
            pre { class: "ask-command", tabindex: "0", Typed { command: going.line.clone() } }
            if let Some(names) = installs(&going.line) { p { class: "ask-hint", "{text::ASK_INSTALLS} {names}" } }
            p { class: "muted ask-hint", if shell::ready() { "{text::ASK_CHAT_HINT}" } else { "{text::ASK_SETUP_HINT}" } }
            div { class: "approval-actions",
                button { class: "outline", onclick: move |_| on_answer.call(Decision::Reject), "{text::REJECT}" }
                button { class: "outline", title: text::ALWAYS_THIS, onclick: move |_| on_answer.call(Decision::AllowAll), "{text::ALLOW_ALL}" }
                button { class: "primary", onclick: move |_| on_answer.call(Decision::Allow), "{text::ALLOW}" }
            }
        }
    }
}
