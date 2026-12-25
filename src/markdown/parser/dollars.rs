//! Dollar signs mean formulas and money. The one is made the usual way, the other left alone.

use std::borrow::Cow;

/// The text with `\( \)` and `\[ \]`, which many models use, as dollar signs, and with the signs
/// of prices marked as plain letters. Code is left alone.
pub fn ready(text: &str) -> Cow<'_, str> {
    if !text.contains("\\(") && !text.contains("\\[") && !text.contains('$') {
        return text.into();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut fenced = false;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if fenced {
            out.push_str(line);
            continue;
        }
        // Odd pieces are inline code.
        for (i, part) in line.split('`').enumerate() {
            if i > 0 {
                out.push('`');
            }
            if i % 2 == 1 {
                out.push_str(part);
                continue;
            }
            let part = part.replace("\\[", "$$").replace("\\]", "$$");
            let part = part.replace("\\( ", "$").replace("\\(", "$");
            prices(&part.replace(" \\)", "$").replace("\\)", "$"), &mut out);
        }
    }
    out.into()
}

/// Writes a piece of a line with a stroke before every dollar sign that is a price.
fn prices(part: &str, out: &mut String) {
    let bytes = part.as_bytes();
    let sign = |at: usize| bytes.get(at) == Some(&b'$') && (at == 0 || bytes[at - 1] != b'\\');
    let alone = |at: usize| sign(at) && !sign(at + 1) && (at == 0 || !sign(at - 1));
    let (mut done, mut at) = (0, 0);
    while at < bytes.len() {
        if !alone(at) {
            at += 1;
            continue;
        }
        let digit = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_digit);
        // A formula ends with a sign that touches its last letter and has no number behind it.
        let end = (at + 2..bytes.len())
            .find(|&e| alone(e) && !bytes[e - 1].is_ascii_whitespace() && !digit(e + 1));
        let end = end.filter(|&e| !digit(at + 1) || !talks(&part[at + 1..e]));
        match end {
            Some(end) => at = end + 1,
            None => {
                if digit(at + 1) {
                    out.push_str(&part[done..at]);
                    out.push('\\');
                    done = at;
                }
                at += 1;
            }
        }
    }
    out.push_str(&part[done..]);
}

/// Whether there are words of a sentence in it, which formulas have only inside a command.
fn talks(inside: &str) -> bool {
    let mut words = inside.split_whitespace();
    words.any(|w| w.len() >= 2 && w.bytes().all(|b| b.is_ascii_alphabetic()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_are_marked_and_formulas_are_not() {
        let same = |t: &str| assert_eq!(ready(t), t);
        same("no signs");
        same("$x + 1$ and $$y$$, `$5`, a $ alone");
        same("$2x$, $10\\%$");
        same("```sh\necho $5 $6\n```");
        same("\\$5 stays");
        assert_eq!(ready("$5 or $6"), "\\$5 or \\$6");
        assert_eq!(ready("$5 is 4 US$ more"), "\\$5 is 4 US$ more");
        assert_eq!(ready("\\( a \\) for $3"), "$a$ for \\$3");
        assert_eq!(
            ready("\u{20b9}5 = $0.06\u{a0}(\u{e9})"),
            "\u{20b9}5 = \\$0.06\u{a0}(\u{e9})"
        );
    }
}
