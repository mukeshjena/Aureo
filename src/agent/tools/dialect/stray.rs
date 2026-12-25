//! Calls of tools the app does not have, as some models know them from elsewhere:
//! `<web_index_search>…</web_index_search>`. Nothing can be done with them and nobody wants to
//! read them, so they go. HTML has no names with such a line in them.

use std::borrow::Cow;

use super::own_block;
use crate::agent::protocol::writes_file;
use crate::learn::Fence;

/// The name of a tag at the start of a line, and where the tag ends.
fn begins(line: &str) -> Option<(&str, usize)> {
    let tag = line.strip_prefix('<')?;
    let part = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    let name = &tag[..tag.find(|c: char| !part(c))?];
    let inside = name.trim_matches('_').contains('_');
    let whole = tag[name.len()..].starts_with(['>', ' ', '\n', '/']);
    let end = line.find('>').filter(|_| inside && whole)?;
    Some((name, end + 1))
}

/// A file written with `cat > a.html <<'EOF'` in the open, where a command was meant: the same as
/// a command, and the bytes it took. One without its end stays open, like a tag cut off.
fn loose_file(rest: &str, line: usize) -> Option<(String, usize)> {
    let (path, word) = writes_file(&rest[..line])?;
    let mut at = line;
    let mut done = false;
    for next in rest[line..].split_inclusive('\n') {
        // The app's own tag never belongs to the file.
        if next.trim_start().starts_with("<aureo:") {
            break;
        }
        at += next.len();
        if next.trim() == word {
            done = true;
            break;
        }
    }
    let name = path.rsplit('/').next().unwrap_or(&path);
    let end = if done { "\n</aureo:run>\n" } else { "" };
    let body = rest[..at].trim();
    // Cut off before another step: that step still counts.
    let end = match at < rest.len() && !done {
        true => format!("\n{word}\n</aureo:run>\n"),
        false => end.to_string(),
    };
    Some((
        format!("<aureo:run about=\"Write {name}\">\n{body}{end}"),
        at,
    ))
}

/// The text without such calls; with `open`, also without one that is still arriving.
fn cut(text: &str, open: bool) -> Cow<'_, str> {
    if !text.contains('<') || !(text.contains('_') || text.contains("<<")) {
        return Cow::Borrowed(text);
    }
    let (mut out, mut at, mut fence) = (String::new(), 0, Fence::default());
    let mut found = false;
    while at < text.len() {
        let rest = &text[at..];
        if let Some(len) = own_block(rest).filter(|_| !fence.open()) {
            out.push_str(&rest[..len]);
            at += len;
            continue;
        }
        let line = rest.find('\n').map_or(rest.len(), |n| n + 1);
        let code = fence.holds(&rest[..line]);
        let indent = line - rest[..line].trim_start().len();
        let start = &rest[indent..];
        if let Some((name, end)) = begins(start).filter(|_| !code && indent < line) {
            let close = format!("</{name}>");
            let len = match start[end..].find(&close) {
                Some(n) => Some(end + n + close.len()),
                None if start[..end].ends_with("/>") => Some(end),
                None => open.then_some(start.len()),
            };
            if let Some(len) = len {
                found = true;
                at += indent + len;
                // The empty lines behind it go as well.
                at += text[at..].len() - text[at..].trim_start().len();
                continue;
            }
        }
        if let Some((block, len)) = (!code).then(|| loose_file(rest, line)).flatten() {
            found = true;
            out.push_str(&block);
            at += len;
            continue;
        }
        out.push_str(&rest[..line]);
        at += line;
    }
    if found {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(text)
    }
}

/// A finished text without calls of tools that do not exist.
pub fn without(text: &str) -> Cow<'_, str> {
    cut(text, false)
}

/// The same for a text that is still arriving.
pub fn so_far(text: &str) -> Cow<'_, str> {
    cut(text, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_of_unknown_tools_go() {
        let call =
            "<gravity_index_search>\ncopy text\n\n{\"stack\": \"a\"}\n\n</gravity_index_search>";
        let text = format!("No library needed.\n\n{call}\n\n<aureo:read path=\"a\"/>");
        assert_eq!(
            without(&text),
            "No library needed.\n\n<aureo:read path=\"a\"/>"
        );
        assert_eq!(without("<look_up q=\"a\"/>\nDone."), "Done.");
        // One that is still arriving is hidden, but a finished text keeps what has no end.
        let half = "First.\n<look_up>\nwords";
        assert_eq!(
            (so_far(half), without(half)),
            ("First.\n".into(), half.into())
        );
    }

    #[test]
    fn a_file_written_in_the_open_becomes_a_command() {
        let file = "cat > page.html <<'EOF'\n<h1>Bat</h1>\n\n<p>a_b</p>\nEOF";
        let next = "<aureo:run about=\"Print\">\nweasyprint page.html a.pdf\n</aureo:run>";
        let written = format!("<aureo:run about=\"Write page.html\">\n{file}\n</aureo:run>\n");
        assert_eq!(
            without(&format!("Now the page.\n{file}\n{next}")),
            format!("Now the page.\n{written}{next}")
        );
        // The end word was forgotten, or is still to come.
        let half = file.trim_end_matches("\nEOF");
        assert_eq!(
            without(&format!("{half}\n{next}")),
            format!("{written}{next}")
        );
        assert_eq!(
            so_far(half),
            format!("<aureo:run about=\"Write page.html\">\n{half}")
        );
        for text in [
            format!("Run this:\n```bash\n{file}\n```"),
            format!("<aureo:run>\n{file}\n</aureo:run>"),
            format!("<aureo:run>\n{half}"),
            "cat > /etc/a.txt <<EOF\nx\nEOF".into(),
        ] {
            assert!(matches!(without(&text), Cow::Borrowed(_)), "{text}");
        }
    }

    #[test]
    fn code_files_and_html_stay() {
        for text in [
            "```xml\n<string_list>\na\n</string_list>\n```",
            "<aureo:write path=\"a.xml\">\n<string_list>\na\n</string_list>\n</aureo:write>",
            "Use <string_list>a</string_list> here.",
            "<details>\n<summary>a_b</summary>\n</details>",
            "<my-part>a_b</my-part>",
            "a_b < c and <b>d</b>",
        ] {
            assert!(matches!(without(text), Cow::Borrowed(_)), "{text}");
        }
        assert!(matches!(so_far("<__a>x"), Cow::Borrowed(_)));
    }
}
