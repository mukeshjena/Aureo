//! Reading what stands inside a tag and between a tag and its end.

pub mod heredoc;

/// Value of `name="…"` inside a tag.
pub fn attr(tag: &str, name: &str) -> Option<String> {
    ['"', '\''].iter().find_map(|quote| {
        let opening = format!(" {name}={quote}");
        let rest = &tag[tag.find(&opening)? + opening.len()..];
        rest.find(*quote).map(|end| rest[..end].to_string())
    })
}

/// File content between the tags, without the wrapping newlines or a stray code fence.
pub fn file_body(raw: &str, path: &str) -> String {
    let body = raw.strip_prefix("\r\n").or_else(|| raw.strip_prefix('\n'));
    let mut body = body.unwrap_or(raw).to_string();
    let trimmed = body.trim();
    let markdown = path.ends_with(".md") || path.ends_with(".mdx");
    if !markdown && trimmed.starts_with("```") && trimmed.ends_with("```") && trimmed.len() > 6 {
        if let Some((_, rest)) = trimmed.split_once('\n') {
            body = rest.strip_suffix("```").unwrap_or(rest).to_string();
        }
    }
    let end = body.trim_end_matches([' ', '\t']).len();
    body.truncate(end);
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    body
}

/// `SEARCH` / `REPLACE` pairs of an edit.
pub fn hunks(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let (mut old, mut new) = (Vec::new(), Vec::new());
    // 0 outside, 1 collecting the old text, 2 collecting the new text.
    let mut state = 0u8;
    for line in body.lines() {
        match (state, line.trim_end()) {
            (0, l) if l.starts_with("<<<<<<<") => state = 1,
            (1, "=======") => state = 2,
            (2, l) if l.starts_with(">>>>>>>") => {
                out.push((old.join("\n"), new.join("\n")));
                old.clear();
                new.clear();
                state = 0;
            }
            (1, _) => old.push(line),
            (2, _) => new.push(line),
            _ => {}
        }
    }
    out
}

/// The commands of a block. A Linux shell gets them as written, with every line break, so files
/// can be written from here-documents; Windows gets one line, in which each command runs only
/// if the one before it worked.
pub fn commands(body: &str, linux: bool) -> String {
    let body = body.trim_matches(['\r', '\n']);
    let fenced = body.trim_start().starts_with("```");
    let lines = body
        .lines()
        .filter(|l| !(fenced && l.trim_start().starts_with("```")));
    if body.contains("<<") {
        let whole = lines.clone().collect::<Vec<_>>().join("\n");
        // The app writes the files itself, so this works without a Linux shell too.
        if linux || !heredoc::split(&whole).files.is_empty() {
            return whole;
        }
    }
    let lines: Vec<&str> = lines
        .map(|l| l.trim_end().trim_start_matches("$ "))
        .filter(|l| !l.trim().is_empty())
        .collect();
    if linux {
        return lines.join("\n").trim().to_string();
    }
    let lines: Vec<&str> = lines
        .into_iter()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .collect();
    lines.join(" && ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_gets_commands_as_written() {
        let doc = "\nmkdir -p a\ncat > a/b.txt <<'EOF'\n  $ one\n\n# two\nEOF\n";
        assert_eq!(commands(doc, true), doc.trim_matches('\n'));
        assert_eq!(
            commands("```bash\n$ npm i\n\nnpm test\n```", true),
            "npm i\nnpm test"
        );
        assert_eq!(
            commands("cd a\n# note\nnpm test\n", false),
            "cd a && npm test"
        );
    }
}
