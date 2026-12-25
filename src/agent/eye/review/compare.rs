//! Measures how far a rebuilt page is from its original: the same words are looked for on both,
//! and their places and sizes are held side by side.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

/// Words of a page and where they are.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Place {
    pub text: String,
    /// The middle from the left, and the upper edge from the top of the page.
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub colour: String,
}

/// The places at one width.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Places {
    pub wide: f64,
    pub high: f64,
    pub all: Vec<Place>,
}

/// Lines told for one width, and words named that are missing.
const LINES: usize = 22;
const MISSING: usize = 16;

/// Reads what the script tells: `[text, x, y, size, colour]` for each.
pub fn read(told: &Value) -> Places {
    let one = |v: &Value| {
        Some(Place {
            text: v[0].as_str()?.to_string(),
            x: v[1].as_f64()?,
            y: v[2].as_f64()?,
            size: v[3].as_f64()?,
            colour: v[4].as_str().unwrap_or_default().to_string(),
        })
    };
    let all = told["places"].as_array().into_iter().flatten();
    Places {
        wide: told["wide"].as_f64().unwrap_or_default(),
        high: told["high"].as_f64().unwrap_or_default(),
        all: all.filter_map(one).collect(),
    }
}

fn key(text: &str) -> String {
    let letters = text.chars().filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).take(60).collect()
}

/// `None` when both are the same to the eye.
fn differs(o: &Place, m: &Place, gaps: Option<(f64, f64)>, wide: f64) -> Option<String> {
    let mut out = Vec::new();
    if (o.size - m.size).abs() > (o.size * 0.08).max(1.4) {
        out.push(format!("{} px large there, {} px here", o.size, m.size));
    }
    let aside = m.x - o.x;
    if aside.abs() > (wide * 0.035).max(16.0) {
        let way = if aside > 0.0 { "right" } else { "left" };
        out.push(format!("{} px too far {way}", aside.abs().round()));
    }
    // Words that come earlier in another column say nothing about the space between.
    if let Some((there, here)) =
        gaps.filter(|(there, here)| (0.0..1500.0).contains(there) && *here > -40.0)
    {
        if (there - here).abs() > (there.abs() * 0.12).max(22.0) {
            out.push(format!(
                "{} px below the words before it there, {} px here",
                there.round(),
                here.round()
            ));
        }
    }
    if !o.colour.is_empty() && !m.colour.is_empty() && far(&o.colour, &m.colour) {
        out.push(format!("{} there, {} here", o.colour, m.colour));
    }
    (!out.is_empty()).then(|| out.join("; "))
}

/// Whether two colours such as `#1d1d1f` are clearly not the same.
fn far(a: &str, b: &str) -> bool {
    let parts = |c: &str| {
        let n = i64::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or_default();
        [n >> 16 & 255, n >> 8 & 255, n & 255]
    };
    let both = parts(a).into_iter().zip(parts(b));
    both.map(|(x, y)| (x - y).abs()).sum::<i64>() > 90
}

/// Takes the words that stand for `o` when the same ones come more than once: of about its size,
/// and where they are expected after the last ones moved.
fn nearest<'a>(o: &Place, all: &mut Vec<&'a Place>, moved: f64, high: f64) -> Option<&'a Place> {
    let far = |m: &Place| {
        let size = (m.size - o.size).abs() / o.size.max(1.0);
        let down = (m.y - o.y - moved).abs().min((m.y - o.y).abs()) / high.max(1.0);
        size + down * 4.0
    };
    let best = (0..all.len()).min_by(|a, b| far(all[*a]).total_cmp(&far(all[*b])))?;
    Some(all.remove(best))
}

