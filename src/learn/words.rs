//! Roadmaps and check lists as plain text: for the person to copy, share, export and hear, for
//! the model as its own history, and as the message that asks for the next phase.

use std::borrow::Cow;
use std::collections::HashMap;

use super::marks::{outlines, task_slot, topic_slot, words_scope, Marks, Tally};
use super::roadmap::{Quiz, Roadmap};
use super::{may_hold, parts, Fence, Part};
use crate::domain::{Message, MessageKind};
use crate::markdown::parser::{parse, split_stable, Block};
use crate::online::ran;
use crate::ui::learn::strings as text;

/// Longest question that is named in a message.
const NAMED: usize = 140;

fn count(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .map(|b| match b {
            Block::Quote(inner) => count(inner),
            Block::List { items, .. } => items
                .iter()
                .map(|i| usize::from(i.checked.is_some()) + count(&i.blocks))
                .sum(),
            _ => 0,
        })
        .sum()
}

/// Where the mark of a check box stands in a line.
fn mark_at(line: &str) -> Option<usize> {
    let rest = line.trim_start_matches([' ', '\t', '>']);
    let number = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let rest = match rest.strip_prefix(['-', '*', '+']) {
        Some(rest) => rest,
        None if number.len() < rest.len() => number.strip_prefix(['.', ')'])?,
        None => return None,
    };
    let inside = rest.trim_start().strip_prefix('[')?;
    let fits = rest.starts_with([' ', '\t'])
        && ["] ", "]\t"]
            .iter()
            .any(|end| inside.get(1..3) == Some(end))
        && inside.starts_with([' ', 'x', 'X']);
    fits.then(|| line.len() - inside.len())
}

/// `md` with its check boxes as they were ticked.
pub fn ticked<'a>(md: &'a str, scope: &str, marks: &Marks) -> Cow<'a, str> {
    let below = format!("{scope}/");
    if !marks.keys().any(|k| k.starts_with(&below)) {
        return md.into();
    }
    // The same pieces as on the screen.
    let md = &*crate::markdown::rich::fenced(md);
    let (mut chunks, tail) = split_stable(md);
    chunks.push(tail);
    let mut out = String::with_capacity(md.len());
    for (i, chunk) in chunks.into_iter().enumerate() {
        let mut fence = Fence::default();
        let (mut lines, mut n) = (String::new(), 0);
        for line in chunk.split_inclusive('\n') {
            let at = mark_at(line).filter(|_| !fence.holds(line));
            let Some(at) = at else {
                lines.push_str(line);
                continue;
            };
            let mark = match marks.get(&task_slot(scope, i, n)).map(String::as_str) {
                Some("1") => "x",
                Some(_) => " ",
                None => &line[at..=at],
            };
            lines.push_str(&format!("{}{mark}{}", &line[..at], &line[at + 1..]));
            n += 1;
        }
        // Counted another way than it is drawn: better left alone than ticked wrongly.
        out.push_str(if n == count(&parse(chunk)) {
            &lines
        } else {
            chunk
        });
    }
    out.into()
}

fn of_phases(road: &Roadmap) -> String {
    let (n, all) = (road.phase, road.phases.len());
    format!("{} {n} {} {all}", text::PHASE, text::OF)
}

fn quiz_text(i: usize, q: &Quiz) -> String {
    let mut out = format!("{}. {}\n", i + 1, q.question);
    for o in &q.options {
        out.push_str(&format!("\n- {o}"));
    }
    let right: Vec<&str> = q
        .right
        .iter()
        .filter_map(|r| q.options.get(*r))
        .map(String::as_str)
        .collect();
    out.push_str(&format!("\n\n{}: {}", text::ANSWER, right.join(", ")));
    if !q.why.is_empty() {
        out.push_str(&format!("\n\n{}", q.why));
    }
    out
}

