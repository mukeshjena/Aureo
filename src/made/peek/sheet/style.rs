//! How a number in a sheet is shown: as it is, with its thousands apart, as a date, in percent.

use super::super::office::{is, plain, tags, value};
use crate::pilot::civil_from_days;

/// Days from the day sheets count from to the first of 1970.
pub const TO_1970: i64 = 25_569;
const MONEY: [char; 5] = ['\u{20b9}', '$', '\u{20ac}', '\u{a3}', '\u{a5}'];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Style {
    #[default]
    Plain,
    /// 1,200, and the places after the point.
    Apart(usize),
    /// The same with a sign in front.
    Money(char, usize),
    Date,
    Percent(usize),
    /// Only the places after the point.
    Fixed(usize),
}

impl Style {
    fn of(number: u32, code: Option<&str>) -> Self {
        let Some(code) = code else {
            return match number {
                1 => Self::Fixed(0),
                2 => Self::Fixed(2),
                3 | 37 | 38 | 41 | 42 => Self::Apart(0),
                4 | 39 | 40 | 43 | 44 => Self::Apart(2),
                9 => Self::Percent(0),
                10 => Self::Percent(2),
                14..=17 | 22 => Self::Date,
                _ => Self::Plain,
            };
        };
        // Words in quotes and colours in brackets say nothing about the number.
        let (mut quoted, mut signs) = (false, String::new());
        for c in code.to_lowercase().chars() {
            match c {
                '"' => quoted = !quoted,
                '[' => quoted = true,
                ']' => quoted = false,
                c if !quoted => signs.push(c),
                _ => {}
            }
        }
        // "[$" only opens a sign or a language: [$€-407], [$-409].
        let money = code.replace("[$", "[");
        let money = money.chars().find(|c| MONEY.contains(c));
        // What stands behind a ";" is for other numbers.
        let first = signs.split(';').next().unwrap_or_default();
        let after = first.split_once('.').map_or("", |(_, a)| a);
        let places = after.chars().take_while(|c| matches!(c, '0' | '#'));
        let places = places.count();
        if signs.contains(['y', 'd']) {
            Self::Date
        } else if signs.contains('%') {
            Self::Percent(places)
        } else if let Some(sign) = money {
            Self::Money(sign, places)
        } else if signs.contains("#,#") {
            Self::Apart(places)
        } else if first.starts_with('0') {
            Self::Fixed(places)
        } else {
            Self::Plain
        }
    }

    /// What TEXT gives for the plain patterns: `$#,##0.00`, `0.0%`. Nothing for any other.
    pub fn text(pattern: &str, n: f64) -> Option<String> {
        let digits = |c: char| matches!(c, '#' | '0' | ',' | '.');
        let (from, to) = (pattern.find(digits)?, pattern.rfind(digits)? + 1);
        let (before, core, after) = (&pattern[..from], &pattern[from..to], &pattern[to..]);
        let known = before.chars().all(|c| MONEY.contains(&c)) && matches!(after, "" | "%");
        if !known || !core.chars().all(digits) || !n.is_finite() {
            return None;
        }
        let places = core.split_once('.').map_or(0, |(_, p)| p.len());
        let n = if after.is_empty() { n } else { n * 100.0 };
        let minus = if n < 0.0 { "-" } else { "" };
        let number = format!("{:.places$}", n.abs());
        let number = if core.contains(',') {
            apart(&number)
        } else {
            number
        };
        Some(format!("{minus}{before}{number}{after}"))
    }

    pub fn show(self, n: f64) -> String {
        if !n.is_finite() {
            return if n.is_nan() { "#N/A" } else { "#DIV/0!" }.into();
        }
        match self {
            Self::Date if (1.0..2_958_466.0).contains(&n) => {
                let (y, m, d) = civil_from_days(n as i64 - TO_1970);
                format!("{y}-{m:02}-{d:02}")
            }
            Self::Percent(p) => format!("{}%", places(n * 100.0, p)),
            Self::Apart(p) => apart(&places(n, p)),
            Self::Money(sign, p) if n < 0.0 => format!("-{sign}{}", apart(&places(-n, p))),
            Self::Money(sign, p) => format!("{sign}{}", apart(&places(n, p))),
            Self::Fixed(p) => places(n, p),
            _ => short(n),
        }
    }
}

