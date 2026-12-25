//! Models trained on another tool format sometimes fall back to it: `<tool_call>` wrappers,
//! `<function=read>` with `<parameter=path>` lines, or JSON. Those are rewritten into the
//! app's own tags, so the request is done instead of being shown as text.

use std::borrow::Cow;

use serde_json::Value;

use super::protocol::ask;

pub mod stray;

const WRAP: &str = "<tool_call>";
const FUNCTION: &str = "<function=";
const PARAMETER: &str = "<parameter=";
/// Beginnings of a foreign tag, for hiding one that is still arriving.
pub const OPENINGS: [&str; 4] = [WRAP, FUNCTION, MARKED, MARKED_END];
/// The mark some models put into the tags of their own calls, whole or only their ends. The
/// signs around it differ from reply to reply.
const MARK: &str = "DSML";
/// Its usual spelling, for hiding a tag of which only the first letters are there.
const MARKED: &str = "<\u{ff5c}DSML\u{ff5c}";
const MARKED_END: &str = "</\u{ff5c}DSML\u{ff5c}";
/// Tools whose text goes between the tags instead of into an attribute.
const BODIES: [&str; 8] = [
    "write", "append", "edit", "plan", "run", "agent", "mcp", "ask",
];
/// Names under which that text is sent.
const TEXT: [&str; 12] = [
    "content",
    "text",
    "body",
    "diff",
    "plan",
    "command",
    "cmd",
    "task",
    "prompt",
    "script",
    "arguments",
    "args",
];
/// Other names for running a command.
const RUNS: [&str; 6] = [
    "bash",
    "shell",
    "terminal",
    "run_command",
    "execute_command",
    "exec",
];

/// The tool's name and its values, written as one of the app's tags. A call that is still
/// arriving stays open, like a tag that was cut off.
fn tag(name: &str, values: &[(String, String)], finished: bool) -> String {
    let name = name.trim().trim_start_matches("aureo:");
    if ask::is_ask(name) {
        return ask::native_tags(values, finished);
    }
    let name = match name {
        n if RUNS.contains(&n) => "run",
        "grep" => "search",
        "glob" => "find",
        "task" => "agent",
        "web_search" | "web_fetch" => "web",
        n => n,
    };
    let block = BODIES.contains(&name);
    let mut out = format!("<aureo:{name}");
    let mut body = None;
    let (mut old, mut new) = (None, None);
    for (key, value) in values {
        match key.as_str() {
            k if block && TEXT.contains(&k) => body = Some(value.clone()),
            "search" | "old" | "old_string" if name == "edit" => old = Some(value),
            "replace" | "new" | "new_string" if name == "edit" => new = Some(value),
            "description" => attribute(&mut out, "about", value),
            "file" | "file_path" | "filename" => attribute(&mut out, "path", value),
            "pattern" if name == "search" => attribute(&mut out, "query", value),
            k => attribute(&mut out, k, value),
        }
    }
    if let (None, Some(old), Some(new)) = (&body, old, new) {
        body = Some(format!(
            "<<<<<<< SEARCH\n{old}\n=======\n{new}\n>>>>>>> REPLACE"
        ));
    }
    if !block {
        out.push_str("/>\n");
        return out;
    }
    out.push_str(">\n");
    out.push_str(&body.unwrap_or_default());
    if finished {
        out.push_str(&format!("\n</aureo:{name}>\n"));
    }
    out
}

fn attribute(out: &mut String, key: &str, value: &str) {
    let quote = if value.contains('"') { '\'' } else { '"' };
    out.push_str(&format!(" {key}={quote}{}{quote}", value.trim()));
}

/// `{"name": …, "arguments": {…}}` as a tag.
fn from_json(text: &str) -> Option<String> {
    let v: Value = serde_json::from_str(text.trim()).ok()?;
    let name = v.get("name")?.as_str()?;
    let args = v.get("arguments").or_else(|| v.get("parameters"))?;
    let values: Vec<(String, String)> = args
        .as_object()?
        .iter()
        .map(|(k, v)| {
            let text = v.as_str().map_or_else(|| v.to_string(), str::to_string);
            (k.clone(), text)
        })
        .collect();
    Some(tag(name, &values, true))
}