/// A phase as Markdown. It is written in the order it arrives, so it can be read aloud then.
fn markdown(road: &Roadmap, n: usize, marks: &Marks) -> String {
    let tally = Tally::of(road, n, marks);
    let mut out = vec![format!("# {}", road.title)];
    out.push(match road.name.as_str() {
        "" => format!("**{}**", of_phases(road)),
        name => format!("**{}: {name}**", of_phases(road)),
    });
    if road.phases.len() > 1 && road.phases.iter().all(|p| !p.is_empty()) {
        let list = road.phases.iter().enumerate();
        let list: Vec<String> = list.map(|(i, p)| format!("{}. {p}", i + 1)).collect();
        out.push(list.join("\n"));
    }
    if !road.intro.is_empty() {
        out.push(road.intro.clone());
    }
    for (i, t) in road.topics.iter().enumerate() {
        let done = if tally.ticked[i] { " \u{2713}" } else { "" };
        out.push(format!("## {}{done}", t.title));
        if !t.body.is_empty() {
            out.push(ticked(&t.body, &topic_slot(n, i), marks).into_owned());
        }
    }
    if !road.quiz.is_empty() {
        out.push(format!("## {}", text::QUIZ));
        out.extend(road.quiz.iter().enumerate().map(|(i, q)| quiz_text(i, q)));
    }
    out.join("\n\n")
}

/// A message without the suggested messages, with roadmaps as Markdown and everything as it
/// was ticked.
pub fn plain<'a>(said: &'a str, marks: &Marks) -> Cow<'a, str> {
    if !may_hold(said) && marks.is_empty() {
        return said.into();
    }
    let all = parts(said, true).into_iter().map(|p| match p {
        Part::Words(n, w) => ticked(&w, &words_scope(n), marks).into_owned(),
        Part::Roadmap(n, road) => markdown(&road, n, marks),
        Part::Ran(r) => ran::block(&r),
        Part::Looks(l) => l.iter().map(ran::look_block).collect(),
        Part::Made(f) => crate::made::block(&f),
    });
    all.collect::<Vec<_>>().join("\n\n").into()
}

/// Messages as a person reads them, for a file or to share.
pub fn readable(path: Vec<Message>, marks: &HashMap<String, Marks>) -> Vec<Message> {
    let none = Marks::new();
    let one = |mut m: Message| {
        if m.kind == MessageKind::Assistant {
            m.content = plain(&m.content, marks.get(&m.id).unwrap_or(&none)).into_owned();
        }
        m
    };
    path.into_iter().map(one).collect()
}

/// A phase as the block the model writes, without the slips it was written with.
fn block(road: &Roadmap, n: usize, marks: &Marks) -> String {
    let quoted = |t: &str| t.replace('"', "'");
    let mut out = format!(
        "<aureo:roadmap title=\"{}\" phase=\"{}\" name=\"{}\">\nphases: {}\n",
        quoted(&road.title),
        road.phase,
        quoted(&road.name),
        road.phases.join(" | ")
    );
    let mut line = |t: &str| {
        if !t.is_empty() {
            out.push_str(t);
            out.push('\n');
        }
    };
    line(&road.intro);
    for (i, t) in road.topics.iter().enumerate() {
        line(&format!("# {}", t.title));
        line(&ticked(&t.body, &topic_slot(n, i), marks));
    }
    for q in &road.quiz {
        line(&format!("? {}", q.question));
        for (i, o) in q.options.iter().enumerate() {
            line(&format!(
                "- [{}] {o}",
                if q.right.contains(&i) { 'x' } else { ' ' }
            ));
        }
        if !q.why.is_empty() {
            line(&format!("! {}", q.why));
        }
    }
    out.push_str("</aureo:roadmap>");
    out
}

/// What is left of an older phase in the history: enough to know what it was about.
fn short(road: &Roadmap) -> String {
    let topics: Vec<&str> = road.topics.iter().map(|t| t.title.as_str()).collect();
    format!(
        "(Here the user got phase {} of {} of the roadmap \"{}\": \"{}\". Its topics: {}. The text is left out here.)",
        road.phase,
        road.phases.len(),
        road.title,
        road.name,
        topics.join("; ")
    )
}