/// A number with exactly so many places, and no minus in front of nothing.
fn places(n: f64, many: usize) -> String {
    let many = many.min(10);
    let text = format!("{n:.many$}");
    match text.strip_prefix('-') {
        Some(rest) if rest.bytes().all(|b| matches!(b, b'0' | b'.')) => rest.to_string(),
        _ => text,
    }
}

/// Numbers without the noise of how a computer keeps them.
fn short(n: f64) -> String {
    let text = format!("{n:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    match text {
        // Too small for two places, but not nothing.
        "0" | "-0" if n != 0.0 && n.abs() > 1e-9 => format!("{n:.2e}"),
        "-0" => "0".into(),
        t => t.to_string(),
    }
}

/// Commas between the thousands.
fn apart(number: &str) -> String {
    let whole = number.split('.').next().unwrap_or(number);
    let digits = whole.trim_start_matches('-').len();
    if number.contains('e') {
        return number.to_string();
    }
    let mut out = String::new();
    for (i, c) in number.char_indices() {
        let left = whole.len().saturating_sub(i);
        if i < whole.len() && left < digits && left % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The styles of a file, by number.
pub fn all(xml: &str) -> Vec<Style> {
    let number = |tag: &str| value(tag, "numFmtId").and_then(|n| n.parse::<u32>().ok());
    let codes: Vec<(u32, String)> = tags(xml)
        .filter(|(tag, _)| is(tag, "numFmt"))
        .filter_map(|(tag, _)| Some((number(tag)?, plain(value(tag, "formatCode")?))))
        .collect();
    tags(xml)
        .skip_while(|(tag, _)| !is(tag, "cellXfs"))
        .take_while(|(tag, _)| *tag != "/cellXfs")
        .filter(|(tag, _)| is(tag, "xf"))
        .map(|(tag, _)| {
            let n = number(tag).unwrap_or_default();
            let code = codes.iter().find(|c| c.0 == n).map(|c| c.1.as_str());
            Style::of(n, code)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_shown_as_the_sheet_means_them() {
        let xml = "<styleSheet><numFmts><numFmt numFmtId=\"164\" formatCode=\"dd/mm/yyyy\"/>\
<numFmt numFmtId=\"165\" formatCode=\"[Red]&quot;day&quot; 0.0%\"/><numFmt numFmtId=\"166\" formatCode=\"&quot;Rs &quot;#,##0\"/></numFmts>\
<cellStyleXfs><xf numFmtId=\"9\"/></cellStyleXfs><cellXfs><xf numFmtId=\"0\"/><xf numFmtId=\"164\"/><xf numFmtId=\"165\"/><xf numFmtId=\"166\"/><xf numFmtId=\"14\"/></cellXfs></styleSheet>";
        let all = all(xml);
        use Style::{Apart, Date, Percent, Plain};
        assert_eq!(all, [Plain, Date, Percent(1), Apart(0), Date]);
        assert_eq!(Date.show(46_380.5), "2026-12-24");
        assert_eq!(Percent(1).show(0.125), "12.5%");
        assert_eq!(
            (Percent(0).show(-0.001), Style::Fixed(2).show(3.0)),
            ("0%".into(), "3.00".into())
        );
        let of = |code: &str| Style::of(164, Some(code));
        assert_eq!(
            of("\"\u{20b9}\"#,##0.00").show(-52_000.5),
            "-\u{20b9}52,000.50"
        );
        assert_eq!(of("[$\u{20ac}-407] #,##0").show(1200.0), "\u{20ac}1,200");
        assert_eq!(of("\"$\"#,##0.00").show(3.5), "$3.50");
        assert_eq!(of("[$$-409]#,##0"), Style::Money('$', 0));
        assert_eq!(of("[$-409]dd mmm yyyy"), Date);
        assert_eq!(of("[$-409]#,##0"), Apart(0));
        assert_eq!(Plain.show(0.1 + 0.2), "0.3");
        assert_eq!(Plain.show(1200.0), "1200");
        assert_eq!(Apart(1).show(-1_234_567.5), "-1,234,567.5");
        assert_eq!(Apart(0).show(-999.0), "-999");
        assert_eq!(Apart(0).show(52_000.0), "52,000");
        assert_eq!(Plain.show(-0.0), "0");
        assert_eq!(Plain.show(f64::INFINITY), "#DIV/0!");
        assert_eq!(Plain.show(f64::NAN), "#N/A");
    }
}
