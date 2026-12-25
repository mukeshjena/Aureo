//! Where a tag stands, and whether it is work there or only talked about.

use std::borrow::Cow;

use super::{simple, BLOCK, OPEN, TOLD};

/// What ends a sentence, also in Hindi, Chinese, Japanese, Arabic and Urdu.
const ENDS: [char; 11] = [
    '.', '!', '?', ':', '\u{2026}', '\u{964}', '\u{965}', '\u{3002}', '\u{ff01}', '\u{ff1f}',
    '\u{61f}',
];

const WROTE: &str = "(I wrote the files.)";

/// Whether a tag at `pos` is work, although words stand before it on its line: they end a
/// sentence, and nothing but more work follows on the line. "Use <aureo:read/> to read" is prose.
pub fn ends_sentence(before: &str, tag: &str) -> bool {
    let before = before.trim_end();
    // Behind an open code mark it is quoted; marks that are closed only name something.
    let quoted = before.matches('`').count() % 2 == 1;
    if quoted {
        return false;
    }
    let ended = before.ends_with(ENDS);
    let name: String = tag[OPEN.len()..]
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    let block = TOLD.contains(&name.as_str()) || BLOCK.contains(&name.as_str());
    if name == "delete" || (!block && simple(&name, "").is_err_and(|e| e.starts_with("unknown"))) {
        return false;
    }
    // Text that begins on the next line is work, however the words before it end.
    let begins = |open: usize| tag[open + 1..].starts_with(['\n', '\r']);
    if !ended && !(block && close(tag).is_some_and(|at| !tag[..at].ends_with('/') && begins(at))) {
        return false;
    }
    let Some(open) = close(tag) else {
        // Still arriving.
        return true;
    };
    let end = format!("</aureo:{name}>");
    let after = if block && !tag[..open].ends_with('/') {
        match tag.find(&end) {
            Some(at) => &tag[at + end.len()..],
            None => return true,
        }
    } else {
        &tag[open + 1..]
    };
    let line = after.lines().next().unwrap_or_default().trim();
    line.is_empty() || line.starts_with(OPEN)
}

/// Where an opening tag ends. A search may hold a `>` between its quotes.
pub fn close(after: &str) -> Option<usize> {
    let line = after.lines().next().unwrap_or_default();
    super::ask::tag_end(line).or_else(|| after.find('>'))
}

/// Next tag that starts a line or follows a finished sentence: byte offset of its `<`. Prose
/// that mentions a tag is not one.
pub fn next_tag(text: &str, from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(found) = text[at..].find(OPEN) {
        let pos = at + found;
        let line_start = text[..pos].rfind('\n').map_or(0, |n| n + 1);
        let before = &text[line_start..pos];
        // After an end tag comes the next one.
        let follows = pos == from && from > 0;
        if before.trim().is_empty() || follows || ends_sentence(before, &text[pos..]) {
            return Some(pos);
        }
        at = pos + OPEN.len();
    }
    None
}

/// Whether a reply without a step ends by saying what comes next, as "Let me check the tools
/// first." does. Some models stop there and do nothing. With nothing done yet (`fresh`) a plain
/// "I'll read the notes first" is one too; later it may be the end, as "I'll keep that in mind".
pub fn announces(prose: &str, fresh: bool) -> bool {
    const LEADS: [&str; 9] = [
        "okay", "ok", "alright", "great", "so", "now", "first", "next", "then",
    ];
    let said = prose.trim().to_lowercase().replace('\u{2019}', "'");
    let line = said.lines().last().unwrap_or_default().trim();
    if line.ends_with(':') {
        return true;
    }
    let ends = |c: char| matches!(c, '.' | '!' | '?' | '\u{2026}');
    if line.ends_with('?') || line.starts_with("```") {
        return false;
    }
    let line = line.trim_end_matches(ends);
    let mut last = line.rsplit(". ").next().unwrap_or_default().trim();
    let mut led = fresh;
    while let Some(rest) = LEADS.iter().find_map(|l| {
        let rest = last.strip_prefix(l)?;
        rest.starts_with([' ', ',']).then_some(rest)
    }) {
        last = rest.trim_start_matches([' ', ',']);
        led = true;
    }
    let mine = ["i'll ", "i will ", "i'm going to ", "i am going to "];
    (last.starts_with("let me ") && !last.starts_with("let me know"))
        || (led && mine.iter().any(|m| last.starts_with(m)))
}

/// Longer files are left out of a reply that is sent again.
const LONG: usize = 1_200;

