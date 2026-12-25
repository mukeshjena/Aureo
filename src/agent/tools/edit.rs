//! Applying edits to file text, and showing what changed.

/// Applies edit blocks. Each old text must be found exactly once; lines may differ in
/// surrounding spaces, which models often get wrong.
pub fn apply_edits(original: &str, hunks: &[(String, String)]) -> Result<String, String> {
    let crlf = original.contains("\r\n");
    let mut text = original.replace("\r\n", "\n");
    for (n, (old, new)) in hunks.iter().enumerate() {
        let (old, new) = &without_numbers(old, new);
        let number = n + 1;
        if old.trim().is_empty() {
            return Err(format!("edit block {number}: the SEARCH part is empty"));
        }
        match text.matches(old.as_str()).count() {
            // Taking lines out takes their line break too.
            1 if new.is_empty() && text.contains(&format!("{old}\n")) => {
                text = text.replacen(&format!("{old}\n"), "", 1);
            }
            1 => text = text.replacen(old.as_str(), new, 1),
            0 => {
                text = replace_by_lines(&text, old, new).ok_or_else(|| {
                    format!(
                    "edit block {number}: the SEARCH text was not found, so nothing was changed.{}",
                    nearest(&text, old)
                )
                })?
            }
            many => {
                return Err(format!(
                "edit block {number}: the SEARCH text appears {many} times; add surrounding lines"
            ))
            }
        }
    }
    Ok(if crlf {
        text.replace('\n', "\r\n")
    } else {
        text
    })
}

/// Line numbers of what was read are sometimes copied into an edit; they are not part of the file.
fn without_numbers(old: &str, new: &str) -> (String, String) {
    fn rest(line: &str) -> Option<&str> {
        let (number, text) = line.split_once('\t')?;
        let number = number.trim();
        (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then_some(text)
    }
    let filled = |t: &str| t.lines().filter(|l| !l.trim().is_empty()).count();
    let count = |t: &str| t.lines().filter(|l| rest(l).is_some()).count();
    if count(old) == 0 || count(old) != filled(old) {
        return (old.to_string(), new.to_string());
    }
    let clean = |t: &str| {
        let lines: Vec<&str> = t.split('\n').map(|l| rest(l).unwrap_or(l)).collect();
        lines.join("\n")
    };
    (clean(old), clean(new))
}

fn replace_by_lines(text: &str, old: &str, new: &str) -> Option<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let want: Vec<&str> = old.split('\n').map(str::trim).collect();
    let mut hits = lines
        .windows(want.len())
        .enumerate()
        .filter(|(_, w)| w.iter().map(|l| l.trim()).eq(want.iter().copied()));
    let (start, _) = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    // The new lines move over by as much as the old ones were off.
    let first = want.iter().position(|l| !l.is_empty()).unwrap_or(0);
    let indent = |l: &str| l[..l.len() - l.trim_start().len()].to_string();
    let real = indent(lines[start + first]);
    let given = indent(old.split('\n').nth(first).unwrap_or_default());
    let mut out: Vec<String> = lines[..start].iter().map(|l| (*l).to_string()).collect();
    out.extend(new.split('\n').map(|l| match l.strip_prefix(&given) {
        Some(rest) if !l.trim().is_empty() => format!("{real}{rest}"),
        _ => l.to_string(),
    }));
    out.extend(lines[start + want.len()..].iter().map(|l| (*l).to_string()));
    Some(out.join("\n"))
}

/// The part of the file most like the text that was looked for, so the model can correct
/// itself without reading the whole file again.
fn nearest(text: &str, old: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let want: Vec<&str> = old.split('\n').map(str::trim).collect();
    let score = |at: usize| {
        want.iter()
            .enumerate()
            .filter(|(i, w)| w.len() > 2 && lines.get(at + i).is_some_and(|l| l.trim() == **w))
            .count()
    };
    let best = (0..lines.len()).max_by_key(|at| (score(*at), std::cmp::Reverse(*at)));
    match best.filter(|at| score(*at) > 0) {
        Some(at) => {
            let from = at.saturating_sub(2);
            let to = (at + want.len() + 2).min(lines.len());
            format!(
                " The closest place, lines {} to {to}, reads:\n{}",
                from + 1,
                lines[from..to].join("\n")
            )
        }
        None => " Nothing in the file looks like it; read the file again.".to_string(),
    }
}

/// What one change did to a file, for showing like a desktop diff.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Diff {
    pub added: usize,
    pub removed: usize,
    /// Lines starting with `+`, `-` or a space; `…` marks skipped unchanged lines.
    pub text: String,
}

