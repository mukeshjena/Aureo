//! An answer as it is heard: the words without links, marks and signs nobody says, cut into
//! sentences while it is still being written.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use super::parser::dollars;
use super::rich::said;
use crate::online::content::{site, CITE_MARK};

/// Shortened words whose dot ends no sentence.
const SHORT: [&str; 11] = [
    "Mr", "Mrs", "Ms", "Dr", "Prof", "St", "vs", "No", "e.g", "i.e", "approx",
];

/// What is said for the commands of a formula; any other is said by its name.
const SIGNS: [(&str, &str); 16] = [
    ("times", "times"),
    ("cdot", "times"),
    ("div", "divided by"),
    ("pm", "plus or minus"),
    ("leq", "at most"),
    ("le", "at most"),
    ("geq", "at least"),
    ("ge", "at least"),
    ("neq", "is not"),
    ("approx", "is about"),
    ("infty", "infinity"),
    ("to", "to"),
    ("rightarrow", "to"),
    ("left", ""),
    ("right", ""),
    ("text", ""),
];

/// Markdown reduced to what should be read aloud: no code blocks, pictures, check boxes, sources
/// or addresses. A diagram is read as its boxes and arrows, a table row by row.
pub fn speakable(markdown: &str) -> String {
    let told = said::spoken(markdown);
    let ready = dollars::ready(&told);
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH;
    let mut out = String::with_capacity(ready.len());
    let mut hidden = 0usize;
    // Where the words of the open link began.
    let mut link = None;
    let mut numbers: Vec<Option<u64>> = Vec::new();
    for event in Parser::new_ext(&ready, options) {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::Image { .. }) => hidden += 1,
            Event::End(TagEnd::CodeBlock | TagEnd::Image) => hidden = hidden.saturating_sub(1),
            _ if hidden > 0 => {}
            Event::Start(Tag::Link { .. }) => link = Some(out.len()),
            Event::End(TagEnd::Link) => {
                let from = link.take().unwrap_or(out.len());
                let words = out[from..].trim();
                let number = !words.is_empty() && words.chars().all(|c| c.is_ascii_digit());
                if words.starts_with(CITE_MARK) || number {
                    out.truncate(from);
                    let kept = out.trim_end_matches(' ').len();
                    out.truncate(kept);
                }
            }
            Event::Text(t) | Event::Code(t) => out.push_str(&t),
            Event::InlineMath(t) | Event::DisplayMath(t) => out.push_str(&formula(&t)),
            Event::Html(_) | Event::InlineHtml(_) | Event::SoftBreak => out.push(' '),
            Event::HardBreak => line(&mut out),
            Event::Start(Tag::List(first)) => {
                line(&mut out);
                numbers.push(first);
            }
            Event::End(TagEnd::List(_)) => {
                numbers.pop();
            }
            Event::Start(Tag::Item) => {
                line(&mut out);
                if let Some(Some(n)) = numbers.last_mut() {
                    out.push_str(&format!("{n}. "));
                    *n += 1;
                }
            }
            Event::End(TagEnd::TableCell) => out.push_str(", "),
            Event::End(TagEnd::Heading(_) | TagEnd::TableHead | TagEnd::TableRow) => {
                let kept = out.trim_end_matches([',', ' ']).len();
                out.truncate(kept);
                if out.ends_with(|c: char| c.is_alphanumeric()) {
                    out.push('.');
                }
                line(&mut out);
            }
            Event::End(TagEnd::Paragraph | TagEnd::Item | TagEnd::BlockQuote(_)) => line(&mut out),
            _ => {}
        }
    }
    let lines: Vec<String> = out.lines().map(words).filter(|l| !l.is_empty()).collect();
    lines.join("\n")
}

/// Begins a new line, but leaves no empty one and none behind the number of a list.
fn line(out: &mut String) {
    let last = out.rsplit('\n').next().unwrap_or_default().trim();
    let number = last
        .strip_suffix('.')
        .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
    if !last.is_empty() && !number {
        out.push('\n');
    }
}

