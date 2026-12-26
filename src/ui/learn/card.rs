//! A phase of a roadmap as a card: how far the whole course is, the topics to tick off, a
//! quiz, and the way to the next phase once all of it is done.

use dioxus::prelude::*;

use super::quiz::QuizPart;
use super::topic::{fold, set_fold, TopicRow};
use super::{show, strings as text, Kept};
use crate::learn::marks::{answer_slot, missed_slot, percent, shares, topic_slot, Marks, Tally};
use crate::learn::roadmap::{plain_name, Roadmap};
use crate::learn::words::ask_next;
use crate::markdown::render::Ticks;
use crate::markdown::Markdown;
use crate::state::now_secs;
use crate::storage::repos::reviews::{self, Card};
use crate::ui::chat::under::files::ChatFolder;
use crate::ui::components::icon::{Glyph, Icon};

/// Up to this many phases are drawn as numbers, more as dots.
const NUMBERED: usize = 6;
/// Pieces of confetti.
const PIECES: usize = 14;

/// The values an option can have in the store.
const PICKS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

fn anchor(message: &str, part: usize) -> String {
    format!("road-{message}-{part}")
}

/// "Phase 2: Name", or just the number without a name.
fn named(before: &str, n: usize, name: &str) -> String {
    match name {
        "" => format!("{before} {n}"),
        name => format!("{before} {n}: {name}"),
    }
}

fn step_class(n: usize, now: usize, share: f64) -> &'static str {
    match (share >= 1.0, n == now) {
        (true, true) => "stop full now",
        (true, false) => "stop full",
        (false, true) => "stop now",
        (false, false) => "stop",
    }
}

/// The phases as stops on a line. A tap lists their names.
#[component]
fn Steps(road: Roadmap, far: Vec<f64>) -> Element {
    let mut open = use_signal(|| false);
    let all = road.phases.len();
    let class = if all > NUMBERED {
        "stops many"
    } else {
        "stops"
    };
    rsx! {
        button { class, "aria-expanded": "{open()}", "aria-label": "{text::PHASES}: {road.phase} {text::OF} {all}", onclick: move |_| open.toggle(),
            for (i, share) in far.iter().copied().enumerate() {
                span { key: "{i}", class: "leg",
                    if i > 0 { span { class: if far[i - 1] >= 1.0 { "way full" } else { "way" } } }
                    span { class: step_class(i + 1, road.phase, share),
                        if all <= NUMBERED { if share >= 1.0 { Icon { glyph: Glyph::Check } } else { "{i + 1}" } }
                    }
                }
            }
            span { class: if open() { "stops-turn open" } else { "stops-turn" }, Icon { glyph: Glyph::ChevronDown } }
        }
        if open() {
            ol { class: "stop-list",
                for (i, share) in far.iter().copied().enumerate() {
                    li { key: "{i}", class: step_class(i + 1, road.phase, share),
                        span { class: "stop-mark", if share >= 1.0 { Icon { glyph: Glyph::Check } } else { "{i + 1}" } }
                        span { class: "grow", if road.phases[i].is_empty() { "{text::PHASE} {i + 1}" } else { "{road.phases[i]}" } }
                        if i + 1 == road.phase { small { "{text::HERE}" } }
                    }
                }
            }
        }
    }
}

/// What stands below a phase that is done.
#[component]
fn Finished(
    road: Roadmap,
    tally: Tally,
    /// It was finished just now.
    fresh: bool,
    /// Where the next phase is, once it is there.
    later: Option<String>,
    busy: bool,
    on_start: EventHandler<()>,
) -> Element {
    let next = road.next_phase();
    let (right, asked) = (tally.right, tally.picked.len());
    let score = match (asked, right == asked) {
        (0, _) => text::NO_QUIZ.to_string(),
        (_, true) => text::PERFECT.to_string(),
        _ => format!(
            "{}: {right} {} {asked} {}.",
            text::QUIZ,
            text::OF,
            text::SCORE
        ),
    };
    rsx! {
        div { class: if fresh { "road-over fresh" } else { "road-over" }, role: "status",
            if fresh {
                span { class: "confetti", "aria-hidden": "true", for i in 0..PIECES { i { key: "{i}", style: "--n: {i}" } } }
            }
            span { class: "over-mark", Icon { glyph: Glyph::Check } }
            strong { if next.is_some() { "{text::PHASE} {road.phase} {text::COMPLETE}" } else { "{text::ALL_DONE}" } }
            p { if next.is_none() { "{text::ALL_DONE_HINT} " } "{score}" }
            if let Some(n) = next {
                if let Some(id) = later {
                    button { class: "outline road-go", onclick: move |_| show(&id), span { "{named(text::JUMP, n, road.phase_name(n))}" } Icon { glyph: Glyph::ChevronDown } }
                } else {
                    button { class: "primary road-go", disabled: busy, onclick: move |_| on_start.call(()), span { "{named(text::START, n, road.phase_name(n))}" } Icon { glyph: Glyph::ArrowRight } }
                }
            }
        }
    }
}

