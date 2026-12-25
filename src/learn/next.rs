//! The next messages a model suggests: the `<aureo:next>` block at the end of a reply.

use std::borrow::Cow;

use super::{find, may_hold, Fence, Tag, OPEN};
use crate::agent::protocol::{self, ask::listed};
use crate::storage::repos::code::{Entry, Kind};

/// Most suggestions that are shown.
const MOST: usize = 4;
/// How a closing tag begins.
const CLOSE: &str = "</aureo:";
/// Longer ones are not short messages, but text that got into the block by mistake.
const LONGEST: usize = 160;

/// The names models give the block.
pub fn is_name(name: &str) -> bool {
    matches!(
        name.replace(['_', '-'], "").as_str(),
        "next" | "nextmessages" | "nextprompts" | "suggest" | "suggestions" | "followups"
    )
}

/// The text with a block written properly whose tags lost their `aureo:`, as in `<next>`.
pub fn spelled(text: &str) -> Cow<'_, str> {
    let (mut at, mut fence) = (0, Fence::default());
    for line in text.split_inclusive('\n') {
        let begin = line.trim_start();
        let start = at + line.len() - begin.len();
        at += line.len();
        if fence.holds(line) || begin.starts_with(OPEN) {
            continue;
        }
        let tag = begin.strip_prefix('<').and_then(|t| t.split_once('>'));
        let Some((whole, _)) = tag else { continue };
        let name = whole.trim_start_matches("aureo");
        if is_name(&name.trim_start_matches([':', '_', '-', '.']).to_lowercase()) {
            let after = &text[start + whole.len() + 2..];
            let after = after.replace(&format!("</{whole}>"), "</aureo:next>");
            return Cow::Owned(format!("{}<aureo:next>{after}", &text[..start]));
        }
    }
    Cow::Borrowed(text)
}

/// One suggestion without its bullet, quotes and marks.
fn clean(line: &str) -> String {
    let line = listed(line).unwrap_or(line).replace("**", "");
    line.trim()
        .trim_matches(|c| {
            matches!(
                c,
                '"' | '\'' | '`' | '\u{201c}' | '\u{201d}' | '\u{ab}' | '\u{bb}'
            )
        })
        .trim()
        .to_string()
}

/// The suggestions between the tags.
fn read(inner: &str) -> Vec<String> {
    if let Ok(list) = serde_json::from_str::<Vec<String>>(inner.trim()) {
        return list.iter().map(|l| clean(l)).collect();
    }
    let lines: Vec<&str> = inner.lines().filter(|l| !l.trim().is_empty()).collect();
    let bullets: Vec<&&str> = lines.iter().filter(|l| listed(l).is_some()).collect();
    match lines.as_slice() {
        [one] if one.contains(" | ") => one.split(" | ").map(clean).collect(),
        // Words around a list are not suggestions.
        _ if !bullets.is_empty() => bullets.into_iter().map(|l| clean(l)).collect(),
        _ => lines.into_iter().map(clean).collect(),
    }
}

/// Bytes of a block without a closing tag that belong to it: its list, or its short lines.
fn own(inner: &str) -> usize {
    let (mut at, mut end, mut list) = (0, 0, false);
    for line in inner.split_inclusive('\n') {
        at += line.len();
        if line.trim().is_empty() {
            continue;
        }
        // The first marks of a line, or of the closing tag, while they arrive.
        let (t, marks) = (line.trim(), |c: char| {
            "-*\u{2022}.)".contains(c) || c.is_ascii_digit()
        });
        if CLOSE.starts_with(t) || t.starts_with(CLOSE) || t.chars().all(marks) {
            end = at;
            continue;
        }
        let bullet = listed(line).is_some();
        if !bullet && (list || line.chars().count() > LONGEST) {
            break;
        }
        list |= bullet;
        end = at;
    }
    end
}

/// What a block holds, and where in the text it ends.
fn taken(tag: &Tag<'_>, finished: bool) -> (usize, Vec<String>) {
    let len = match tag.closed || !finished {
        true => tag.inner.len(),
        false => own(tag.inner),
    };
    let fits = |one: &String| !one.is_empty() && one.chars().count() <= LONGEST;
    let list = read(&tag.inner[..len]).into_iter().filter(fits).collect();
    (tag.end - (tag.inner.len() - len), list)
}

/// Adds suggestions that are not there yet, as long as there is room.
fn join(out: &mut Vec<String>, more: Vec<String>) {
    for one in more {
        if out.len() < MOST && !out.contains(&one) {
            out.push(one);
        }
    }
}

/// Reads the block `text` begins with: its length and what it suggests.
pub fn take(text: &str, before: &mut Vec<String>) -> usize {
    match find(text, is_name).filter(|t| t.start == 0) {
        Some(tag) => {
            let (end, list) = taken(&tag, true);
            join(before, list);
            end
        }
        None => text.len(),
    }
}