/// The text of a block without the tags of the one value it may be written as.
fn only_value(text: &str) -> &str {
    let inner = text.trim_start().strip_prefix(PARAMETER);
    let inner = inner.and_then(|p| p.split_once('>')).map(|(_, v)| v);
    let ends = text.trim_end().strip_suffix("</parameter>");
    match (inner, ends) {
        (Some(v), _) => v.trim_end().trim_end_matches("</parameter>"),
        (None, Some(v)) => v,
        _ => text,
    }
}

/// One `<function=…>` call at the start of `text`: the tag for it and the bytes it took.
fn from_function(text: &str) -> Option<(String, usize)> {
    let close = text.find('>')?;
    let head = &text[FUNCTION.len()..close];
    if head.contains(char::is_whitespace) || head.ends_with('/') {
        // Half the app's own form: <function=aureo:read path="a"/> or an opened block.
        let head = head.trim_start_matches("aureo:");
        let name = head.split([' ', '/']).next().unwrap_or_default();
        let mut used = close + 1;
        let mut out = format!("<aureo:{head}>");
        if BODIES.contains(&name) && !head.ends_with('/') {
            let rest = &text[used..];
            let own = format!("</aureo:{name}>");
            let end = [own.as_str(), "</function>"]
                .iter()
                .filter_map(|e| rest.find(e).map(|i| (i, e.len())))
                .min();
            let (len, extra) = end.unwrap_or((rest.len(), 0));
            out.push_str(only_value(&rest[..len]));
            if end.is_some() {
                out.push_str(&own);
            }
            used += len + extra;
        }
        return Some((out, used));
    }
    let end = text.find("</function>");
    let inner = &text[close + 1..end.unwrap_or(text.len())];
    let mut values = Vec::new();
    for part in inner.split(PARAMETER).skip(1) {
        let Some((key, value)) = part.split_once('>') else {
            break;
        };
        let value = value.split("</parameter>").next().unwrap_or_default();
        let value = value.strip_prefix('\n').unwrap_or(value);
        let value = value.strip_suffix('\n').unwrap_or(value);
        values.push((key.trim().to_string(), value.to_string()));
    }
    if values.is_empty() && end.is_none() {
        return None;
    }
    let used = end.map_or(text.len(), |e| e + "</function>".len());
    Some((tag(head, &values, end.is_some()), used))
}

/// The app's own block that starts at `line`, up to its end, so files are left alone.
fn own_block(text: &str) -> Option<usize> {
    let name = BODIES
        .iter()
        .find(|n| text.trim_start().starts_with(&format!("<aureo:{n}")))?;
    let end = format!("</aureo:{name}>");
    Some(text.find(&end).map_or(text.len(), |i| i + end.len()))
}

/// Whether a last line may be the beginning of a marked tag that is still arriving.
pub fn may_begin(line: &str) -> bool {
    let sign = |c: char| !c.is_alphanumeric() && !matches!(c, '<' | '>');
    let rest = line.strip_prefix('<').map(|r| r.trim_start_matches(sign));
    rest.is_some_and(|r| MARK.starts_with(r))
}

/// The first marked tag: where it begins, where its name begins, and whether it opens.
fn marked(text: &str) -> Option<(usize, usize, bool)> {
    /// The most signs before the mark, `<` and `/` included.
    const SIGNS: usize = 6;
    let sign = |c: char| !c.is_alphanumeric() && !matches!(c, '<' | '>' | '\n');
    for (at, _) in text.match_indices(MARK) {
        let before = text[..at].char_indices().rev().take(SIGNS);
        let Some((begin, first)) = before.into_iter().find(|(_, c)| !sign(*c)) else {
            continue;
        };
        if first != '<' {
            continue;
        }
        let after = &text[at + MARK.len()..];
        let name = after.len() - after.trim_start_matches(sign).len();
        let opens = !text[begin..at].contains('/');
        return Some((begin, at + MARK.len() + name, opens));
    }
    None
}

/// The tool a marked call names, and its values when they were written into the name.
fn named(tag: &str) -> &str {
    let Some((_, name)) = tag.split_once("name=\"") else {
        return "";
    };
    match name.split_once('"') {
        // <invoke name="aureo:run about="…">
        Some((first, _)) if first.contains('=') => name.trim(),
        Some((first, _)) => first,
        None => name,
    }
}

