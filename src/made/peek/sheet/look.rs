//! How the cells of a sheet look: colours, weight and size of their words, lines, joined cells
//! and the widths of columns.

use std::collections::BTreeMap;

use super::super::office::{is, tags, value};
use super::super::table::{Dress, Grid};
use super::{column, Place};

/// The colours files name by number, as every new file has them.
const THEME: [&str; 10] = [
    "#ffffff", "#000000", "#e7e6e6", "#44546a", "#4472c4", "#ed7d31", "#a5a5a5", "#ffc000",
    "#5b9bd5", "#70ad47",
];
/// Size of ordinary words in points, and pixels for each point.
const USUAL: f64 = 11.0;
const PIXELS: f64 = 1.25;
/// Pixels of a column nobody gave a width, and the narrowest and widest.
const COLUMN: f64 = 72.0;
const LEAST: f64 = 14.0;
const MOST: f64 = 340.0;
/// Pixels a letter of ordinary words takes about.
const LETTER: f64 = 7.4;

/// One style of the file, ready for the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    css: String,
    fill: Option<String>,
    wraps: bool,
    /// How large its words are beside ordinary ones.
    scale: f64,
}

/// Only what is surely a colour gets into the page.
fn colour(tag: &str) -> Option<String> {
    if let Some(rgb) = value(tag, "rgb") {
        let hex = rgb.get(rgb.len().checked_sub(6)?..)?;
        let fine = hex.bytes().all(|b| b.is_ascii_hexdigit());
        return fine.then(|| format!("#{hex}"));
    }
    let n: usize = value(tag, "theme")?.parse().ok()?;
    THEME.get(n).map(|c| (*c).to_string())
}

/// The tags of every `one` inside the part `all` of the styles.
fn pieces<'a>(xml: &'a str, all: &str, one: &str) -> Vec<Vec<&'a str>> {
    let end = format!("/{all}");
    let mut out: Vec<Vec<&str>> = Vec::new();
    let inside = tags(xml).skip_while(|(tag, _)| !is(tag, all)).skip(1);
    for (tag, _) in inside.take_while(|(tag, _)| *tag != end) {
        if is(tag, one) {
            out.push(Vec::new());
        }
        if let Some(now) = out.last_mut() {
            now.push(tag);
        }
    }
    out
}

fn font(tags: &[&str]) -> (String, f64) {
    let (mut css, mut scale) = (String::new(), 1.0);
    let on = |tag: &str| !matches!(value(tag, "val"), Some("0" | "false"));
    for tag in tags {
        if is(tag, "b") && on(tag) {
            css.push_str("font-weight:650;");
        } else if is(tag, "i") && on(tag) {
            css.push_str("font-style:italic;");
        } else if is(tag, "sz") {
            let size: Option<f64> = value(tag, "val").and_then(|v| v.parse().ok());
            if let Some(size) = size.filter(|s| s.is_finite() && (s - USUAL).abs() > 0.6) {
                let size = size.clamp(8.0, 24.0);
                scale = size / USUAL;
                css.push_str(&format!("font-size:{:.0}px;", size * PIXELS));
            }
        } else if is(tag, "color") {
            css.extend(colour(tag).map(|c| format!("color:{c};")));
        }
    }
    (css, scale)
}

fn fill(tags: &[&str]) -> Option<String> {
    let solid = tags
        .iter()
        .any(|t| value(t, "patternType") == Some("solid"));
    let named = tags.iter().find(|t| is(t, "fgColor"));
    named.filter(|_| solid).and_then(|t| colour(t))
}

