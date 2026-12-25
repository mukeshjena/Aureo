//! The sheets of an Excel file as rows of words. A formula that was saved without its result, as
//! scripts write them, is worked out here, so that nobody sees an empty cell.

mod chart;
mod formula;
mod look;
mod named;
mod report;
mod style;

use std::cell::{Cell as Count, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use super::office::{is, plain, tags, value};
use super::table::Grid;
use super::zip::Zip;
use super::Room;
pub use chart::count as charts;
use formula::{Ask, Found, Val};
use named::Table;
pub use report::{report, Report};
use style::Style;

/// Sheets that are read, and cells of each; the rest is only hinted at.
const SHEETS: usize = 12;
const CELLS: usize = 60_000;
/// Formulas that ask for one another, one inside the other.
const DEEP: usize = 150;
/// Cells looked at for all formulas together, so that a strange file ends.
const LOOKS: usize = 400_000;

/// What stands in a cell.
#[derive(Debug, Clone)]
enum Raw {
    Text(String),
    Number(f64, Style),
    /// Without its equals sign.
    Formula(String, Style),
}

/// Row and column, both from 0.
type Place = (usize, usize);

struct Sheet {
    name: String,
    /// Its place in the archive.
    file: String,
    cells: BTreeMap<Place, Raw>,
    cut: bool,
}

/// "C7" is column 2.
fn column(place: &str) -> Option<usize> {
    let letters = place.bytes().take_while(u8::is_ascii_uppercase);
    let n = letters.fold(0usize, |n, b| {
        n.saturating_mul(26)
            .saturating_add(usize::from(b - b'A') + 1)
    });
    n.checked_sub(1)
}

/// Column 2 is "C".
fn letters(mut col: usize) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, char::from(b'A' + (col % 26) as u8));
        match col / 26 {
            0 => return out,
            n => col = n - 1,
        }
    }
}

/// The words cells share, by number.
fn shared(xml: &str) -> Vec<String> {
    let (mut out, mut now) = (Vec::new(), String::new());
    for (tag, words) in tags(xml) {
        if is(tag, "t") {
            now.push_str(&plain(words));
        } else if tag == "/si" || tag == "si/" {
            out.push(std::mem::take(&mut now));
        }
    }
    out
}

/// The files of the sheets in the order of their tabs, with the names on these.
fn tabs(zip: &Zip) -> Vec<(String, String)> {
    let mut files: Vec<String> = zip
        .names()
        .into_iter()
        .filter(|n| n.starts_with("xl/worksheets/") && n.ends_with(".xml"))
        .collect();
    files.sort_by_key(|n| (n.len(), n.clone()));
    let read = |name: &str| zip.read(name).unwrap_or_default();
    let (book, links) = (read("xl/workbook.xml"), read("xl/_rels/workbook.xml.rels"));
    let file_of = |id: &str| {
        let mut all = tags(&links).filter(|(tag, _)| value(tag, "Id") == Some(id));
        let target = value(all.next()?.0, "Target")?;
        let end = target.trim_start_matches("/xl/");
        files.iter().find(|f| f.ends_with(end)).cloned()
    };
    let named: Vec<(String, String)> = tags(&book)
        .filter(|(tag, _)| is(tag, "sheet"))
        .filter_map(|(tag, _)| Some((plain(value(tag, "name")?), file_of(value(tag, "r:id")?)?)))
        .collect();
    if named.is_empty() {
        return files.into_iter().map(|f| (String::new(), f)).collect();
    }
    named
}

