//! Text as the model reads it: with line numbers, and of long text a part.

/// Files up to this many lines are returned whole; of longer ones the beginning.
const WHOLE_FILE: usize = 500;
const FIRST_PART: usize = 300;

/// Lines `from` to `to` (1-based) with their numbers in front, the way they are talked about.
pub fn numbered(lines: &[&str], from: usize, to: usize) -> String {
    let to = to.min(lines.len());
    (from..=to)
        .map(|n| format!("{n}\t{}", lines[n - 1]))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Text with line numbers, as (what was read, the lines). Of a long one only the beginning,
/// unless a range is named.
pub fn read(body: &str, from: Option<usize>, to: Option<usize>) -> (String, String) {
    let lines: Vec<&str> = body.lines().collect();
    let all = lines.len();
    if all == 0 {
        return ("(empty)".into(), "[the file is empty]".into());
    }
    let from = from.unwrap_or(1).clamp(1, all);
    let most = if all <= WHOLE_FILE { all } else { FIRST_PART };
    let to = to.unwrap_or(from.saturating_add(most - 1)).clamp(from, all);
    if from == 1 && to >= all {
        return (format!("({all} lines)"), numbered(&lines, 1, all));
    }
    let mut out = format!(
        "[lines {from}-{to} of {all}]\n{}",
        numbered(&lines, from, to)
    );
    if to >= all {
        return (format!("(from line {from})"), out);
    }
    out.push_str(&format!(
        "\n[{} more lines. Search for what you need, or read a range with from and to]",
        all - to
    ));
    (format!("(lines {from}\u{2013}{to})"), out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_files_come_in_ranges() {
        let body: String = (1..=2000).map(|i| format!("l{i}\n")).collect();
        let (note, whole) = read(&body, None, None);
        assert_eq!(note, "(lines 1\u{2013}300)");
        assert!(whole.starts_with("[lines 1-300 of 2000]\n1\tl1\n") && whole.contains("1700 more"));
        let (note, part) = read(&body, Some(1999), Some(9999));
        assert_eq!(part, "[lines 1999-2000 of 2000]\n1999\tl1999\n2000\tl2000");
        assert_eq!(note, "(from line 1999)");
        assert_eq!(read(&body, Some(5000), None).0, "(from line 2000)");
        assert_eq!(read(&body, Some(usize::MAX), None).0, "(from line 2000)");
        assert_eq!(read("a\nb", None, None).0, "(2 lines)");
        assert_eq!(read("", Some(3), Some(1)).0, "(empty)");
    }
}