fn lines(tags: &[&str]) -> String {
    let mut css = String::new();
    for (i, tag) in tags.iter().enumerate() {
        let side = ["top", "bottom", "left", "right"];
        let Some(side) = side.into_iter().find(|s| is(tag, s)) else {
            continue;
        };
        let Some(kind) = value(tag, "style").filter(|s| *s != "none") else {
            continue;
        };
        let wide = if matches!(kind, "medium" | "thick" | "double") {
            2
        } else {
            1
        };
        let after = tags.get(i + 1).filter(|t| is(t, "color"));
        let paint = after.and_then(|t| colour(t));
        let paint = paint.unwrap_or_else(|| "#9aa0a6".into());
        css.push_str(&format!("border-{side}:{wide}px solid {paint};"));
    }
    css
}

/// The looks of a file, by the number its cells name.
pub fn all(xml: &str) -> Vec<Look> {
    let fonts: Vec<_> = pieces(xml, "fonts", "font")
        .iter()
        .map(|t| font(t))
        .collect();
    let fills: Vec<_> = pieces(xml, "fills", "fill")
        .iter()
        .map(|t| fill(t))
        .collect();
    let borders = pieces(xml, "borders", "border");
    let borders: Vec<_> = borders.iter().map(|t| lines(t)).collect();
    let one = |tags: &Vec<&str>| {
        let xf = tags.first().copied().unwrap_or_default();
        let number = |name: &str| value(xf, name).and_then(|n| n.parse::<usize>().ok());
        let mut out = Look {
            scale: 1.0,
            ..Look::default()
        };
        if let Some((css, scale)) = number("fontId").and_then(|n| fonts.get(n)) {
            (out.css, out.scale) = (css.clone(), *scale);
        }
        out.fill = number("fillId").and_then(|n| fills.get(n)?.clone());
        out.css
            .extend(out.fill.iter().map(|c| format!("background:{c};")));
        let lines = number("borderId").and_then(|n| borders.get(n));
        out.css.extend(lines.cloned());
        for tag in tags.iter().filter(|t| is(t, "alignment")) {
            if let Some(way @ ("center" | "right" | "left")) = value(tag, "horizontal") {
                out.css.push_str(&format!("text-align:{way};"));
            }
            out.wraps = matches!(value(tag, "wrapText"), Some("1" | "true"));
        }
        out
    };
    pieces(xml, "cellXfs", "xf").iter().map(one).collect()
}

/// "B3" is row 2 and column 1.
fn place(name: &str) -> Option<Place> {
    let digits = name.trim_start_matches(|c: char| c.is_ascii_uppercase());
    Some((digits.parse::<usize>().ok()?.checked_sub(1)?, column(name)?))
}