fn cells(xml: &str, words: &[String], styles: &[Style]) -> (BTreeMap<Place, Raw>, bool) {
    let mut out: BTreeMap<Place, Raw> = BTreeMap::new();
    let (mut at, mut next, mut kind, mut style): (Place, _, _, _) = ((0, 0), 0, "", Style::Plain);
    let mut rows = 0;
    for (tag, text) in tags(xml) {
        if is(tag, "row") {
            let number = value(tag, "r").and_then(|r| r.parse::<usize>().ok());
            rows = number.unwrap_or(rows + 1).max(1);
            (at, next) = ((rows - 1, 0), 0);
        } else if is(tag, "c") {
            let col = value(tag, "r").and_then(column).unwrap_or(next);
            (at, next) = ((rows.max(1) - 1, col), col + 1);
            kind = value(tag, "t").unwrap_or_default();
            let number = value(tag, "s").and_then(|s| s.parse::<usize>().ok());
            style = number
                .and_then(|n| styles.get(n).copied())
                .unwrap_or_default();
        } else if is(tag, "f") && !text.is_empty() {
            out.insert(at, Raw::Formula(plain(text), style));
        } else if (is(tag, "v") || is(tag, "t")) && !text.is_empty() {
            let raw = match kind {
                "s" => Raw::Text(
                    text.parse()
                        .ok()
                        .and_then(|n: usize| words.get(n).cloned())
                        .unwrap_or_default(),
                ),
                "b" => Raw::Text(if text == "1" { "TRUE" } else { "FALSE" }.into()),
                "n" | "" => match text.trim().parse() {
                    Ok(n) => Raw::Number(n, style),
                    Err(_) => Raw::Text(plain(text)),
                },
                // Words in several styles come in pieces.
                "inlineStr" => match out.remove(&at) {
                    Some(Raw::Text(before)) => Raw::Text(before + &plain(text)),
                    _ => Raw::Text(plain(text)),
                },
                _ => Raw::Text(plain(text)),
            };
            out.insert(at, raw);
            if out.len() >= CELLS {
                return (out, true);
            }
        }
    }
    (out, false)
}

struct Book {
    sheets: Vec<Sheet>,
    tables: Vec<Table>,
    /// Names for single places, with what they stand for.
    names: Vec<(String, String)>,
    /// Formulas being worked out now, and those that turned out to need themselves.
    open: RefCell<BTreeSet<(usize, Place)>>,
    circles: RefCell<BTreeSet<(usize, Place)>>,
    /// Nothing for what cannot be worked out.
    known: RefCell<BTreeMap<(usize, Place), Option<Val>>>,
    looks: Count<usize>,
}

impl Book {
    /// What a cell holds for a formula; nothing when it cannot be worked out.
    fn val(&self, sheet: usize, place: Place, deep: usize) -> Option<Val> {
        self.looks.set(self.looks.get() + 1);
        if deep > DEEP || self.looks.get() > LOOKS {
            return None;
        }
        let page = &self.sheets[sheet];
        match page.cells.get(&place) {
            // Beyond what was read nobody knows.
            None => (!page.cut).then_some(Val::Empty),
            Some(Raw::Text(t)) => Some(Val::Text(t.clone())),
            Some(Raw::Number(n, _)) => Some(Val::Num(*n)),
            Some(Raw::Formula(f, _)) => {
                if self.open.borrow().contains(&(sheet, place)) {
                    self.circles.borrow_mut().insert((sheet, place));
                    return None;
                }
                if let Some(v) = self.known.borrow().get(&(sheet, place)) {
                    return v.clone();
                }
                self.open.borrow_mut().insert((sheet, place));
                let got = formula::work_out(f, &mut |ask, nested| {
                    self.found(sheet, place, ask, deep + 1 + nested)
                });
                self.open.borrow_mut().remove(&(sheet, place));
                self.known.borrow_mut().insert((sheet, place), got.clone());
                got
            }
        }
    }

    /// What a formula in the cell `at` asks for.
    fn found(&self, here: usize, at: Place, ask: Ask, deep: usize) -> Option<Found> {
        let named = |n: &str| {
            let mut all = self.sheets.iter();
            all.position(|s| s.name.eq_ignore_ascii_case(n))
        };
        let (sheet, from, to) = match ask {
            Ask::Name(name) => {
                let mut all = self.names.iter();
                let (_, meant) = all.find(|(n, _)| n.eq_ignore_ascii_case(name))?;
                return formula::refer(meant, &mut |ask, nested| match ask {
                    // Names of names could go round in circles.
                    Ask::Name(_) => None,
                    ask => self.found(here, at, ask, deep + 1 + nested),
                });
            }
            Ask::Range(None, from, to) => (here, from, to),
            Ask::Range(Some(n), from, to) => (named(n)?, from, to),
            Ask::Column(table, column, own) => {
                let table = Table::find(&self.tables, table, here, at)?;
                let (from, to) = table.column(column, own.then_some(at.0))?;
                (table.sheet, from, to)
            }
        };
        let page = &self.sheets[sheet];
        if from == to {
            return Some(vec![((0, 0), self.val(sheet, from, deep)?)]);
        }
        if page.cut {
            return None;
        }
        // Only cells with something in them: a range may be a whole column.
        let rows = page.cells.range((from.0, 0)..=(to.0, usize::MAX));
        rows.filter(|((_, c), _)| (from.1..=to.1).contains(c))
            .map(|(at, _)| {
                let place = (at.0 - from.0, at.1 - from.1);
                Some((place, self.val(sheet, *at, deep)?))
            })
            .collect()
    }

