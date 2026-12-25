//! What the person ticked and answered in a message, and how far that brings them.

use std::collections::{BTreeMap, HashMap};

use super::roadmap::Roadmap;
use super::{may_hold, parts, Part};
use crate::domain::{Message, MessageKind};

/// The marks in one message: a value for each place that was touched.
pub type Marks = BTreeMap<String, String>;

/// Where the check boxes of part `n` are kept.
pub fn words_scope(n: usize) -> String {
    format!("w{n}")
}

/// The place of topic `i` of the roadmap in part `n`; its own check boxes are kept below it.
pub fn topic_slot(n: usize, i: usize) -> String {
    format!("r{n}.t{i}")
}

/// The place of the option picked for question `i`.
pub fn answer_slot(n: usize, i: usize) -> String {
    format!("r{n}.q{i}")
}

/// Set once question `i` was answered wrong, and kept when it is tried again.
pub fn missed_slot(n: usize, i: usize) -> String {
    format!("r{n}.m{i}")
}

/// The place of a check box, by its piece of the text and its number in there.
pub fn task_slot(scope: &str, chunk: usize, n: usize) -> String {
    format!("{scope}/{chunk}.{n}")
}

/// How far one phase is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tally {
    pub ticked: Vec<bool>,
    /// The option picked for each question.
    pub picked: Vec<Option<usize>>,
    /// Questions whose picked option is right.
    pub right: usize,
    /// Questions that were answered wrong at least once.
    pub missed: Vec<usize>,
}

impl Tally {
    /// Of the roadmap in part `n` of a message with these marks.
    pub fn of(road: &Roadmap, n: usize, marks: &Marks) -> Self {
        let ticked = (0..road.topics.len())
            .map(|i| marks.get(&topic_slot(n, i)).is_some_and(|v| v == "1"))
            .collect();
        let picked: Vec<Option<usize>> = road
            .quiz
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let at = marks.get(&answer_slot(n, i))?.parse().ok()?;
                (at < q.options.len()).then_some(at)
            })
            .collect();
        let good = |i: usize| picked[i].is_some_and(|p| road.quiz[i].right.contains(&p));
        let right = (0..picked.len()).filter(|i| good(*i)).count();
        let missed = (0..picked.len())
            .filter(|i| {
                marks.contains_key(&missed_slot(n, *i)) || (picked[*i].is_some() && !good(*i))
            })
            .collect();
        Self {
            ticked,
            right,
            missed,
            picked,
        }
    }

    /// Everything there is to do in the phase.
    pub fn steps(&self) -> usize {
        self.ticked.len() + self.picked.len()
    }

    pub fn done(&self) -> usize {
        self.ticked.iter().filter(|t| **t).count() + self.answered()
    }

    pub fn answered(&self) -> usize {
        self.picked.iter().flatten().count()
    }

    /// Everything is ticked and answered.
    pub fn over(&self) -> bool {
        self.steps() > 0 && self.done() == self.steps()
    }

    /// From 0 to 1.
    pub fn share(&self) -> f64 {
        self.done() as f64 / self.steps().max(1) as f64
    }

    /// The first topic without a tick.
    pub fn next_topic(&self) -> Option<usize> {
        self.ticked.iter().position(|t| !t)
    }
}

/// A phase somewhere in a chat.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub message: String,
    pub part: usize,
    pub road: Roadmap,
}

/// Every phase in the messages, oldest first.
pub fn outlines(path: &[Message]) -> Vec<Outline> {
    let replies = path
        .iter()
        .filter(|m| m.kind == MessageKind::Assistant && may_hold(&m.content));
    replies
        .flat_map(|m| {
            parts(&m.content, true).into_iter().filter_map(|p| match p {
                Part::Roadmap(part, road) => Some(Outline {
                    message: m.id.clone(),
                    part,
                    road: *road,
                }),
                _ => None,
            })
        })
        .collect()
}