/// The history as the model gets it: without its suggestions, with what the person ticked, and
/// with the text of the newest phase only.
pub fn told(mut path: Vec<Message>, marks: &HashMap<String, Marks>) -> Vec<Message> {
    let none = Marks::new();
    let mut newest = true;
    for m in path.iter_mut().rev() {
        let marks = marks.get(&m.id).unwrap_or(&none);
        if m.kind != MessageKind::Assistant || (!may_hold(&m.content) && marks.is_empty()) {
            continue;
        }
        let mut held = false;
        let all = parts(&m.content, true).into_iter().map(|p| match p {
            Part::Words(n, w) => ticked(&w, &words_scope(n), marks).into_owned(),
            Part::Roadmap(n, road) => {
                held = true;
                if newest {
                    block(&road, n, marks)
                } else {
                    short(&road)
                }
            }
            Part::Ran(r) => ran::block(&r),
            Part::Looks(l) => l.iter().map(ran::look_block).collect(),
            Part::Made(f) => crate::made::block(&f),
        });
        let said = all.collect::<Vec<_>>().join("\n\n");
        // An empty message is refused by some providers.
        if !said.is_empty() {
            m.content = said;
        }
        newest &= !held;
    }
    path
}

fn first_line(question: &str) -> String {
    let line = question.lines().next().unwrap_or_default().trim();
    if line.chars().count() <= NAMED {
        return line.to_string();
    }
    let kept: String = line.chars().take(NAMED).collect();
    format!("{}\u{2026}", kept.trim_end())
}

fn missed(road: &Roadmap, tally: &Tally) -> Vec<String> {
    let all = tally.missed.iter().filter_map(|i| road.quiz.get(*i));
    all.map(|q| first_line(&q.question)).collect()
}

/// Tells the model how far the person is in the newest course; nothing without one.
pub fn progress(path: &[Message], marks: &HashMap<String, Marks>) -> Option<String> {
    let all = outlines(path);
    let last = &all.last()?.road;
    let none = Marks::new();
    let mut out = format!(
        "The user is working through the roadmap \"{}\" with {} phases: {}.",
        last.title,
        last.phases.len(),
        last.phases.join(" | ")
    );
    for o in all.iter().filter(|o| o.road.same_course(last)) {
        let tally = Tally::of(&o.road, o.part, marks.get(&o.message).unwrap_or(&none));
        let done: Vec<&str> = (o.road.topics.iter().zip(&tally.ticked))
            .filter(|(_, t)| **t)
            .map(|(t, _)| t.title.as_str())
            .collect();
        out.push_str(&format!(
            "\nPhase {}: {} of {} topics ticked off",
            o.road.phase,
            done.len(),
            o.road.topics.len()
        ));
        if !done.is_empty() && !tally.over() {
            out.push_str(&format!(" ({})", done.join("; ")));
        }
        if tally.answered() > 0 {
            let (right, asked) = (tally.right, tally.picked.len());
            out.push_str(&format!(", {right} of {asked} quiz questions right"));
        }
        let wrong = missed(&o.road, &tally);
        if !wrong.is_empty() {
            out.push_str(&format!(", missed: {}", wrong.join(" / ")));
        }
        out.push('.');
    }
    Some(out)
}

