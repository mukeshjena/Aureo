//! Blocks of a reply that are more than text: a phase of a learning roadmap, and the next
//! messages the model suggests. Models write them as `<aureo:roadmap>` and `<aureo:next>`.

pub mod hints;
pub mod marks;
pub mod next;
pub mod roadmap;
pub mod words;

use crate::agent::protocol::ask::tag_end;
use crate::online::ran::{pieces, Piece, Ran};
use crate::online::web::Look;
use roadmap::Roadmap;

const OPEN: &str = "<aureo:";
/// An opening tag is over after this many lines, whether or not it was closed.
const TAG_LINES: usize = 4;

/// Follows code fences from line to line.
#[derive(Default)]
pub struct Fence(Option<(char, usize)>);

impl Fence {
    /// Code goes on after the last line.
    pub fn open(&self) -> bool {
        self.0.is_some()
    }

    /// True when the line is code, or one of the fences around it.
    pub fn holds(&mut self, line: &str) -> bool {
        let line = line.trim();
        let Some(mark) = line.chars().next().filter(|c| matches!(c, '`' | '~')) else {
            return self.0.is_some();
        };
        let count = line.chars().take_while(|c| *c == mark).count();
        match self.0 {
            Some((open, most)) => {
                if open == mark && count >= most && line.len() == count {
                    self.0 = None;
                }
                true
            }
            // "```like this```" is code within a line.
            None if count >= 3 && !line[count..].contains(mark) => {
                self.0 = Some((mark, count));
                true
            }
            None => false,
        }
    }
}

/// A block as it stands in a text.
struct Tag<'a> {
    start: usize,
    /// Behind the closing tag, or behind all that belongs to a block without one.
    end: usize,
    /// The values in the opening tag; `None` while it is still arriving.
    head: Option<&'a str>,
    inner: &'a str,
    closed: bool,
}

/// Length of the opening tag at the start of `text`, and of its values.
fn head_len(text: &str) -> Option<(usize, usize)> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next().unwrap_or_default();
    let mut most = first.len();
    for line in lines.take(TAG_LINES) {
        // Values may stand on lines of their own.
        if !line.contains('=') && line.trim() != ">" {
            break;
        }
        most += line.len();
    }
    match tag_end(&text[..most]) {
        Some(at) => Some((at + 1, at)),
        // The `>` was forgotten.
        None => first.ends_with('\n').then_some((first.len(), first.len())),
    }
}

/// The first block that begins a line, is not inside fenced code and has one of the names
/// `is` knows.
fn find<'a>(text: &'a str, is: fn(&str) -> bool) -> Option<Tag<'a>> {
    let (mut at, mut fence) = (0, Fence::default());
    for line in text.split_inclusive('\n') {
        let begin = line.trim_start();
        let start = at + line.len() - begin.len();
        at += line.len();
        if fence.holds(line) {
            continue;
        }
        let Some(after) = begin.strip_prefix(OPEN) else {
            continue;
        };
        let name: String = after
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
            .collect();
        if !is(&name.to_lowercase()) {
            continue;
        }
        let from = start + OPEN.len() + name.len();
        let Some((len, values)) = head_len(&text[from..]) else {
            return Some(Tag {
                start,
                end: text.len(),
                head: None,
                inner: "",
                closed: false,
            });
        };
        let head = &text[from..from + values];
        let body = from + len;
        if head.trim_end().ends_with('/') {
            return Some(Tag {
                start,
                end: body,
                head: Some(head),
                inner: "",
                closed: true,
            });
        }
        let close = format!("</aureo:{name}>");
        let found = text[body..].find(&close).map(|i| body + i);
        let (stop, end) = match found {
            Some(i) => (i, i + close.len()),
            None => {
                let stop = body + next_open(&text[body..]);
                (stop, stop)
            }
        };
        return Some(Tag {
            start,
            end,
            head: Some(head),
            inner: &text[body..stop],
            closed: found.is_some(),
        });
    }
    None
}

/// Where another block begins, which ends one that was never closed.
fn next_open(text: &str) -> usize {
    let (mut at, mut fence) = (0, Fence::default());
    for line in text.split_inclusive('\n') {
        if !fence.holds(line) && line.trim_start().starts_with(OPEN) {
            return at;
        }
        at += line.len();
    }
    text.len()
}

/// The value of `name` in an opening tag, with or without quotes.
fn attr(head: &str, name: &str) -> Option<String> {
    let lower = head.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find(name) {
        let at = from + i;
        from = at + name.len();
        let begins = head[..at].ends_with(|c: char| c.is_whitespace() || matches!(c, '"' | '\''));
        let Some(value) = head[from..].trim_start().strip_prefix('=') else {
            continue;
        };
        if !begins {
            continue;
        }
        let value = value.trim_start();
        let value = match value.chars().next()? {
            q @ ('"' | '\'') => value[1..].split(q).next(),
            _ => value.split([' ', '\n', '/']).next(),
        };
        return value.map(|v| v.replace('\n', " ").trim().to_string());
    }
    None
}

/// `text` without the first letters of a block that is still arriving on its last line.
fn without_beginning(text: &str) -> &str {
    let line = text.rfind('\n').map_or(0, |n| n + 1);
    let last = text[line..].trim_start();
    let begun = OPEN.starts_with(last) || (last.starts_with(OPEN) && !last.contains('>'));
    if !last.is_empty() && begun {
        &text[..line]
    } else {
        text
    }
}