/// Without a `message` the reply is still being written, and nothing can be ticked yet.
#[component]
pub fn RoadmapCard(
    message: Option<String>,
    part: usize,
    road: Roadmap,
    busy: bool,
    on_say: Option<EventHandler<String>>,
) -> Element {
    let kept = use_context::<Kept>();
    let live = message.is_none();
    let id = message.unwrap_or_default();
    let marks = if live { Marks::new() } else { kept.of(&id) };
    let tally = Tally::of(&road, part, &marks);
    let over = road.whole && tally.over();
    // Only the tap that finishes a phase is worth confetti, not every look at it later.
    let mut before = use_hook(|| CopyValue::new((over, false)));
    if before.read().0 != over {
        before.set((over, over));
    }
    let fresh = before.read().1;

    let courses = kept.courses.read();
    let far = shares(&road, tally.share(), &courses, &kept.all.read());
    let all = percent(&far);
    let later = road.next_phase().and_then(|n| {
        let after = courses.iter().skip_while(|o| o.message != id).skip(1);
        let mut same = after.filter(|o| o.road.same_course(&road) && o.road.phase == n);
        same.next().map(|o| anchor(&o.message, o.part))
    });
    let phase = format!("{}|{}", plain_name(&road.title), road.phase);
    let place = anchor(&id, part);
    let first = if live { Some(0) } else { tally.next_topic() };
    let finding = (kept.finding)();
    let opened = |i: usize| finding || fold(&phase, i).unwrap_or(first == Some(i));

    let tick = use_callback({
        let (id, phase, place) = (id.clone(), phase.clone(), place.clone());
        let count = road.topics.len();
        move |(i, on): (usize, bool)| {
            kept.put(&id, &topic_slot(part, i), on.then_some("1"));
            if !on {
                return;
            }
            set_fold(&phase, i, Some(false));
            // The next topic without a tick opens by itself, unless it was folded before.
            let now = kept.now(&id);
            let next = (0..count).find(|n| !now.contains_key(&topic_slot(part, *n)));
            if let Some(n) = next {
                set_fold(&phase, n, None);
                show(&format!("{place}-{n}"));
            }
        }
    });
    let pick = use_callback({
        let (id, quiz) = (id.clone(), road.quiz.clone());
        let course = plain_name(&road.title);
        let owner = try_consume_context::<ChatFolder>().map(|c| c.0);
        move |(n, i): (usize, usize)| {
            let Some(value) = PICKS.get(i) else { return };
            if quiz.get(n).is_some_and(|q| !q.right.contains(&i)) {
                kept.put(&id, &missed_slot(part, n), Some("1"));
            }
            kept.put(&id, &answer_slot(part, n), Some(value));
            // It comes back after some days, for as long as it is of use.
            if let (Some(ctx), Some(q)) = (&owner, quiz.get(n)) {
                let card = Card {
                    id: format!("{id}.{}", answer_slot(part, n)),
                    course: course.clone(),
                    question: q.question.clone(),
                    options: q.options.clone(),
                    right: q.right.clone(),
                    why: q.why.clone(),
                    step: 0,
                };
                let good = q.right.contains(&i);
                let _ = reviews::answered(&ctx.db, &ctx.owner_id, &card, good, now_secs());
                super::review::remind(ctx);
            }
        }
    });
    let again = {
        let (id, road) = (id.clone(), road.clone());
        move |()| {
            let tally = Tally::of(&road, part, &kept.now(&id));
            for (n, q) in road.quiz.iter().enumerate() {
                if tally.picked[n].is_some_and(|p| !q.right.contains(&p)) {
                    kept.put(&id, &answer_slot(part, n), None);
                }
            }
        }
    };
    let start = {
        let (id, road) = (id.clone(), road.clone());
        move |()| {
            let words = ask_next(&road, &Tally::of(&road, part, &kept.now(&id)));
            // A second tap must not ask twice.
            if let (Some(words), Some(say), false) = (words, on_say, busy) {
                say.call(words);
            }
        }
    };
    let known = road.phases.len() > 1;
    let done = tally.ticked.iter().filter(|t| **t).count();
    rsx! {
        section { id: "{place}", class: if live { "road live" } else { "road" }, "aria-label": "{road.title}",
            div { class: "road-head",
                span { class: "road-mark", Icon { glyph: Glyph::Map } }
                div { class: "grow", h2 { "{road.title}" } }
                if known { span { class: "road-all", "{all}%" } }
            }
            if known {
                div { class: "road-bar", role: "progressbar", "aria-label": text::PROGRESS, "aria-valuenow": "{all}", "aria-valuemin": "0", "aria-valuemax": "100", span { style: "width: {all}%" } }
                Steps { road: road.clone(), far }
            }
            div { class: "road-phase",
                small { "{text::PHASE} {road.phase}" if known { " {text::OF} {road.phases.len()}" } }
                if !road.name.is_empty() && road.name != road.title { h3 { "{road.name}" } }
                if !road.intro.is_empty() { Markdown { text: road.intro.clone() } }
            }
            if !road.topics.is_empty() {
                if !live { div { class: "road-sub", span { "{done} {text::OF} {road.topics.len()} {text::TOPICS_DONE}" } } }
                div { class: "topics",
                    for (i, topic) in road.topics.iter().cloned().enumerate() {
                        TopicRow { key: "{i}", id: "{place}-{i}", topic, done: tally.ticked[i], open: opened(i),
                            ticks: (!live).then(|| Ticks { kept, message: id.clone(), scope: topic_slot(part, i) }),
                            on_fold: { let (phase, open) = (phase.clone(), opened(i)); move |()| set_fold(&phase, i, Some(!open)) },
                            on_tick: (!live).then(|| EventHandler::new(move |on| tick.call((i, on)))) }
                    }
                }
            }
            if !road.quiz.is_empty() {
                QuizPart { quiz: road.quiz.clone(), tally: tally.clone(), on_pick: (!live).then(|| EventHandler::new(move |at| pick.call(at))), on_again: again }
            }
            if !road.whole {
                div { class: "road-writing", role: "status", span { class: "dot3", i {} i {} i {} } if road.topics.is_empty() { "{text::WRITING_FIRST}" } else { "{text::WRITING}" } }
            } else if over {
                Finished { road: road.clone(), tally, fresh, later, busy: busy || on_say.is_none(), on_start: start }
            } else if let Some(n) = road.next_phase().filter(|_| !live) {
                if let Some(id) = later {
                    button { class: "road-skip", onclick: move |_| show(&id), "{text::JUMP} {n}" Icon { glyph: Glyph::ChevronDown } }
                } else {
                    button { class: "road-skip", disabled: busy || on_say.is_none(), onclick: move |_| start(()), "{text::SKIP_TO} {n} {text::NOW}" Icon { glyph: Glyph::ArrowRight } }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::MessageKind;
    use crate::learn::marks::outlines;
    use crate::learn::marks::tests::{marks, message, phase};
    use crate::ui::chat::thinking::ran::Said;

    /// A chat with one roadmap in the message "a", as it was ticked.
    #[component]
    fn Chat(ticked: Vec<(&'static str, &'static str)>, stored: bool) -> Element {
        use_context_provider(|| {
            let path = [message("a", MessageKind::Assistant, &phase(1))];
            Kept {
                all: Signal::new([("a".to_string(), marks(&ticked))].into()),
                courses: Memo::new(move || outlines(&path)),
                finding: Signal::new(false),
                suggests: true,
                keep: Callback::new(|_| ()),
            }
        });
        let message = stored.then(|| "a".to_string());
        let content = if stored {
            phase(1)
        } else {
            phase(1)
                .split_once("? Q1")
                .map_or(String::new(), |c| c.0.to_string())
        };
        rsx! { Said { content, sources: Vec::new(), message, on_say: Some(EventHandler::new(|_| ())) } }
    }

    fn drawn(ticked: Vec<(&'static str, &'static str)>, stored: bool) -> String {
        let mut dom = VirtualDom::new_with_props(Chat, ChatProps { ticked, stored });
        format!("{:?}", dom.rebuild_to_vec())
    }

    #[test]
    fn a_phase_is_drawn_as_far_as_it_is_done() {
        let some = drawn(vec![("r1.t0", "1"), ("r1.q0", "0")], true);
        for words in [
            "Go.",
            "Rust",
            "A1",
            "B1",
            "more",
            "Q1?",
            "Not quite",
            "because",
            "22%",
        ] {
            assert!(some.contains(words), "{words}");
        }
        // The first topic is done and folded, and the way on is only offered quietly.
        assert!(!some.contains("text 1") && !some.contains("P1 complete"));
        assert!(some.contains("Go to phase 2 now") && !some.contains("Start phase"));
        let all = drawn(vec![("r1.t0", "1"), ("r1.t1", "1"), ("r1.q0", "1")], true);
        for words in [
            "33%",
            "Phase 1 complete",
            "Start phase 2: P2",
            text::PERFECT,
        ] {
            assert!(all.contains(words), "{words}");
        }
    }

    #[test]
    fn a_phase_on_its_way_cannot_be_ticked_yet() {
        let live = drawn(Vec::new(), false);
        assert!(live.contains("text 1") && live.contains(text::WRITING));
        assert!(!live.contains(text::MARK_DONE) && !live.contains("Go to phase"));
        assert!(!live.contains("aureo"));
    }

    #[test]
    fn a_stop_shows_whether_it_is_done_and_whether_one_is_there() {
        assert_eq!(step_class(1, 2, 1.0), "stop full");
        assert_eq!(step_class(2, 2, 0.4), "stop now");
        assert_eq!(step_class(2, 2, 1.0), "stop full now");
        assert_eq!(step_class(3, 2, 0.0), "stop");
        assert_eq!(named("Start phase", 2, "Types"), "Start phase 2: Types");
        assert_eq!(named("Start phase", 2, ""), "Start phase 2");
    }
}