/// Unchanged lines kept around a change.
const AROUND: usize = 2;
/// Largest changed region compared line by line; beyond it the whole region is replaced.
const COMPARE_CELLS: usize = 1_000_000;
/// Most lines kept for display.
const SHOWN_LINES: usize = 240;
/// Most characters kept of one line (minified files have very long ones).
const SHOWN_WIDTH: usize = 200;

pub fn diff(old: &str, new: &str) -> Diff {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let (n, m) = (x.len(), y.len());
    let mut lines: Vec<(char, &str)> = a[..head].iter().map(|l| (' ', *l)).collect();
    if n.saturating_mul(m) > COMPARE_CELLS {
        lines.extend(x.iter().map(|l| ('-', *l)));
        lines.extend(y.iter().map(|l| ('+', *l)));
    } else {
        // Longest common subsequence, filled from the end so it can be walked forwards.
        let w = m + 1;
        let mut t = vec![0u32; (n + 1) * w];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                t[i * w + j] = if x[i] == y[j] {
                    t[(i + 1) * w + j + 1] + 1
                } else {
                    t[(i + 1) * w + j].max(t[i * w + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n || j < m {
            if i < n && j < m && x[i] == y[j] {
                lines.push((' ', x[i]));
                i += 1;
                j += 1;
            } else if i < n && (j == m || t[(i + 1) * w + j] >= t[i * w + j + 1]) {
                lines.push(('-', x[i]));
                i += 1;
            } else {
                lines.push(('+', y[j]));
                j += 1;
            }
        }
    }
    lines.extend(a[a.len() - tail..].iter().map(|l| (' ', *l)));
    let count = |mark| lines.iter().filter(|(c, _)| *c == mark).count();
    let near = |i: usize| {
        let from = i.saturating_sub(AROUND);
        let to = (i + AROUND + 1).min(lines.len());
        lines[from..to].iter().any(|(c, _)| *c != ' ')
    };
    let mut shown = Vec::new();
    let mut skipping = false;
    for (i, (mark, line)) in lines.iter().enumerate() {
        if shown.len() >= SHOWN_LINES {
            shown.push("\u{2026}".to_string());
            break;
        }
        if near(i) {
            let short: String = line.chars().take(SHOWN_WIDTH).collect();
            shown.push(format!("{mark}{short}"));
            skipping = false;
        } else if !skipping {
            shown.push("\u{2026}".to_string());
            skipping = true;
        }
    }
    Diff {
        added: count('+'),
        removed: count('-'),
        text: shown.join("\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::protocol::{parse, Action};

    #[test]
    fn a_change_counts_added_and_removed_lines() {
        let d = diff("a\nb\nc\nd\ne\nf\ng", "a\nb\nc\nD\ne\nf\ng\nh");
        assert_eq!((d.added, d.removed), (2, 1));
        assert_eq!(d.text, "\u{2026}\n b\n c\n-d\n+D\n e\n f\n g\n+h");
        assert_eq!(diff("", "x\ny").added, 2);
        assert_eq!(diff("x\ny", "").removed, 2);
    }

    #[test]
    fn edits_need_a_unique_match() {
        let p = parse("<aureo:edit path=\"a\">\n<<<<<<< SEARCH\n  two\n=======\n  2\n>>>>>>> REPLACE\n</aureo:edit>");
        let Action::Edit { hunks, .. } = &p.actions[0] else {
            panic!("edit")
        };
        assert_eq!(
            apply_edits("one\n  two\n", hunks).as_deref(),
            Ok("one\n  2\n")
        );
        assert_eq!(
            apply_edits("one\r\ntwo\r\n", hunks).as_deref(),
            Ok("one\r\n2\r\n")
        );
        assert!(apply_edits("  two\n  two\n", hunks).is_err());
        assert!(apply_edits("three\n", hunks).is_err());
    }

    #[test]
    fn removed_lines_leave_no_gap() {
        let hunk = [("b".to_string(), String::new())];
        assert_eq!(apply_edits("a\nb\nc\n", &hunk).as_deref(), Ok("a\nc\n"));
    }

    #[test]
    fn indentation_follows_the_file() {
        let hunk = [(
            "if x:\n    go()".to_string(),
            "if y:\n    stop()".to_string(),
        )];
        assert_eq!(
            apply_edits("def f():\n    if x:\n        go()\n", &hunk).as_deref(),
            Ok("def f():\n    if y:\n        stop()\n")
        );
    }

    #[test]
    fn a_missed_edit_shows_the_closest_place() {
        let hunk = [("let a = 1;\nlet b = 3;".to_string(), String::new())];
        let why = apply_edits("x\nlet a = 1;\nlet b = 2;\ny", &hunk).expect_err("no match");
        assert!(
            why.contains("let b = 2;") && why.contains("lines 1 to"),
            "{why}"
        );
    }
}