    fn words(&self, sheet: usize, place: Place, raw: &Raw) -> String {
        match raw {
            Raw::Text(t) => t.clone(),
            Raw::Number(n, style) => style.show(*n),
            Raw::Formula(f, style) => match self.val(sheet, place, 0) {
                Some(Val::Num(n)) => style.show(n),
                Some(Val::Text(t)) => t,
                Some(Val::Empty) => "0".into(),
                None => format!("={f}"),
            },
        }
    }

    /// The rows with something in them, and where they stand in the sheet.
    fn grid(&self, sheet: usize, room: &Room) -> Option<(Grid, Vec<usize>)> {
        let page = &self.sheets[sheet];
        let (mut rows, mut places, mut cut) = (Vec::<Vec<String>>::new(), Vec::new(), page.cut);
        for (&(r, c), raw) in &page.cells {
            if c >= room.columns {
                cut = true;
                continue;
            }
            let words = room.cell(&self.words(sheet, (r, c), raw));
            if words.is_empty() {
                continue;
            }
            if places.last() != Some(&r) {
                if rows.len() == room.rows {
                    cut = true;
                    break;
                }
                rows.push(Vec::new());
                places.push(r);
            }
            if let Some(row) = rows.last_mut() {
                row.resize(row.len().max(c + 1), String::new());
                row[c] = words;
            }
        }
        Some((Grid::even(page.name.clone(), rows, cut)?, places))
    }
}

/// Reads the file; the number says how many sheets it has.
fn open(zip: &Zip) -> (Book, usize) {
    let tabs = tabs(zip);
    let words = zip.read("xl/sharedStrings.xml");
    let words = words.map(|w| shared(&w)).unwrap_or_default();
    let styles = zip.read("xl/styles.xml");
    let styles = styles.map(|s| style::all(&s)).unwrap_or_default();
    let (mut sheets, mut tables) = (Vec::new(), Vec::new());
    for (name, file) in tabs.iter().take(SHEETS) {
        let (cells, cut) = cells(&zip.read(file).unwrap_or_default(), &words, &styles);
        tables.extend(named::of(zip, file, sheets.len()));
        sheets.push(Sheet {
            name: name.clone(),
            file: file.clone(),
            cells,
            cut,
        });
    }
    let main = zip.read("xl/workbook.xml").unwrap_or_default();
    let names = tags(&main).filter(|(tag, _)| is(tag, "definedName"));
    let names = names.filter_map(|(tag, meant)| Some((plain(value(tag, "name")?), plain(meant))));
    let book = Book {
        sheets,
        tables,
        names: names.collect(),
        open: RefCell::default(),
        circles: RefCell::default(),
        known: RefCell::default(),
        looks: Count::new(0),
    };
    (book, tabs.len())
}

/// The sheets with something in them, as many as there is room for, and how many the file has.
pub fn sheets(zip: &Zip, room: &Room) -> Option<(Vec<Grid>, usize)> {
    let (book, count) = open(zip);
    let looks = zip.read("xl/styles.xml");
    let looks = looks.map(|s| look::all(&s)).unwrap_or_default();
    let shown = |n: usize| {
        let (page, grid) = (&book.sheets[n], book.grid(n, room));
        let charts = match room.reading {
            true => chart::of(zip, &book, &page.file),
            false => Vec::new(),
        };
        // One may hold nothing but charts.
        let alone = || Grid {
            name: page.name.clone(),
            ..Grid::default()
        };
        let grid = grid.map(|(mut grid, places)| {
            if !looks.is_empty() {
                let xml = zip.read(&page.file).unwrap_or_default();
                look::dress(&mut grid, &xml, &looks, &places);
            }
            grid
        });
        let grid = grid.or_else(|| (!charts.is_empty()).then(alone))?;
        Some(Grid { charts, ..grid })
    };
    let grids: Vec<Grid> = (0..book.sheets.len())
        .filter_map(shown)
        .take(room.pages)
        .collect();
    (!grids.is_empty()).then_some((grids, count))
}

