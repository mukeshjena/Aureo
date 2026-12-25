//! Thoughts that a model writes into its answer, between tags, instead of sending them apart.

use super::StreamEvent;

/// The names of the tags.
const NAMES: [&str; 4] = ["think", "thinking", "thought", "thoughts"];

#[derive(Debug, Default)]
enum Place {
    /// Nothing but white space has come yet, or the first letters of a tag.
    #[default]
    Start,
    /// Between the tags; holds the closing one.
    Inside(String),
    Answer,
}

/// Takes the thoughts at the beginning of an answer out of its text while it arrives.
#[derive(Debug, Default)]
pub struct Thoughts {
    place: Place,
    held: String,
    /// Some were taken out, so the empty lines after them go too.
    any: bool,
}

/// Bytes at the end of `text` that may be the beginning of `tag`.
fn begun(text: &str, tag: &str) -> usize {
    (1..tag.len())
        .rev()
        .find(|&n| text.ends_with(&tag[..n]))
        .unwrap_or(0)
}

impl Thoughts {
    /// The next piece of the text: what of it belongs where.
    pub fn sort(&mut self, piece: &str) -> Vec<StreamEvent> {
        let mut out = Vec::new();
        self.held.push_str(piece);
        if matches!(self.place, Place::Start) {
            let begin = self.held.trim_start();
            let name = NAMES.iter().find(|n| {
                begin
                    .strip_prefix('<')
                    .and_then(|b| b.strip_prefix(**n))
                    .is_some_and(|b| b.starts_with('>'))
            });
            if let Some(name) = name {
                let rest = begin[name.len() + 2..].to_string();
                self.place = Place::Inside(format!("</{name}>"));
                self.held = rest;
                self.any = true;
            } else if NAMES.iter().any(|n| format!("<{n}>").starts_with(begin)) {
                return out;
            } else {
                if self.any {
                    self.held = begin.to_string();
                }
                self.place = Place::Answer;
            }
        }
        if let Place::Inside(end) = &self.place {
            if let Some(at) = self.held.find(end.as_str()) {
                let rest = self.held[at + end.len()..].to_string();
                self.held.truncate(at);
                out.extend(self.take(true));
                // Another round of thoughts may follow at once.
                self.place = Place::Start;
                out.extend(self.sort(rest.trim_start()));
                return out;
            }
            let keep = self
                .held
                .split_off(self.held.len() - begun(&self.held, end));
            out.extend(self.take(true));
            self.held = keep;
            return out;
        }
        out.extend(self.take(false));
        out
    }

    fn take(&mut self, thought: bool) -> Option<StreamEvent> {
        let text = std::mem::take(&mut self.held);
        (!text.is_empty()).then_some(if thought {
            StreamEvent::Reasoning(text)
        } else {
            StreamEvent::Text(text)
        })
    }

    /// What was held back when the answer ends.
    pub fn end(&mut self) -> Option<StreamEvent> {
        self.take(matches!(self.place, Place::Inside(_)))
    }
}

/// Takes away everything up to a closing tag that was never opened: the service swallowed the
/// first one. Tags that are only written about stay.
pub fn unopened(text: &mut String) -> Option<String> {
    let (at, tag) = NAMES
        .iter()
        .map(|n| format!("</{n}>"))
        .filter_map(|tag| text.find(&tag).map(|at| (at, tag)))
        .min()?;
    let before = &text[..at];
    let about = before.contains(&tag.replace('/', "")) || before.matches('`').count() % 2 == 1;
    // What the app itself is asked to do comes after thoughts, never in them.
    if about || before.contains("<aureo:") {
        return None;
    }
    let thoughts = before.to_string();
    *text = text[at + tag.len()..].trim_start().to_string();
    Some(thoughts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The answer and the thoughts, sent in pieces of `n` letters.
    fn sorted(text: &str, n: usize) -> (String, String) {
        let (mut t, mut said, mut thought) = (Thoughts::default(), String::new(), String::new());
        let letters: Vec<char> = text.chars().collect();
        let pieces = letters.chunks(n).map(|c| c.iter().collect::<String>());
        let mut all: Vec<StreamEvent> = pieces.flat_map(|p| t.sort(&p)).collect();
        all.extend(t.end());
        for e in all {
            match e {
                StreamEvent::Text(x) => said.push_str(&x),
                StreamEvent::Reasoning(x) => thought.push_str(&x),
                _ => {}
            }
        }
        (said, thought)
    }

    #[test]
    fn thoughts_at_the_beginning_are_told_apart() {
        for n in [1, 3, 7, 500] {
            let of = |text| sorted(text, n);
            let two = |a: &str, b: &str| (a.to_string(), b.to_string());
            assert_eq!(
                of("<thought>A < B, so *start*.</thought>I will."),
                two("I will.", "A < B, so *start*.")
            );
            assert_eq!(
                of("\n<think>\u{905}\n</think>\n\n<think>b</think>\nHi"),
                two("Hi", "\u{905}\nb")
            );
            assert_eq!(of("<think>never ends"), two("", "never ends"));
            // Other tags, and tags in the middle, belong to the answer.
            for plain in [
                "<aureo:run>ls</aureo:run>",
                "Use <think>a</think>.",
                "<th",
                "Hi",
            ] {
                assert_eq!(of(plain), two(plain, ""));
            }
        }
    }

    #[test]
    fn a_closing_tag_alone_ends_thoughts() {
        let of = |text: &str| {
            let mut t = text.to_string();
            let taken = unopened(&mut t);
            (t, taken)
        };
        let taken = Some("Let's start.".to_string());
        assert_eq!(of("Let's start.</thought>I will"), ("I will".into(), taken));
        for kept in [
            "It ends with `</think>` always",
            "Use <think>a</think>.",
            "Hi",
        ] {
            assert_eq!(of(kept), (kept.to_string(), None));
        }
    }
}