/// One line without numbers of sources, addresses, small pictures and left over marks.
fn words(line: &str) -> String {
    let mut plain = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let (before, after) = rest.split_at(open);
        let inner = after[1..].split_once(']').filter(|(n, _)| {
            n.chars().any(|c| c.is_ascii_digit())
                && n.chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, ',' | ' ' | '^' | '-'))
        });
        match inner {
            Some((_, next)) => {
                plain.push_str(before.trim_end());
                rest = next;
            }
            None => {
                plain.push_str(before);
                rest = &after[1..];
            }
        }
    }
    plain.push_str(rest);
    let mut out = String::with_capacity(plain.len());
    for word in plain.split_whitespace() {
        let word = match word.find("http://").or(word.find("https://")) {
            Some(at) => {
                let end = word
                    .trim_end_matches(['.', ',', ')', ';', ':', '!', '?'])
                    .len();
                let address = &word[at..end.max(at)];
                format!("{}{}{}", &word[..at], site(address), &word[end.max(at)..])
            }
            None => word.to_string(),
        };
        if !out.is_empty() {
            out.push(' ');
        }
        let mut picture = false;
        for c in word.chars() {
            let mark = matches!(c, '*' | '#' | '`' | '|' | '>' | '~' | ']' | CITE_MARK);
            // What joins small pictures also joins Indian letters, where it has to stay.
            let joins = matches!(c, '\u{FE0F}' | '\u{200D}');
            picture = matches!(u32::from(c), 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF)
                || (picture && joins);
            if !mark && !picture {
                out.push(if c == '_' { ' ' } else { c });
            }
        }
        while out.ends_with(' ') {
            out.pop();
        }
    }
    out
}

/// A formula in words, as far as simple means go.
fn formula(tex: &str) -> String {
    let mut out = String::with_capacity(tex.len());
    let mut rest = tex.trim();
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '\\' => {
                let len = rest
                    .find(|c: char| !c.is_ascii_alphabetic())
                    .unwrap_or(rest.len());
                let (name, after) = rest.split_at(len);
                rest = after;
                if let Some(whole) = matches!(name, "frac" | "dfrac" | "tfrac")
                    .then(|| group(rest))
                    .flatten()
                {
                    if let Some((below, next)) = group(whole.1) {
                        out.push_str(&format!(" {} over {} ", formula(whole.0), formula(below)));
                        rest = next;
                        continue;
                    }
                }
                let said = SIGNS.iter().find(|(n, _)| *n == name).map(|(_, s)| *s);
                match (name, said) {
                    ("sqrt", _) => out.push_str(" the root of "),
                    // `\,` and the like are only gaps.
                    ("", _) => rest = rest.get(1..).unwrap_or_default(),
                    (_, said) => out.push_str(&format!(" {} ", said.unwrap_or(name))),
                }
            }
            '^' => {
                let (power, next) = group(rest).unwrap_or_else(|| {
                    rest.split_at(rest.chars().next().map_or(0, char::len_utf8))
                });
                rest = next;
                match power.trim() {
                    "2" => out.push_str(" squared "),
                    "3" => out.push_str(" cubed "),
                    p => out.push_str(&format!(" to the power of {} ", formula(p))),
                }
            }
            '=' => out.push_str(" equals "),
            '+' => out.push_str(" plus "),
            '-' => out.push_str(" minus "),
            '*' => out.push_str(" times "),
            '/' => out.push_str(" over "),
            '{' | '}' | '_' | '&' => out.push(' '),
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What stands in the braces at the start, and what follows them.
fn group(text: &str) -> Option<(&str, &str)> {
    let inner = text.trim_start().strip_prefix('{')?;
    let mut deep = 1;
    for (at, c) in inner.char_indices() {
        match c {
            '{' => deep += 1,
            '}' => deep -= 1,
            _ => {}
        }
        if deep == 0 {
            return Some((&inner[..at], &inner[at + 1..]));
        }
    }
    None
}

/// Bytes of `text` that end in a finished sentence, so they can be spoken already.
pub fn speak_end(text: &str) -> usize {
    let mut end = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let gap = chars.peek().is_some_and(|(_, n)| n.is_whitespace());
        let stop = match c {
            // The full stops of Hindi, Chinese and Japanese need no gap behind them.
            '\n' | '\u{964}' | '\u{3002}' | '\u{FF01}' | '\u{FF1F}' => true,
            '.' => gap && !shortened(&text[..at]),
            '!' | '?' | ':' | ';' => gap,
            _ => false,
        };
        if stop {
            end = at + c.len_utf8();
        }
    }
    end
}

/// Whether the dot after `text` belongs to a shortened word or to the number of a list.
fn shortened(text: &str) -> bool {
    let from = text.rfind(char::is_whitespace).map_or(0, |at| {
        at + text[at..].chars().next().map_or(1, char::len_utf8)
    });
    let word = text[from..].trim_start_matches(['(', '"', '\'']);
    let first = text[..from].trim_end_matches(' ');
    let listed = (first.is_empty() || first.ends_with('\n'))
        && !word.is_empty()
        && word.chars().all(|c| c.is_ascii_digit());
    listed || SHORT.contains(&word)
}

/// What of `text` was not said yet. The text may have changed since: marks count for nothing,
/// words before the answer may be gone, and another model may have begun it again.
pub fn unsaid<'t>(text: &'t str, said: &str) -> &'t str {
    let letters = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).count();
    if letters(said) == 0 {
        return text;
    }
    let mut from = 0;
    while letters(&said[from..]) > 0 {
        if let Ok(end) = follow(text, &said[from..]) {
            return &text[end..];
        }
        from += next_sentence(&said[from..]);
    }
    // Another answer: it is said from the first sentence that differs.
    let differs = follow(text, said).unwrap_or_else(|at| at);
    &text[speak_end(&text[..differs])..]
}