/// Marked calls, `invoke` with `parameter`, in the form with `function`; what only wraps
/// them goes.
fn unmarked(reply: &str) -> String {
    let mut out = String::with_capacity(reply.len());
    let mut rest = reply;
    loop {
        let Some((at, begin, opens)) = marked(rest) else {
            out.push_str(rest);
            return out;
        };
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('>') else {
            return out; // Still arriving.
        };
        let tag = rest.get(begin..at + end).unwrap_or_default();
        let name = named(tag);
        match (tag.split(' ').next().unwrap_or_default(), opens) {
            ("invoke", true) => out.push_str(&format!("{FUNCTION}{name}>")),
            ("invoke", false) => out.push_str("</function>"),
            ("parameter", true) => out.push_str(&format!("{PARAMETER}{name}>")),
            ("parameter", false) => out.push_str("</parameter>"),
            _ => {}
        }
        rest = &rest[at + end + 1..];
    }
}

/// Whether there may be a foreign call in the text.
pub fn may_hold(text: &str) -> bool {
    OPENINGS.iter().any(|o| text.contains(o)) || marked(text).is_some()
}

/// Whether a line begins with a marked tag.
pub fn begins(line: &str) -> bool {
    marked(line).is_some_and(|(at, ..)| at == 0)
}

/// `reply` with foreign tool calls written as the app's tags, and without those of tools the app
/// does not have.
pub fn native(reply: &str) -> Cow<'_, str> {
    match known(reply) {
        Cow::Borrowed(text) => stray::without(text),
        Cow::Owned(text) => Cow::Owned(stray::without(&text).into_owned()),
    }
}