/// How far each phase of the course is, from 0 to 1. `own` is how far `road` itself is.
pub fn shares(
    road: &Roadmap,
    own: f64,
    all: &[Outline],
    marks: &HashMap<String, Marks>,
) -> Vec<f64> {
    let none = Marks::new();
    (1..=road.phases.len())
        .map(|phase| {
            if phase == road.phase {
                return own;
            }
            let mut same = all.iter().rev().filter(|o| o.road.same_course(road));
            match same.find(|o| o.road.phase == phase) {
                Some(o) => {
                    let marks = marks.get(&o.message).unwrap_or(&none);
                    Tally::of(&o.road, o.part, marks).share()
                }
                // An earlier phase that is not in this chat was done somewhere else.
                None if phase < road.phase => 1.0,
                None => 0.0,
            }
        })
        .collect()
}

/// The whole course in percent; 100 only when nothing is left.
pub fn percent(shares: &[f64]) -> u32 {
    let sum: f64 = shares.iter().sum();
    (sum * 100.0 / shares.len().max(1) as f64 + 1e-6) as u32
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn message(id: &str, kind: MessageKind, content: &str) -> Message {
        let made = crate::agent::context::message(kind, content.into());
        Message {
            id: id.into(),
            ..made
        }
    }

    pub fn phase(n: usize) -> String {
        format!(
            "Go.\n<aureo:roadmap title=\"Rust\" phase=\"{n}\" name=\"P{n}\">\nphases: P1 | P2 | P3\n\
# A{n}\ntext {n}\n- [ ] try it\n# B{n}\nmore\n? Q{n}?\n- [ ] no\n- [x] yes\n! because\n</aureo:roadmap>"
        )
    }

    pub fn marks(list: &[(&str, &str)]) -> Marks {
        let owned = |(k, v): &(&str, &str)| ((*k).to_string(), (*v).to_string());
        list.iter().map(owned).collect()
    }

    #[test]
    fn a_phase_is_over_when_all_is_ticked_and_answered() {
        let all = outlines(&[message("a", MessageKind::Assistant, &phase(1))]);
        let (o, mut m) = (&all[0], Marks::new());
        assert_eq!(o.part, 1);
        m.insert(topic_slot(1, 0), "1".into());
        m.insert(answer_slot(1, 0), "0".into());
        let t = Tally::of(&o.road, 1, &m);
        assert_eq!((t.done(), t.steps(), t.right, t.over()), (2, 3, 0, false));
        assert_eq!(
            (t.missed.as_slice(), t.next_topic()),
            ([0].as_slice(), Some(1))
        );
        m.insert(topic_slot(1, 1), "1".into());
        m.insert(answer_slot(1, 0), "1".into());
        m.insert(missed_slot(1, 0), "1".into());
        let t = Tally::of(&o.road, 1, &m);
        // Right in the end, but still worth another look.
        assert!(t.over() && t.right == 1 && t.missed == [0]);
        m.insert(answer_slot(1, 0), "9".into());
        assert_eq!(Tally::of(&o.road, 1, &m).answered(), 0);
        assert!(!Tally::default().over());
    }

    #[test]
    fn progress_is_carried_from_phase_to_phase() {
        let path = [
            message("a", MessageKind::Assistant, &phase(1)),
            message("u", MessageKind::User, "next"),
            message("b", MessageKind::Assistant, &phase(2)),
        ];
        let all = outlines(&path);
        let done = marks(&[("r1.t0", "1"), ("r1.t1", "1"), ("r1.q0", "1")]);
        let kept = HashMap::from([("a".to_string(), done)]);
        let two = &all[1].road;
        assert_eq!(shares(two, 0.0, &all, &kept), [1.0, 0.0, 0.0]);
        assert_eq!(percent(&shares(two, 0.0, &all, &kept)), 33);
        assert_eq!(percent(&shares(two, 0.99, &all, &kept)), 66);
        assert_eq!(percent(&[1.0, 1.0, 1.0]), 100);
        // Phase 1 is in another chat.
        assert_eq!(shares(two, 0.5, &all[1..], &kept), [1.0, 0.5, 0.0]);
        assert_eq!(shares(&all[0].road, 1.0, &all, &kept), [1.0, 0.0, 0.0]);
    }
}
