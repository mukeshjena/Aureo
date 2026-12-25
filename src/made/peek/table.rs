//! The first rows of a table that is kept as text.

use super::Room;

/// A table, or as much of it as there is room for.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Grid {
    /// What its sheet is called.
    pub name: String,
    pub rows: Vec<Vec<String>>,
    /// Its charts, as settings for drawing them.
    pub charts: Vec<String>,
    /// Something was left out.
    pub cut: bool,
    /// How each cell looks, the widths of the columns in pixels, and whether no lines stand
    /// between cells; only of a sheet that is opened for reading.
    pub dress: Vec<Vec<Dress>>,
    pub widths: Vec<u32>,
    pub bare: bool,
}

/// How a cell looks, and over how many columns it runs; none when another one covers it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dress {
    pub css: String,
    pub span: usize,
}

/// Whether a cell is a number, which stands at the right.
pub fn counts(cell: &str) -> bool {
    let digits = cell.trim_matches([
        '-', '%', '\u{20b9}', '$', '\u{20ac}', '\u{a3}', '\u{a5}', ' ',
    ]);
    !digits.is_empty()
        && digits
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b','))
}

impl Grid {
    /// Every row as long as the longest.
    pub fn even(name: String, mut rows: Vec<Vec<String>>, cut: bool) -> Option<Self> {
        let wide = rows.iter().map(Vec::len).max()?;
        for row in &mut rows {
            row.resize(wide, String::new());
        }
        (wide > 0).then_some(Self {
            name,
            rows,
            cut,
            ..Self::default()
        })
    }
}

/// The sign between the cells: the one the first line has most of.
fn between(text: &str) -> char {
    let line = text.lines().next().unwrap_or_default();
    let most = [',', ';', '\t']
        .into_iter()
        .rev()
        .max_by_key(|s| line.matches(*s).count());
    most.unwrap_or(',')
}

/// Reads the beginning of a table; a cell in quotes may hold anything, also line breaks.
pub fn rows(text: &str, sign: Option<char>, room: &Room) -> Option<Grid> {
    let sign = sign.unwrap_or_else(|| between(text));
    let (mut out, mut row, mut now) = (Vec::new(), Vec::new(), String::new());
    let mut quoted = false;
    let mut letters = text.chars().peekable();
    while let Some(c) = letters.next() {
        match c {
            '"' if quoted && letters.peek() == Some(&'"') => {
                letters.next();
                now.push('"');
            }
            '"' => quoted = !quoted,
            c if c == sign && !quoted => {
                row.push(room.cell(&now));
                now.clear();
            }
            '\n' if !quoted => {
                row.push(room.cell(&now));
                now.clear();
                let row: Vec<String> = std::mem::take(&mut row);
                if row.iter().any(|c| !c.is_empty()) {
                    out.push(row);
                }
                if out.len() == room.rows {
                    break;
                }
            }
            c => now.push(c),
        }
    }
    if out.len() < room.rows && !(row.is_empty() && now.trim().is_empty()) {
        row.push(room.cell(&now));
        out.push(row);
    }
    let mut cut = letters.any(|c| !c.is_whitespace());
    for row in &mut out {
        cut |= row.len() > room.columns;
        row.truncate(room.columns);
    }
    Grid::even(String::new(), out, cut)
}

#[cfg(test)]
mod tests {
    use super::super::{CARD, WHOLE};
    use super::*;

    #[test]
    fn quotes_and_signs_are_understood() {
        let got = rows(
            "name,note\r\n\"Rao, A\",\"says \"\"hi\"\"\nagain\"\n\nB",
            None,
            &CARD,
        )
        .expect("rows")
        .rows;
        assert_eq!(got[0], ["name", "note"]);
        assert_eq!(got[1], ["Rao, A", "says \"hi\"\nagain"]);
        assert_eq!(got[2], ["B", ""]);
        assert_eq!(rows("a\tb,c", None, &CARD).expect("one").rows[0].len(), 2);
        assert_eq!(
            rows("a;b;c\n1,5;2;3", None, &CARD)
                .expect("semicolons")
                .rows[1][0],
            "1,5"
        );
        let long = "a,b,c,d,e,f,g\n".repeat(40);
        let card = rows(&long, None, &CARD).expect("cut");
        assert_eq!(
            (card.rows.len(), card.rows[0].len(), card.cut),
            (12, 7, true)
        );
        let whole = rows(&long, None, &WHOLE).expect("whole");
        assert_eq!(
            (whole.rows.len(), whole.rows[0].len(), whole.cut),
            (40, 7, false)
        );
        assert!(rows("\n\n", None, &CARD).is_none());
    }
}