#[cfg(test)]
mod tests {
    use super::super::zip::pack;
    use super::super::{CARD, WHOLE};
    use super::*;

    fn zip(files: &[(&str, &str)]) -> Zip {
        Zip::read_all(pack(files)).expect("zip")
    }

    #[test]
    fn a_sheet_gives_its_cells_in_their_columns() {
        let words = "<sst><si><t>Item</t></si><si><r><t>Pri</t></r><r><t>ce</t></r></si></sst>";
        let xml = "<sheetData><row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"C1\" t=\"s\"><v>1</v></c></row>\
<row r=\"2\"><c r=\"A2\" t=\"inlineStr\"><is><t>Tea</t></is></c><c r=\"B2\"/><c r=\"C2\"><v>12.300000000000001</v></c></row></sheetData>";
        let z = zip(&[
            ("xl/sharedStrings.xml", words),
            ("xl/worksheets/sheet1.xml", xml),
        ]);
        let (got, count) = sheets(&z, &CARD).expect("sheet");
        assert_eq!(got[0].rows, [["Item", "", "Price"], ["Tea", "", "12.3"]]);
        assert_eq!((count, column("AB3"), column("7")), (1, Some(27), None));
    }

    #[test]
    fn formulas_without_a_result_are_worked_out() {
        let first = "<sheetData><row r=\"1\"><c r=\"A1\"><v>1500</v></c><c r=\"B1\"><v>2.5</v></c><c r=\"C1\"><f>A1*B1</f><v></v></c></row>\
<row r=\"2\"><c r=\"A2\"><v>500</v></c><c r=\"B2\"><f>A2/SUM(A1:A2)</f><v/></c><c r=\"C2\"><f>C2+1</f></c></row>\
<row r=\"3\"><c r=\"A3\"><f>SUM(A1:A2)</f></c><c r=\"B3\"><f>OFFSET(A1,1,1)</f></c><c r=\"C3\"><f>A1/0</f></c></row></sheetData>";
        let second = "<sheetData><row r=\"1\"><c r=\"A1\"><f>'My plan'!A3 - 1</f></c><c r=\"B1\"><f>A1</f><v>7</v></c></row></sheetData>";
        let book = "<sheets><sheet name=\"Sum\" sheetId=\"1\" r:id=\"rId2\"/><sheet name=\"My plan\" sheetId=\"2\" r:id=\"rId1\"/></sheets>";
        let links = "<Relationships><Relationship Id=\"rId1\" Target=\"/xl/worksheets/sheet1.xml\"/><Relationship Target=\"worksheets/sheet2.xml\" Id=\"rId2\"/></Relationships>";
        let z = zip(&[
            ("xl/workbook.xml", book),
            ("xl/_rels/workbook.xml.rels", links),
            ("xl/worksheets/sheet1.xml", first),
            ("xl/worksheets/sheet2.xml", second),
        ]);
        let (got, count) = sheets(&z, &WHOLE).expect("sheets");
        assert_eq!((count, got[0].name.as_str()), (2, "Sum"));
        // A result that was saved is taken as it is.
        assert_eq!(got[0].rows, [["1999", "7"]]);
        assert_eq!(got[1].rows[0], ["1500", "2.5", "3750"]);
        assert_eq!(got[1].rows[1], ["500", "0.25", "=C2+1"]);
        assert_eq!(got[1].rows[2], ["2000", "=OFFSET(A1,1,1)", "#DIV/0!"]);
        assert_eq!(sheets(&z, &CARD).expect("card").0.len(), 1);
    }
    #[test]
    fn tables_are_known_by_name() {
        let costs = "<sheetData><row r=\"1\"><c r=\"A1\" t=\"str\"><v>Kind</v></c><c r=\"B1\" t=\"str\"><v>Amount</v></c><c r=\"C1\" t=\"str\"><v>Twice</v></c></row>\
<row r=\"2\"><c r=\"A2\" t=\"str\"><v>Food</v></c><c r=\"B2\"><v>10</v></c><c r=\"C2\"><f>[@Amount]*2</f></c></row>\
<row r=\"3\"><c r=\"A3\" t=\"str\"><v>Rent</v></c><c r=\"B3\"><v>30</v></c><c r=\"C3\"><f>Costs[[#This Row],[Amount]]*2</f></c></row>\
<row r=\"4\"><c r=\"B4\"><f>SUBTOTAL(109,[Amount])</f></c><c r=\"C4\"><f>SUMIFS(Costs[Twice],Costs[Kind],A2)</f></c></row></sheetData>";
        let table = "<table name=\"T\" displayName=\"Costs\" ref=\"A1:C4\" totalsRowCount=\"1\"><tableColumns count=\"3\"><tableColumn id=\"1\" name=\"Kind\"/><tableColumn id=\"2\" name=\"Amount\"/><tableColumn id=\"3\" name=\"Twice\"/></tableColumns></table>";
        let links = "<Relationships><Relationship Id=\"rId1\" Target=\"/xl/tables/table1.xml\"/></Relationships>";
        let z = zip(&[
            ("xl/worksheets/sheet1.xml", costs),
            ("xl/worksheets/_rels/sheet1.xml.rels", links),
            ("xl/tables/table1.xml", table),
        ]);
        let rows = &sheets(&z, &CARD).expect("sheet").0[0].rows;
        assert_eq!(
            rows[1..],
            [["Food", "10", "20"], ["Rent", "30", "60"], ["", "40", "20"]]
        );
    }