/// The message that asks for the phase after `road`.
pub fn ask_next(road: &Roadmap, tally: &Tally) -> Option<String> {
    let n = road.next_phase()?;
    let mut out = text::ASK_PHASE
        .replace("{n}", &n.to_string())
        .replace("{title}", &road.title);
    match road.phase_name(n) {
        "" => out.push('.'),
        name => out.push_str(&format!(": {name}.")),
    }
    let wrong = missed(road, tally);
    if !wrong.is_empty() {
        out.push_str(&format!("\n\n{}", text::ASK_AGAIN));
        for q in wrong {
            out.push_str(&format!("\n- {q}"));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::super::marks::tests::{marks, message, phase};
    use super::super::roadmap::read;
    use super::*;

    fn road(n: usize) -> Roadmap {
        let path = [message("a", MessageKind::Assistant, &phase(n))];
        outlines(&path).remove(0).road
    }

    #[test]
    fn ticks_are_written_into_the_list() {
        let md = "Do:\n\n- [ ] one\n  - [x] two\n\n```\n- [ ] code\n```\n\n1. [ ] three\n";
        let kept = marks(&[("w0/1.0", "1"), ("w0/1.1", "0"), ("w0/3.0", "1")]);
        let out = ticked(md, "w0", &kept);
        assert_eq!(
            out,
            "Do:\n\n- [x] one\n  - [ ] two\n\n```\n- [ ] code\n```\n\n1. [x] three\n"
        );
        assert_eq!(ticked(md, "w1", &kept), md);
    }

    #[test]
    fn a_person_reads_a_roadmap_as_markdown() {
        let said = format!("{}\n<aureo:next>\n- Go on\n</aureo:next>", phase(1));
        let kept = marks(&[("r1.t0", "1"), ("r1.t0/0.0", "1")]);
        let out = plain(&said, &kept);
        for part in [
            "Go.\n\n# Rust",
            "Phase 1 of 3: P1",
            "2. P2",
            "## A1 \u{2713}",
            "- [x] try it",
            "## B1\n",
            "1. Q1?",
            "Answer: yes",
        ] {
            assert!(out.contains(part), "{part}: {out}");
        }
        assert!(!out.contains("aureo") && !out.contains("Go on"));
        assert_eq!(plain("a - [ ] b", &Marks::new()), "a - [ ] b");
    }

    #[test]
    fn the_model_gets_only_the_newest_phase_in_full() {
        let path = vec![
            message("a", MessageKind::Assistant, &phase(1)),
            message("u", MessageKind::User, "next"),
            message("b", MessageKind::Assistant, &phase(2)),
            message(
                "c",
                MessageKind::Assistant,
                "Sure.\n<aureo:next>\n- x\n</aureo:next>",
            ),
        ];
        let kept = HashMap::from([("b".to_string(), marks(&[("r1.t0", "1"), ("r1.q0", "0")]))]);
        let out = told(path.clone(), &kept);
        assert!(out[0].content.contains("phase 1 of 3") && out[0].content.contains("A1; B1"));
        assert!(!out[0].content.contains("text 1") && !out[0].content.contains("<aureo"));
        assert!(out[2].content.contains("text 2") && out[2].content.contains("- [x] yes"));
        assert_eq!(
            (out[1].content.as_str(), out[3].content.as_str()),
            ("next", "Sure.")
        );
        let note = progress(&path, &kept).expect("a course");
        assert!(
            note.contains("P1 | P2 | P3") && note.contains("Phase 1: 0 of 2"),
            "{note}"
        );
        assert!(
            note.contains("Phase 2: 1 of 2 topics ticked off (A2)"),
            "{note}"
        );
        assert!(note.contains("missed: Q2?"), "{note}");
        assert!(progress(&path[1..2], &kept).is_none());
    }

    #[test]
    fn a_written_block_reads_the_same() {
        let one = road(1);
        let written = block(&one, 1, &Marks::new());
        let (head, rest) = written["<aureo:roadmap".len()..]
            .split_once('>')
            .expect("tag");
        assert_eq!(
            read(head, rest.trim_end_matches("</aureo:roadmap>"), true),
            one
        );
    }

    #[test]
    fn the_next_phase_is_asked_for_with_what_was_missed() {
        let one = road(1);
        let kept = marks(&[("r1.q0", "0")]);
        let said = ask_next(&one, &Tally::of(&one, 1, &kept)).expect("phase 2");
        assert!(
            said.starts_with("Start phase 2 of \u{201c}Rust\u{201d}: P2."),
            "{said}"
        );
        assert!(said.ends_with("\n- Q1?"));
        assert!(!ask_next(&one, &Tally::default())
            .expect("phase 2")
            .contains("Q1"));
        assert_eq!(ask_next(&road(3), &Tally::default()), None);
    }
}
