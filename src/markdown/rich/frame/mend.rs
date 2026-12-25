//! Small slips models make in Mermaid, put right: a note broken over two lines, brackets in a label
//! without quotes, spaces and dashes from a word processor.

/// The words a line of a sequence diagram begins with, when it has no arrow.
const BEGINS: &str = " sequencediagram participant actor create destroy note loop alt else opt par and \
critical option break rect end autonumber activate deactivate box title acctitle accdescr link links \
properties details ";

/// Another way to write a diagram that could not be read, or `None` when there is nothing to mend.
pub fn mend(source: &str) -> Option<String> {
    let clean = plain(source);
    let first = clean
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("%%"))?;
    let new = if first.starts_with("sequenceDiagram") {
        sequence(&clean)
    } else if first.starts_with("graph") || first.starts_with("flowchart") {
        clean.lines().map(quoted).collect::<Vec<_>>().join("\n")
    } else {
        clean
    };
    (new.trim_end() != source.trim_end()).then_some(new)
}

/// Usual spaces and hyphens in place of the ones that only look like them.
fn plain(source: &str) -> String {
    source
        .chars()
        .filter(|c| !matches!(c, '\u{200b}' | '\u{2060}' | '\u{feff}' | '\r'))
        .map(|c| match c {
            '\u{a0}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{3000}' => ' ',
            '\u{2010}'..='\u{2012}' | '\u{2212}' => '-',
            '\u{201c}' | '\u{201d}' => '"',
            c => c,
        })
        .collect()
}

/// Joins a note or message that goes on in the next line, and keeps `;` from ending it early.
fn sequence(source: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in source.lines() {
        let words = line.trim();
        let begin = words.split([' ', ':']).next().unwrap_or("").to_lowercase();
        let own = words.is_empty()
            || words.starts_with("%%")
            || BEGINS.contains(&format!(" {begin} "))
            || ["->", "-x", "-)", "--"].iter().any(|a| words.contains(a));
        match out.last_mut().filter(|last| !own && last.contains(':')) {
            Some(last) => {
                last.push(' ');
                last.push_str(words);
            }
            None => out.push(line.to_string()),
        }
    }
    for line in &mut out {
        if let Some((head, words)) = line.split_once(':') {
            *line = format!("{head}:{}", words.trim_end_matches(';').replace(';', ","));
        }
    }
    out.join("\n")
}

/// Puts quotes round the labels of a flowchart line that hold brackets of their own.
fn quoted(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 8);
    let mut rest = line;
    while let Some(at) = rest.find(['[', '{', '|']) {
        let open = rest.as_bytes()[at];
        let close = match open {
            b'[' => ']',
            b'{' => '}',
            _ => '|',
        };
        let (before, after) = rest.split_at(at + 1);
        out.push_str(before);
        let Some(end) = after.find(close) else {
            rest = after;
            break;
        };
        let label = &after[..end];
        // `[(`, `[[`, `[/` and `{{` are shapes, not labels.
        let shape = label.starts_with(['[', '/', '\\', '{', '"'])
            || (label.starts_with('(') && label.ends_with(')'));
        if !shape && label.contains(['(', ')', '"', '{', '}', '[', '<', '>']) {
            out.push_str(&format!("\"{}\"", label.replace('"', "'")));
        } else {
            out.push_str(label);
        }
        out.push(close);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_over_two_lines_becomes_one() {
        let broken = "sequenceDiagram\n    C ->> S: SYN\n    Note right of C: Client opens a\nconnection; now.\n    S ->> C: ACK";
        assert_eq!(
            mend(broken).as_deref(),
            Some("sequenceDiagram\n    C ->> S: SYN\n    Note right of C: Client opens a connection, now.\n    S ->> C: ACK")
        );
    }

    #[test]
    fn what_is_right_stays_as_it_is() {
        for right in [
            "sequenceDiagram\n    participant A as Shop: one\n    loop Every day\n    A->>B: hi\n    end",
            "graph LR\n    A[Start] --> B{Ready?}\n    B -->|yes| C[(Data)]\n    C --> D[[Sub]]",
            "erDiagram\n    USER ||--o{ POST : writes",
        ] {
            assert_eq!(mend(right), None, "{right}");
        }
    }

    #[test]
    fn labels_with_brackets_get_quotes() {
        assert_eq!(
            mend("graph TD\nA[Start (init)] -->|f(x)| B{\"ok\"}\nC[say \"hi\"]").as_deref(),
            Some("graph TD\nA[\"Start (init)\"] -->|\"f(x)\"| B{\"ok\"}\nC[\"say 'hi'\"]")
        );
    }

    #[test]
    fn odd_spaces_and_hyphens_are_usual_ones() {
        assert_eq!(
            mend("classDiagram\n\u{a0}Animal <|\u{2011}- Dog\u{200b}").as_deref(),
            Some("classDiagram\n Animal <|-- Dog")
        );
    }
}