    #[test]
    fn long_chains_and_circles_end() {
        let open = "(".repeat(9);
        let close = ")".repeat(9);
        let mut down = String::new();
        let mut up = String::new();
        for n in 1..=900 {
            let (before, after) = (n - 1, n + 1);
            let first = if n == 1 {
                "1".into()
            } else {
                format!("A{before}+1")
            };
            down += &format!("<row r=\"{n}\"><c r=\"A{n}\"><f>{first}</f></c></row>");
            up += &format!(
                "<row r=\"{n}\"><c r=\"A{n}\"><f>SUM({open}SUM(A{after},1){close})</f></c></row>"
            );
        }
        let circle =
            "<row r=\"1\"><c r=\"A1\"><f>SUM(B1,B1)</f></c><c r=\"B1\"><f>SUM(A1,A1)</f></c></row>";
        let z = zip(&[
            ("xl/worksheets/sheet1.xml", &down),
            ("xl/worksheets/sheet2.xml", &up),
            ("xl/worksheets/sheet3.xml", circle),
        ]);
        let (got, _) = sheets(&z, &WHOLE).expect("sheets");
        assert_eq!(got[0].rows[399], ["400"]);
        assert!(got[1].rows[0][0].starts_with("=SUM("));
        assert_eq!(got[2].rows, [["=SUM(B1,B1)", "=SUM(A1,A1)"]]);
        // A long chain is not a circle.
        let wrong = report(&z).wrong;
        assert_eq!(wrong.len(), 1, "{wrong:?}");
        assert!(wrong[0].contains("!A1 `=SUM(B1,B1)` needs its own result"));
        assert_eq!(
            (letters(0), letters(27), letters(701)),
            ("A".into(), "AB".into(), "ZZ".into())
        );
    }

    #[test]
    fn names_stand_for_places() {
        let xml = "<sheetData><row r=\"1\"><c r=\"A1\"><v>5</v></c><c r=\"B1\"><f>Rate*2+SUM(Both)</f></c><c r=\"C1\"><f>Other</f></c><c r=\"D1\"><f>A1/Z1</f></c></row><row r=\"2\"><c r=\"A2\"><v>6</v></c></row></sheetData>";
        let book = "<sheets><sheet name=\"One\" r:id=\"r1\"/></sheets><definedNames><definedName name=\"Rate\">One!$A$1</definedName><definedName name=\"Both\">One!$A$1:$A$2</definedName><definedName name=\"Other\">Rate</definedName></definedNames>";
        let links = "<Relationship Id=\"r1\" Target=\"worksheets/sheet1.xml\"/>";
        let z = zip(&[
            ("xl/workbook.xml", book),
            ("xl/_rels/workbook.xml.rels", links),
            ("xl/worksheets/sheet1.xml", xml),
        ]);
        let rows = &sheets(&z, &CARD).expect("sheet").0[0].rows;
        assert_eq!(rows[0], ["5", "21", "=Other", "#DIV/0!"]);
        assert_eq!(report(&z).wrong, ["One!D1 `=A1/Z1` divides by zero"]);
    }
}
