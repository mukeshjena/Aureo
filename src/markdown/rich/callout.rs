//! Quotes that begin with `[!NOTE]` and the like stand out as a callout with a title.

use super::super::parser::{Block, Inline};
use super::words;
use crate::ui::components::icon::Glyph;

/// What a callout is for, which decides its colour and icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
    /// A ready answer, for example for an interview.
    Answer,
}

impl Tone {
    fn of(word: &str) -> Option<Self> {
        Some(match word.to_ascii_lowercase().as_str() {
            "note" | "info" | "example" | "definition" => Self::Note,
            "tip" | "hint" | "success" => Self::Tip,
            "important" | "key" | "remember" | "summary" => Self::Important,
            "warning" | "attention" => Self::Warning,
            "caution" | "danger" | "error" => Self::Caution,
            "answer" | "interview answer" | "question" => Self::Answer,
            _ => return None,
        })
    }

    pub fn class(self) -> &'static str {
        match self {
            Self::Note => "callout blue",
            Self::Tip => "callout teal",
            Self::Important => "callout purple",
            Self::Warning => "callout amber",
            Self::Caution => "callout red",
            Self::Answer => "callout answer",
        }
    }

    pub fn glyph(self) -> Glyph {
        match self {
            Self::Note | Self::Warning => Glyph::Info,
            Self::Tip => Glyph::Bulb,
            Self::Important => Glyph::Bolt,
            Self::Caution => Glyph::Shield,
            Self::Answer => Glyph::Chats,
        }
    }
}

/// Longest words behind the mark that are taken for a title.
const TITLE_CHARS: usize = 48;

/// The tone and title of `[!NOTE] title`, and the words behind it that are no title.
fn mark(line: &str) -> Option<(Tone, String, &str)> {
    let (word, rest) = line.trim_start().strip_prefix("[!")?.split_once(']')?;
    let word = word.trim();
    let tone = Tone::of(word)?;
    let name = match word.to_ascii_lowercase().as_str() {
        "note" | "info" => words::NOTE.to_string(),
        "tip" => words::TIP.to_string(),
        "important" => words::IMPORTANT.to_string(),
        "warning" => words::WARNING.to_string(),
        "caution" => words::CAUTION.to_string(),
        "answer" => words::ANSWER.to_string(),
        other => {
            let mut letters = other.chars();
            let first = letters.next().map(|c| c.to_ascii_uppercase());
            first.into_iter().chain(letters).collect()
        }
    };
    Some((tone, name, rest.trim()))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Callout {
    pub tone: Tone,
    pub title: String,
    pub body: Vec<Block>,
}

/// A quote as a callout, when it begins with a mark.
pub fn find(quote: &[Block]) -> Option<Callout> {
    let (Block::Para(first), after) = quote.split_first()? else {
        return None;
    };
    // The mark arrives in pieces, as it could have become a link.
    let end = first.iter().position(|i| !matches!(i, Inline::Text(_)));
    let (lead, rest) = first.split_at(end.unwrap_or(first.len()));
    let line: String = lead
        .iter()
        .map(|i| match i {
            Inline::Text(t) => t.as_str(),
            _ => "",
        })
        .collect();
    let (tone, mut title, own) = mark(&line)?;
    let ends_line = matches!(rest.first(), None | Some(Inline::Break));
    let more = rest.len() > 1 || !after.is_empty();
    let mut words: Vec<Inline> = Vec::new();
    let is_title = !own.is_empty() && ends_line && more && own.chars().count() <= TITLE_CHARS;
    if is_title {
        title = own.trim_end_matches(':').to_string();
    } else if !own.is_empty() {
        words.push(Inline::Text(format!("{own} ")));
    }
    let skip = usize::from(ends_line && words.is_empty() && !rest.is_empty());
    words.extend(rest[skip..].iter().cloned());
    let mut body = Vec::new();
    if !words.is_empty() {
        body.push(Block::Para(words));
    }
    body.extend(after.iter().cloned());
    Some(Callout { tone, title, body })
}

/// A line of a callout's mark in plain words, for copying and reading aloud.
pub fn plain(line: &str) -> Option<String> {
    let inner = line.trim_start().strip_prefix('>')?;
    let (_, name, rest) = mark(inner)?;
    Some(if rest.is_empty() {
        format!("{name}:")
    } else {
        format!("{name}: {rest}")
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::parser::parse;
    use super::*;

    fn of(text: &str) -> Option<Callout> {
        match &parse(text)[0] {
            Block::Quote(q) => find(q),
            _ => None,
        }
    }

    #[test]
    fn marks_become_callouts() {
        let c = of("> [!NOTE]\n> Kafka keeps **events**.\n>\n> More.").expect("callout");
        assert_eq!(
            (c.tone, c.title.as_str(), c.body.len()),
            (Tone::Note, "Note", 2)
        );
        let c = of("> [!ANSWER] Interview answer\n> Kafka is a log.").expect("callout");
        assert_eq!(
            (c.tone, c.title.as_str()),
            (Tone::Answer, "Interview answer")
        );
        assert_eq!(c.body, parse("Kafka is a log."));
        // Everything on one line is no title.
        let c = of("> [!tip] Use **keys** for order.").expect("callout");
        assert_eq!((c.title.as_str(), c.body.len()), ("Tip", 1));
    }

    #[test]
    fn other_quotes_stay_quotes() {
        assert!(of("> just said").is_none());
        assert!(of("> [!nonsense] x").is_none());
        assert!(of("> [link](https://a.b) x").is_none());
    }

    #[test]
    fn marks_can_be_said() {
        assert_eq!(plain("> [!NOTE]").as_deref(), Some("Note:"));
        assert_eq!(plain("> [!TIP] Do it").as_deref(), Some("Tip: Do it"));
        assert_eq!(plain("> hello"), None);
    }
}