/// The calls that are understood, as the app's tags.
fn known(reply: &str) -> Cow<'_, str> {
    if !may_hold(reply) {
        return Cow::Borrowed(reply);
    }
    let reply = &*unmarked(reply);
    let mut out = String::with_capacity(reply.len());
    let mut at = 0;
    while at < reply.len() {
        let rest = &reply[at..];
        let line = rest.find('\n').map_or(rest.len(), |n| n + 1);
        let indent = line - rest[..line].trim_start().len();
        let start = &rest[indent.min(line)..];
        if let Some(len) = own_block(rest) {
            out.push_str(&rest[..len]);
            at += len;
        } else if let Some(inner) = start.strip_prefix(WRAP) {
            at += indent + WRAP.len();
            if inner.trim_start().starts_with('{') {
                let end = inner.find("</tool_call>");
                let json = &inner[..end.unwrap_or(inner.len())];
                match from_json(json) {
                    Some(t) => out.push_str(&t),
                    None if end.is_some() => out.push_str(json),
                    None => {}
                }
                at += json.len();
            }
        } else if let Some(after) = start.strip_prefix("</tool_call>") {
            at = reply.len() - after.len();
        } else if start.starts_with(FUNCTION) {
            let Some((t, used)) = from_function(start) else {
                break; // Still arriving.
            };
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&t);
            at += indent + used;
        } else if let Some(after) = start
            .strip_prefix("</function>")
            .or(start.strip_prefix("</parameter>"))
        {
            at = reply.len() - after.len();
        } else {
            out.push_str(&rest[..line]);
            at += line;
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::super::protocol::{parse, writing, Action};
    use super::*;

    fn read(path: &str, from: Option<usize>, to: Option<usize>) -> Action {
        let path = path.into();
        Action::Read { path, from, to }
    }

    #[test]
    fn every_foreign_form_of_a_read_is_understood() {
        for call in [
            "<tool_call>\n<function=aureo:read path=\"a.js\" from=\"1\" to=\"9\" />",
            "<tool_call>\n<aureo:read path=\"a.js\" from=\"1\" to=\"9\"/>\n</tool_call>",
            "<tool_call>\n<function=read>\n<parameter=path>\na.js\n</parameter>\n<parameter=from>\n1\n</parameter>\n<parameter=to>\n9\n</parameter>\n</function>\n</tool_call>",
            "<tool_call>\n{\"name\": \"aureo:read\", \"arguments\": {\"path\": \"a.js\", \"from\": 1, \"to\": 9}}\n</tool_call>",
        ] {
            let p = parse(&format!("Let me look.\n{call}"));
            assert_eq!(p.actions, [read("a.js", Some(1), Some(9))], "{call}");
            assert_eq!(p.prose, "Let me look.", "{call}");
        }
    }

    #[test]
    fn foreign_writes_and_edits_keep_their_text() {
        let p = parse("<tool_call>\n<function=write>\n<parameter=path>\na.html\n</parameter>\n<parameter=content>\n<p>1</p>\n  <b>2</b>\n</parameter>\n</function>\n</tool_call>\n<tool_call>\n<function=edit>\n<parameter=file_path>a.js</parameter>\n<parameter=old_string>\nx\n</parameter>\n<parameter=new_string>\ny\n</parameter>\n</function>\n</tool_call>");
        assert_eq!(p.actions.len(), 2, "{:?}", p.errors);
        assert_eq!(
            p.actions[0],
            Action::Write {
                path: "a.html".into(),
                content: "<p>1</p>\n  <b>2</b>\n".into()
            }
        );
        assert_eq!(
            p.actions[1],
            Action::Edit {
                path: "a.js".into(),
                hunks: vec![("x".into(), "y".into())]
            }
        );
        let half = "<function=aureo:write path=\"b.css\">\np{}\n</function>";
        assert_eq!(parse(half).actions[0].target(), "b.css");
    }

    #[test]
    fn a_call_on_its_way_shows_as_the_file_being_written() {
        let part = "Now:\n<tool_call>\n<function=write>\n<parameter=path>\na.js\n</parameter>\n<parameter=content>\nlet a = 1;\nlet";
        assert_eq!(writing(part), Some(("write", "a.js".into())));
        for cut in 0..part.len() {
            let shown = parse(&part[..cut]).prose;
            assert!(!shown.contains('<'), "{cut}: {shown}");
        }
    }

    #[test]
    fn files_that_mention_these_tags_are_left_alone() {
        let text = "<aureo:write path=\"a.md\">\n<tool_call>\n<function=read>\n</aureo:write>";
        assert_eq!(native(text), text);
        assert_eq!(native("plain <b>text</b>"), "plain <b>text</b>");
    }

    #[test]
    fn marked_calls_are_read_and_their_ends_never_shown() {
        let m = "\u{ff5c}DSML\u{ff5c}";
        let whole = format!(
            "Let me look.\n\n<{m}tool_calls>\n<{m}invoke name=\"read\">\n<{m}parameter name=\"path\" string=\"true\">a.rs</{m}parameter>\n</{m}invoke>\n</{m}tool_calls>"
        );
        let p = parse(&whole);
        assert_eq!(p.prose, "Let me look.");
        assert!(matches!(&p.actions[..], [Action::Read { path, .. }] if path == "a.rs"));

        // Its own tag for the start, the marked form for the end.
        let half = format!("I add room.\n<aureo:edit path=\"a.html\">\n<<<<<<< SEARCH\na\n=======\nb\n>>>>>>> REPLACE\n</aureo:edit>\n</{m}parameter>\n</{m}invoke>\n</{m}calls>");
        let p = parse(&half);
        assert_eq!((p.prose.as_str(), p.actions.len()), ("I add room.", 1));
        assert_eq!(parse(&format!("Ok.\n</{m}par")).prose, "Ok.");

        // Other signs around the mark, the values inside the name, and only an end of a value.
        for m in [
            "\u{ff5c}DSML\u{ff5c} ",
            "\u{2502}DSML\u{2502}",
            "|DSML|",
            "\u{ff5c}\u{200b}DSML\u{ff5c}\u{ff5c}",
        ] {
            let call = format!("Now a check.\n<{m}calls>\n<{m}invoke name=\"aureo:run about=\"Check the page\">\nnode --version\necho \"$c\"\n</{m}parameter>\n</{m}invoke>\n</{m}calls>");
            let p = parse(&call);
            assert_eq!(p.prose, "Now a check.", "{m}");
            assert!(
                matches!(&p.actions[..], [Action::Run { command, about, .. }]
                    if command.starts_with("node --version") && command.ends_with("echo \"$c\"") && about == "Check the page"),
                "{m} {:?}",
                p.actions
            );
            let whole = format!("<{m}invoke name=\"aureo:run about=\"Look\">\n<{m}parameter name=\"command\">ls</{m}parameter>\n</{m}invoke>");
            assert!(
                matches!(&parse(&whole).actions[..], [Action::Run { command, .. }] if command == "ls")
            );
            let begun = call.find("DSML").unwrap() + 4;
            for cut in (begun..call.len()).filter(|c| call.is_char_boundary(*c)) {
                let prose = parse(&call[..cut]).prose;
                assert_eq!(prose, "Now a check.", "{cut}");
            }
        }
        let talk = "DSML is a format, and a < b DSML > c.";
        assert_eq!(parse(talk).prose, talk);
    }
}