/// A reply without the long files it wrote. They are in the folder, so sending them again with
/// every later request would only cost.
pub fn lean(reply: &str) -> Cow<'_, str> {
    let mut out = String::new();
    let (mut at, mut from) = (0, 0);
    while let Some(pos) = next_tag(reply, from) {
        let tag = &reply[pos + OPEN.len()..];
        let mut names = ["write", "append", "run"].into_iter();
        let name = names.find(|n| tag.starts_with(n));
        let end = name.and_then(|n| {
            let end = format!("</aureo:{n}>");
            let at = tag.find(&end)?;
            // Of commands only those that wrote files are long for no use.
            (n != "run" || tag[..at].contains("<<")).then_some(pos + OPEN.len() + at + end.len())
        });
        match end {
            Some(end) => {
                if end - pos > LONG {
                    out.push_str(&reply[at..pos]);
                    at = end;
                }
                from = end;
            }
            None => from = pos + OPEN.len(),
        }
    }
    if at == 0 {
        return Cow::Borrowed(reply);
    }
    out.push_str(&reply[at..]);
    let out = out.trim();
    Cow::Owned(if out.is_empty() { WROTE } else { out }.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::{parse, Action};
    use super::*;

    #[test]
    fn a_step_also_follows_a_sentence_of_another_language() {
        for said in [
            "\u{926}\u{947}\u{916}\u{924}\u{947} \u{939}\u{948}\u{902}\u{964}",
            "\u{8ba9}\u{6211}\u{770b}\u{770b}\u{3002}",
        ] {
            let reply = format!("{said}<aureo:web query=\"weather today\"/>");
            assert_eq!(next_tag(&reply, 0), Some(said.len()), "{said}");
        }
    }

    #[test]
    fn a_reply_that_only_says_what_comes_next_is_known() {
        for said in [
            "Understood.\n\nFirst, let me check the available tools and set up the workspace.",
            "I use Python. Now I\u{2019}ll create the file.",
            "Here is the script:",
            "Okay, so let me look\u{2026}",
        ] {
            assert!(announces(said, false), "{said}");
        }
        for said in [
            "",
            "Done. Let me know if you want a chart.",
            "I'll remember that.",
            "The file is ready.",
            "Shall I go on? Let me ask: red or blue?",
            "Run this:\n```sh\nls\n```",
        ] {
            assert!(!announces(said, false), "{said}");
        }
        // Work that has not begun cannot end with a promise.
        let first = "I'll read the web design skill first to plan the page, its look, and assets.";
        assert!(announces(first, true) && !announces("The file is ready.", true));
    }

    #[test]
    fn long_files_are_left_out_and_the_rest_stays() {
        let file = |n: usize| {
            format!(
                "<aureo:write path=\"a.css\">\n{}\n</aureo:write>",
                "b{}\n".repeat(n)
            )
        };
        let short = format!("I write.\n{}", file(3));
        assert_eq!(lean(&short), short);
        let long = format!("I write.\n{}\n<aureo:read path=\"b\"/>", file(900));
        assert_eq!(lean(&long), "I write.\n\n<aureo:read path=\"b\"/>");
        assert_eq!(lean(&file(900)), WROTE);
        let cut = file(900).replace("</aureo:write>", "");
        assert_eq!(lean(&cut), cut);
    }

    #[test]
    fn a_tag_may_hold_an_arrow_between_its_quotes() {
        let got =
            parse("Looking.\n<aureo:search query=\".k-steps>b||k-mark\" path=\"book.html\"/>");
        assert_eq!(got.prose.trim(), "Looking.");
        assert!(
            matches!(&got.actions[..], [Action::Search { query, path, .. }]
                if query == ".k-steps>b||k-mark" && path == "book.html"),
            "{got:?}"
        );
    }

    #[test]
    fn work_right_after_a_sentence_is_done() {
        let reply = "I'll start it and wait.<aureo:run background=\"yes\" about=\"Loop\">for i in 1 2; do echo $i; done</aureo:run>";
        let p = parse(reply);
        assert_eq!(p.prose, "I'll start it and wait.");
        assert!(
            matches!(
                &p.actions[..],
                [Action::Run {
                    background: true,
                    ..
                }]
            ),
            "{p:?}"
        );
        // A name in code marks earlier in the sentence changes nothing.
        let named = parse("I add the `.ics` export.<aureo:write path=\"a\">\nx\n</aureo:write>");
        assert_eq!(named.actions.len(), 1, "{named:?}");
        let bare = parse("Here is the page <aureo:write path=\"a\">\nx\n</aureo:write>");
        assert_eq!(bare.actions.len(), 1, "{bare:?}");
        let two = parse("Let me look: <aureo:read path=\"a\"/><aureo:read path=\"b\"/>");
        assert_eq!((two.actions.len(), two.prose.as_str()), (2, "Let me look:"));
        for said in [
            "Done. <aureo:read path=\"a\"/> is how I read it.",
            "Write `it.` <aureo:run>x</aureo:run>",
            "Write `it. <aureo:run>x</aureo:run>` then.",
            "Sure. <aureo:delete path=\"a\"/>",
            "Hm. <aureo:dance/>",
        ] {
            assert!(parse(said).actions.is_empty(), "{said}");
        }
    }
}