/// A part of a reply, with the number its marks are kept under.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Words(usize, String),
    Roadmap(usize, Box<Roadmap>),
    Ran(Ran),
    /// Searches that follow each other.
    Looks(Vec<Look>),
    /// Files handed over at the end.
    Made(Vec<String>),
}

fn add(out: &mut Vec<Part>, words: &str) {
    if !words.trim().is_empty() {
        let number = numbered(out);
        out.push(Part::Words(number, words.trim_matches('\n').to_string()));
    }
}

/// How many parts have a number, which is the number of the next one.
fn numbered(parts: &[Part]) -> usize {
    let numbered = parts
        .iter()
        .filter(|p| !matches!(p, Part::Ran(_) | Part::Looks(_) | Part::Made(_)));
    numbered.count()
}

/// A reply in its parts, without the suggested messages. While it still arrives (`finished` is
/// false) a roadmap grows and nothing of its tags shows.
pub fn parts(reply: &str, finished: bool) -> Vec<Part> {
    let mut out = Vec::new();
    for piece in pieces(reply) {
        let text = match piece {
            Piece::Ran(ran) => {
                out.push(Part::Ran(ran));
                continue;
            }
            Piece::Looked(look) => {
                match out.last_mut() {
                    Some(Part::Looks(looks)) => looks.push(look),
                    _ => out.push(Part::Looks(vec![look])),
                }
                continue;
            }
            Piece::Made(files) => {
                out.push(Part::Made(files));
                continue;
            }
            Piece::Words(text) => next::split(&crate::markdown::rich::ended(&text), finished).0,
        };
        let mut rest = text.as_str();
        while let Some(tag) = find(rest, roadmap::is_name) {
            add(&mut out, &rest[..tag.start]);
            if let Some(head) = tag.head {
                let road = roadmap::read(head, tag.inner, tag.closed || finished);
                let number = numbered(&out);
                out.push(Part::Roadmap(number, Box::new(road)));
            }
            rest = &rest[tag.end..];
        }
        let end = if finished {
            rest
        } else {
            without_beginning(rest)
        };
        add(&mut out, end);
    }
    out
}

/// True when there may be one of these blocks in the text.
fn may_hold(text: &str) -> bool {
    text.contains(OPEN) || matches!(next::spelled(text), std::borrow::Cow::Owned(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawing_without_an_end_hides_nothing() {
        for end in ["</svg>```", "</svg>"] {
            let said = format!("<aureo:roadmap title=\"Bikes\" phase=\"1\" name=\"A\">\nphases: A | B\n# One\nText\n```svg\n<svg>\n{end}\n# Two\nMore\n? Why\n- [x] yes\n- [ ] no\n</aureo:roadmap>\nDone.");
            let all = parts(&said, true);
            let Part::Roadmap(_, road) = &all[0] else {
                panic!("{all:?}")
            };
            assert_eq!((road.topics.len(), road.quiz.len()), (2, 1), "{end}");
            assert_eq!(all.len(), 2, "{end}");
        }
    }

    #[test]
    fn values_are_read_with_and_without_quotes() {
        let head = " title=\"C# > zero\" phase=2 name='Don\u{2019}t stop'";
        assert_eq!(attr(head, "title").as_deref(), Some("C# > zero"));
        assert_eq!(attr(head, "phase").as_deref(), Some("2"));
        assert_eq!(attr(head, "name").as_deref(), Some("Don\u{2019}t stop"));
        assert_eq!(attr(head, "of"), None);
        assert_eq!(attr(" subtitle=\"x\"", "title"), None);
    }

    #[test]
    fn a_fence_ends_only_with_its_own_mark() {
        let mut f = Fence::default();
        let held: Vec<bool> = ["a", "````md", "```", "# x", "````", "b", "```x```"]
            .iter()
            .map(|l| f.holds(l))
            .collect();
        assert_eq!(held, [false, true, true, true, true, false, false]);
    }

    #[test]
    fn parts_keep_their_order_and_number() {
        let text = "Here it is.\n<aureo:roadmap title=\"T\" phase=\"1\" name=\"N\">\n# A\nx\n</aureo:roadmap>\nGood luck!\n<aureo:next>\n- Go on\n</aureo:next>";
        let all = parts(text, true);
        assert_eq!(all.len(), 3, "{all:?}");
        assert!(matches!(&all[0], Part::Words(0, w) if w == "Here it is."));
        assert!(matches!(&all[1], Part::Roadmap(1, r) if r.title == "T" && r.topics.len() == 1));
        assert!(matches!(&all[2], Part::Words(2, w) if w == "Good luck!"));
        for cut in (0..=text.len()).filter(|i| text.is_char_boundary(*i)) {
            for part in parts(&text[..cut], false) {
                match part {
                    Part::Words(_, w) => assert!(!w.contains('<'), "{cut}: {w}"),
                    Part::Roadmap(_, r) => {
                        assert!(!format!("{r:?}").contains("aureo"), "{cut}: {r:?}");
                    }
                    Part::Ran(_) | Part::Looks(_) | Part::Made(_) => {}
                }
            }
        }
    }

    #[test]
    fn a_block_shown_as_code_stays_as_it_is() {
        let text = "Write:\n```\n<aureo:roadmap title=\"x\">\n<aureo:next>\n- a\n```\ndone";
        assert_eq!(parts(text, true), [Part::Words(0, text.to_string())]);
    }
}