/// What is not as in the original, from top to bottom, a line for each.
pub fn differences(original: &Places, mine: &Places) -> Vec<String> {
    let mut here: HashMap<String, Vec<&Place>> = HashMap::new();
    for p in &mine.all {
        here.entry(key(&p.text)).or_default().push(p);
    }
    let mut out = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    let mut before: Option<(&Place, &Place)> = None;
    let mut moved = 0.0;
    let mut told: HashSet<String> = HashSet::new();
    for o in &original.all {
        let name = key(&o.text);
        if name.len() < 2 {
            continue;
        }
        let Some(m) = here
            .get_mut(&name)
            .and_then(|all| nearest(o, all, moved, original.high))
        else {
            missing.push(&o.text);
            continue;
        };
        moved = m.y - o.y;
        let gaps = before.map(|(a, b)| (o.y - a.y, m.y - b.y));
        if let Some(line) = differs(o, m, gaps, original.wide) {
            let short: String = o.text.chars().take(50).collect();
            // The same fault of a button that comes ten times is one fault.
            if told.insert(format!("{name} {line}")) {
                out.push(format!("\"{short}\": {line}"));
            }
        }
        before = Some((o, m));
    }
    let more = out.len().saturating_sub(LINES);
    out.truncate(LINES);
    if more > 0 {
        out.push(format!("and {more} more like these"));
    }
    if !missing.is_empty() {
        let named: Vec<String> = missing
            .iter()
            .take(MISSING)
            .map(|t| format!("\"{}\"", t.chars().take(40).collect::<String>()))
            .collect();
        out.push(format!(
            "{} texts of the original are not on the page: {}",
            missing.len(),
            named.join(", ")
        ));
    }
    let high = (original.high - mine.high).abs();
    if original.high > 0.0 && high > original.high * 0.08 {
        out.push(format!(
            "the whole page is {} px high there, {} px here",
            original.high, mine.high
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(high: f64, all: &[(&str, f64, f64, f64)]) -> Places {
        let place = |(t, x, y, s): &(&str, f64, f64, f64)| Place {
            text: t.to_string(),
            x: *x,
            y: *y,
            size: *s,
            colour: "#111111".into(),
        };
        Places {
            wide: 1280.0,
            high,
            all: all.iter().map(place).collect(),
        }
    }

    #[test]
    fn words_in_the_wrong_place_are_found() {
        let there = page(
            2000.0,
            &[
                ("Store", 100.0, 14.0, 12.0),
                ("Gifts they\u{2019}ll love", 640.0, 520.0, 56.0),
                ("iPad", 860.0, 900.0, 56.0),
                ("Legal", 640.0, 1900.0, 12.0),
            ],
        );
        let here = page(
            1990.0,
            &[
                ("Store", 100.0, 14.0, 12.0),
                ("Gifts they'll love", 640.0, 90.0, 56.0),
                ("iPad", 640.0, 470.0, 40.0),
            ],
        );
        assert!(differences(&there, &there).is_empty());
        let all = differences(&there, &here);
        assert_eq!(all.len(), 3, "{all:?}");
        assert!(all[0].contains("506 px below") && all[0].contains("76 px here"));
        assert!(
            all[1].contains("56 px large there, 40 px here") && all[1].contains("too far left")
        );
        // It moved along with the words above, which is told once.
        assert!(!all[1].contains("below"));
        assert!(all[2].contains("1 texts") && all[2].contains("Legal"));
    }

    #[test]
    fn places_are_read() {
        let told = serde_json::json!({"wide": 390, "high": 900, "places": [["Hi", 195, 20, 17, "#fff000"], ["x"]]});
        let p = read(&told);
        assert_eq!((p.all.len(), p.all[0].size, p.high), (1, 17.0, 900.0));
        assert!(far("#ffffff", "#0066cc") && !far("#1d1d1f", "#1a1a1a"));
    }

    /// Prints the differences of two real pages: `EYE_THERE` and `EYE_HERE` are what the script told.
    #[test]
    #[ignore = "needs files"]
    fn real_pages() {
        let load = |name: &str| {
            let file = std::env::var(name).expect(name);
            let text = std::fs::read_to_string(file).expect("file");
            read(&serde_json::from_str(&text).expect("json"))
        };
        for line in differences(&load("EYE_THERE"), &load("EYE_HERE")) {
            println!("- {line}");
        }
    }
}