/// Where the next sentence of `text` begins.
fn next_sentence(text: &str) -> usize {
    let marks = ['.', '!', '?', ':', ';', '\n', '\u{964}', '\u{3002}'];
    text.find(marks).map_or(text.len(), |at| {
        at + text[at..].chars().next().map_or(1, char::len_utf8)
    })
}

/// The end of `said` within `text`, which begins with it, or where the two part.
fn follow(text: &str, said: &str) -> Result<usize, usize> {
    let mut left = said.chars().filter(|c| c.is_alphanumeric()).peekable();
    for (at, c) in text.char_indices() {
        if left.peek().is_none() {
            // The marks that close the sentence belong to it.
            if c.is_whitespace() || c.is_alphanumeric() {
                return Ok(at);
            }
        } else if c.is_alphanumeric() && left.next() != Some(c) {
            return Err(at);
        }
    }
    // A shorter text than what was said has nothing new.
    Ok(text.len())
}

#[cfg(test)]
mod tests {
    use super::{formula, speak_end, speakable, unsaid};

    #[test]
    fn only_finished_sentences_are_spoken_early() {
        assert_eq!(speak_end("Hello there. And th"), 12);
        assert_eq!(speak_end("Pi is 3.14"), 0);
        assert_eq!(speak_end("One\ntwo"), 4);
        assert_eq!(speak_end("Ask Dr. Rao"), 0);
        assert_eq!(speak_end("1. Eggs"), 0);
        assert_eq!(speak_end("It was 1999. Then"), 12);
        let hindi = "मैं ठीक हूँ। आप";
        assert_eq!(&hindi[..speak_end(hindi)], "मैं ठीक हूँ।");
    }

    #[test]
    fn code_and_markup_are_not_read_aloud() {
        assert_eq!(speakable("- [ ] eggs\n- [x] milk"), "eggs\nmilk");
        assert_eq!(speakable("1. eggs\n2. milk"), "1. eggs\n2. milk");
        assert_eq!(speakable("1. eggs\n\n2. milk"), "1. eggs\n2. milk");
        let said = speakable("# Title\n**bold** `x`\n```py\nsecret()\n```\nafter");
        assert_eq!(said, "Title.\nbold x\nafter");
        let said = speakable("| a | b |\n|---|:-:|\n| 1 | 2 |\n\n```flow\nx -> y\n```\n");
        assert!(said.starts_with("a, b.\n1, 2.\n"), "{said}");
        assert!(!said.contains('-') && said.contains("x to y."));
    }

    #[test]
    fn sources_and_addresses_are_not_read_aloud() {
        let of = |t: &str| speakable(t);
        assert_eq!(
            of("Lima is the capital [1]. Yes [2, 3]."),
            "Lima is the capital. Yes."
        );
        assert_eq!(of("See [the guide](https://a.b/c?d=1)."), "See the guide.");
        assert_eq!(
            of("It rains [\u{2060}bbc.com](https://bbc.com/x)."),
            "It rains."
        );
        assert_eq!(
            of("Go to https://www.irctc.co.in/a/b."),
            "Go to irctc.co.in."
        );
        assert_eq!(of("Nice! 😀 Go 👨‍👩‍👧 on ✅"), "Nice! Go on");
        assert_eq!(of("क्‍या हाल है?"), "क्‍या हाल है?");
    }

    #[test]
    fn formulas_become_words() {
        assert_eq!(formula(r"E = mc^2"), "E equals mc squared");
        assert_eq!(formula(r"\frac{a+b}{2}"), "a plus b over 2");
        assert_eq!(formula(r"\sqrt{x} \leq \pi"), "the root of x at most pi");
        assert_eq!(
            speakable("It is $x^{10}$ now"),
            "It is x to the power of 10 now"
        );
    }

    #[test]
    fn nothing_is_said_twice_or_left_out() {
        assert_eq!(unsaid("One. Two.", ""), "One. Two.");
        assert_eq!(unsaid("One. Two.", "One."), " Two.");
        assert_eq!(unsaid("a, b.\nnext", "a b\n"), "\nnext");
        // The words before a search are gone in the end.
        assert_eq!(
            unsaid("It is Lima. Nice.", "Let me look. It is Lima."),
            " Nice."
        );
        // Another model began again.
        assert_eq!(unsaid("Hola. Two.", "One. Too."), "Hola. Two.");
        assert_eq!(unsaid("One. Three.", "One. Two."), " Three.");
        assert_eq!(unsaid("One.", "One. Two."), "");
    }
}