/// The words of a text without its suggestions, and the suggestions. While the text still
/// arrives (`finished` is false) nothing of the block shows.
pub fn split(text: &str, finished: bool) -> (String, Vec<String>) {
    let text = &*spelled(text);
    let (mut words, mut out) = (String::new(), Vec::<String>::new());
    let mut rest = text;
    while let Some(tag) = find(rest, is_name) {
        words.push_str(&rest[..tag.start]);
        let (end, list) = taken(&tag, finished);
        join(&mut out, list);
        rest = &rest[end..];
    }
    if words.is_empty() && out.is_empty() && rest.len() == text.len() {
        return (text.to_string(), out);
    }
    words.push_str(rest);
    (words.trim_end().to_string(), out)
}

/// The text without the block, as the model gets it back.
pub fn without(text: &str) -> Cow<'_, str> {
    if may_hold(text) {
        split(text, true).0.into()
    } else {
        text.into()
    }
}

/// The suggestions under the newest answer of a coding session; none while something is still
/// to be done or went wrong.
pub fn of_session(entries: &[Entry]) -> Vec<String> {
    for e in entries.iter().rev() {
        match e.kind {
            Kind::Note if e.is_model_note() => {}
            Kind::Done if e.meta.contains("\"end\":\"done\"") => {}
            Kind::Done if e.meta.contains("\"end\":\"plan\"") => {}
            Kind::Assistant => {
                let said = protocol::parse(&e.content);
                let over = said.actions.is_empty() && said.cut.is_none();
                return if over { said.next } else { Vec::new() };
            }
            _ => break,
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPLY: &str =
        "All done.\n\n<aureo:next>\n- Add a test\n- \"Explain **line 3**\"\n</aureo:next>";

    #[test]
    fn the_block_is_read_and_cut_out() {
        let (words, next) = split(REPLY, true);
        assert_eq!(words, "All done.");
        assert_eq!(next, ["Add a test", "Explain line 3"]);
        assert_eq!(without(REPLY), "All done.");
        assert_eq!(split("a <b>\n", true), ("a <b>\n".to_string(), Vec::new()));
    }

    #[test]
    fn slips_of_small_models_are_understood() {
        for block in [
            "<aureo:next>\n- A\n- B",
            "<aureo:next>\n1. A\n2. B\n",
            "<aureo:next>\nA\nB\n</aureo:next>",
            "<aureo:next>A | B</aureo:next>",
            "<aureo:next>[\"A\", \"B\"]</aureo:next>",
            "<aureo:next>\nHere you go:\n- A\n- B\n- A\n</aureo:next>",
            "<aureo:next>A</aureo:next>\n<aureo:next>B</aureo:next>",
            "<aureo:suggestions>\n* A\n* B\n</aureo:suggestions>",
            "<next>\n- A\n- B\n</next>",
            "<aureo_next>\n- A\n- B\n</aureo:next>",
            "<suggestions>\n- A\n- B",
        ] {
            let (words, next) = split(&format!("Hi.\n{block}"), true);
            assert_eq!(
                (words.as_str(), next),
                ("Hi.", vec!["A".into(), "B".into()]),
                "{block}"
            );
        }
        let after = split("Hi.\n<aureo:next>\n- A\n\nBye.", true);
        assert_eq!(after, ("Hi.\n\nBye.".to_string(), vec!["A".to_string()]));
        let many = split(
            "<aureo:next>\n- 1a\n- 2a\n- 3a\n- 4a\n- 5a\n</aureo:next>",
            true,
        );
        assert_eq!(many.1.len(), 4);
        assert!(split("<aureo:next/>", true).1.is_empty());
        let code = "Hi.\n```html\n<next>\n- A\n</next>\n```";
        assert_eq!(split(code, true), (code.to_string(), Vec::new()));
        assert_eq!(without("Hi.\n<next>\n- A\n</next>"), "Hi.");
    }

    #[test]
    fn nothing_of_it_shows_while_it_arrives() {
        for cut in 0..=REPLY.len() {
            let all = super::super::parts(&REPLY[..cut], false);
            let shown = format!("{all:?}");
            assert!(
                !shown.contains('<') && !shown.contains("test"),
                "{cut}: {shown}"
            );
        }
    }

    #[test]
    fn a_session_offers_them_only_after_its_last_answer() {
        let e = |kind: Kind, content: &str, meta: &str| Entry {
            id: 1,
            kind,
            content: content.into(),
            meta: meta.into(),
            compacted: false,
            at: 0,
        };
        let done = e(Kind::Done, "", r#"{"turn":1,"end":"done"}"#);
        let mut list = vec![e(Kind::User, "do", ""), e(Kind::Assistant, REPLY, ""), done];
        assert_eq!(of_session(&list).len(), 2);
        list.push(e(Kind::User, "more", ""));
        assert!(of_session(&list).is_empty());
        let stopped = e(Kind::Done, "", r#"{"end":"stopped"}"#);
        assert!(of_session(&[e(Kind::Assistant, REPLY, ""), stopped]).is_empty());
        let busy = format!("<aureo:read path=\"a\"/>\n{REPLY}");
        assert!(of_session(&[e(Kind::Assistant, &busy, "")]).is_empty());
    }
}
