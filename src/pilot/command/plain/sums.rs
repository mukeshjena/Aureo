//! Simple sums as they are said: "12 times 8", "15 percent of 2400", "45 + 19 - 3".

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Number(f64),
    /// One of + - * / and `%` for "percent of".
    Sign(char),
}

const BEFORE: [&str; 10] = [
    "what is ",
    "what's ",
    "how much is ",
    "calculate ",
    "tell me ",
    "please ",
    "aureo ",
    "oreo ",
    "hey ",
    "kitna hota hai ",
];
const AFTER: [&str; 9] = [
    " kitna hota hai",
    " kitna hua",
    " kitne hote hain",
    " kitna hoga",
    " kitna hai",
    " कितना होता है",
    " कितना हुआ",
    " please",
    " =",
];

/// The parts in order; `None` as soon as one is neither a number nor a sign.
fn parts(text: &str) -> Option<Vec<Part>> {
    let mut s = text.to_lowercase();
    // Marks of a number stay; the ones around a sentence go.
    s = s.trim().trim_end_matches(['?', '.', '!', '।']).to_string();
    loop {
        let before = s.len();
        for p in BEFORE {
            if let Some(rest) = s.strip_prefix(p) {
                s = rest.to_string();
            }
        }
        for p in AFTER {
            if let Some(rest) = s.strip_suffix(p) {
                s = rest.to_string();
            }
        }
        if s.len() == before {
            break;
        }
    }
    for (said, sign) in [
        ("multiplied by", "*"),
        ("divided by", "/"),
        ("percent of", "%"),
        ("% of", " %"),
        ("percent का", "%"),
        ("percent ka", "%"),
    ] {
        s = s.replace(said, sign);
    }
    for sign in ['+', '*', '/', '×', '÷'] {
        s = s.replace(sign, &format!(" {sign} "));
    }
    s.split_whitespace()
        .map(|w| {
            Some(match w {
                "+" | "plus" | "jama" | "जमा" => Part::Sign('+'),
                "-" | "minus" | "less" | "ghata" => Part::Sign('-'),
                "*" | "x" | "×" | "times" | "into" | "guna" | "गुना" => Part::Sign('*'),
                "/" | "÷" | "by" | "over" | "bhaag" => Part::Sign('/'),
                "%" => Part::Sign('%'),
                n => Part::Number(number(n)?),
            })
        })
        .collect()
}

/// "2,400" and "3.5", but not "3,5" or a phone number.
fn number(word: &str) -> Option<f64> {
    let digits = word.strip_prefix('-').unwrap_or(word);
    if digits.len() > 12 || !digits.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    if !digits
        .chars()
        .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
    {
        return None;
    }
    if let Some((_, after)) = digits.rsplit_once(',') {
        let whole = after.split('.').next().unwrap_or_default();
        if whole.len() != 3 {
            return None;
        }
    }
    word.replace(',', "").parse().ok()
}

/// The result without needless zeros, at most four places after the point.
fn shown(n: f64) -> Option<String> {
    if !n.is_finite() || n.abs() >= 1e15 {
        return None;
    }
    let s = format!("{n:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    Some(if s == "-0" { "0".into() } else { s.into() })
}

/// The result of a sum; `None` for anything that is not plainly one.
pub fn sum(request: &str) -> Option<String> {
    let parts = parts(request)?;
    // Number, sign, number, ... with at least one sign.
    if parts.len() < 3 || parts.len().is_multiple_of(2) {
        return None;
    }
    let mut numbers = Vec::new();
    let mut signs = Vec::new();
    for (i, part) in parts.into_iter().enumerate() {
        match (i % 2, part) {
            (0, Part::Number(n)) => numbers.push(n),
            (1, Part::Sign(c)) => signs.push(c),
            _ => return None,
        }
    }
    // Times and by come before plus and minus.
    let mut total = Vec::new();
    let mut now = numbers[0];
    for (sign, n) in signs.into_iter().zip(numbers.into_iter().skip(1)) {
        match sign {
            '*' => now *= n,
            '/' if n == 0.0 => return None,
            '/' => now /= n,
            '%' => now = now / 100.0 * n,
            '-' => {
                total.push(now);
                now = -n;
            }
            _ => {
                total.push(now);
                now = n;
            }
        }
    }
    total.push(now);
    shown(total.iter().sum())
}

#[cfg(test)]
mod tests {
    use super::sum;

    #[test]
    fn sums_are_worked_out() {
        for (said, result) in [
            ("2+2", "4"),
            ("What is 45 + 19 - 3?", "61"),
            ("2 plus 3 times 4", "14"),
            ("10 - 4 / 2", "8"),
            ("100 divided by 8", "12.5"),
            ("15% of 2,400", "360"),
            ("10 divided by 3", "3.3333"),
            ("7 guna 6 kitna hota hai", "42"),
            ("5 minus 8", "-3"),
        ] {
            assert_eq!(sum(said).as_deref(), Some(result), "{said}");
        }
        for no in [
            "5",
            "5 5",
            "5 / 0",
            "what is 5 plus",
            "2026-12-24",
            "3 apples plus 4",
            "9876543210",
            "plus 5 minus",
            "3,5 plus 1",
        ] {
            assert_eq!(sum(no), None, "{no}");
        }
    }
}