/// Dresses the rows of a grid, which stand in the sheet at `numbers`, as the file wants them.
pub fn dress(grid: &mut Grid, xml: &str, looks: &[Look], numbers: &[usize]) {
    let wide = grid.rows.first().map_or(0, Vec::len);
    let mut widths = vec![COLUMN; wide];
    let mut marks: BTreeMap<Place, usize> = BTreeMap::new();
    let mut joined: BTreeMap<Place, usize> = BTreeMap::new();
    for (tag, _) in tags(xml) {
        if is(tag, "c") {
            let at = value(tag, "r").and_then(place).filter(|at| at.1 < wide);
            let style = value(tag, "s").and_then(|s| s.parse().ok());
            marks.extend(at.zip(style));
        } else if is(tag, "sheetView") {
            grid.bare = value(tag, "showGridLines") == Some("0");
        } else if is(tag, "col") {
            let number = |name: &str| value(tag, name)?.parse::<f64>().ok();
            let (Some(from), Some(to), Some(size)) =
                (number("min"), number("max"), number("width"))
            else {
                continue;
            };
            let hidden = value(tag, "hidden") == Some("1");
            let size = if hidden {
                0.0
            } else {
                (size * LETTER).clamp(LEAST, MOST)
            };
            for (_, w) in widths
                .iter_mut()
                .enumerate()
                .filter(|(i, _)| (from..=to).contains(&(*i as f64 + 1.0)))
            {
                *w = size;
            }
        } else if is(tag, "mergeCell") {
            let ends = value(tag, "ref").and_then(|r| r.split_once(':'));
            if let Some((a, b)) = ends.and_then(|(a, b)| Some((place(a)?, place(b)?))) {
                joined.insert(a, (b.1.min(wide.saturating_sub(1)) + 1).saturating_sub(a.1));
            }
        }
    }
    let plain = Look {
        scale: 1.0,
        ..Look::default()
    };
    let look = |r: usize, c: usize| {
        marks
            .get(&(r, c))
            .and_then(|n| looks.get(*n))
            .unwrap_or(&plain)
    };
    for (row, &r) in grid.rows.iter().zip(numbers) {
        let mut out: Vec<Dress> = Vec::with_capacity(wide);
        while out.len() < wide {
            let c = out.len();
            let (now, words) = (look(r, c), row[c].as_str());
            let mut span = joined.get(&(r, c)).copied().unwrap_or(1).max(1);
            // Words that find no room run on over the empty cells behind them, as in the sheet.
            let longest = words.lines().map(|l| l.chars().count()).max().unwrap_or(0);
            let needs = longest as f64 * LETTER * now.scale + 24.0;
            let runs = span == 1 && !now.wraps && !super::super::counts(words);
            while runs
                && c + span < wide
                && widths[c..c + span].iter().sum::<f64>() < needs
                && row[c + span].is_empty()
                && look(r, c + span).fill == now.fill
                && !joined.contains_key(&(r, c + span))
            {
                span += 1;
            }
            let span = span.min(wide - c);
            out.push(Dress {
                css: now.css.clone(),
                span,
            });
            out.extend((1..span).map(|_| Dress::default()));
        }
        grid.dress.push(out);
    }
    grid.widths = widths.iter().map(|w| w.round() as u32).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_looks_as_its_file_says() {
        let styles = "<styleSheet><fonts count=\"2\"><font><sz val=\"11\"/></font><font><b/><sz val=\"16\"/><color rgb=\"FF7A3E1D\"/></font></fonts>\
<fills><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFF6EFE6\"/><bgColor indexed=\"64\"/></patternFill></fill></fills>\
<borders><border><left/></border><border><bottom style=\"thin\"><color rgb=\"FF;x:y\"/></bottom></border></borders>\
<cellXfs><xf fontId=\"0\" fillId=\"0\" borderId=\"0\"/><xf fontId=\"1\" fillId=\"1\" borderId=\"1\"><alignment horizontal=\"center\"/></xf></cellXfs></styleSheet>";
        let looks = all(styles);
        assert_eq!(looks[0].css, "");
        assert_eq!(
            looks[1].css,
            "font-weight:650;font-size:20px;color:#7A3E1D;background:#F6EFE6;border-bottom:1px solid #9aa0a6;text-align:center;"
        );
        let sheet = "<sheetViews><sheetView showGridLines=\"0\"/></sheetViews><cols><col min=\"1\" max=\"1\" width=\"2\"/></cols><sheetData>\
<row r=\"2\"><c r=\"A2\" s=\"0\"/><c r=\"B2\" s=\"1\"/><c r=\"C2\" s=\"1\"/></row></sheetData><mergeCells><mergeCell ref=\"B2:D2\"/></mergeCells>";
        let words = |l: &[&str]| l.iter().map(|w| (*w).to_string()).collect::<Vec<_>>();
        let rows = vec![
            words(&["", "Title", "", ""]),
            words(&["", "A long line that runs on", "", "7"]),
        ];
        let mut grid = Grid {
            rows,
            ..Grid::default()
        };
        dress(&mut grid, sheet, &looks, &[1, 4]);
        assert!(grid.bare && grid.widths == [15, 72, 72, 72]);
        let spans = |i: usize| grid.dress[i].iter().map(|d| d.span).collect::<Vec<_>>();
        assert_eq!((spans(0), spans(1)), (vec![1, 3, 0, 0], vec![1, 2, 0, 1]));
    }
}
