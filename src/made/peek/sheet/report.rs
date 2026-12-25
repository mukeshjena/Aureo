//! What the model that made an Excel file is told about its formulas, so that it need not check
//! them itself: what is wrong with them, and what the others come to.

use super::{letters, open, Book, Place, Raw, Val, Zip};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub formulas: usize,
    /// They need themselves or divide by nothing, so they can have no result.
    pub wrong: Vec<String>,
    /// Those with functions that are not known here.
    pub unsure: Vec<String>,
    /// Results with the words in front of them; of a column of like formulas only the first.
    pub results: Vec<String>,
}

/// The formula without its row numbers: like ones down a column have the same.
fn shape(formula: &str) -> String {
    formula.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// The words to the left of a cell, which say what it is.
fn label(book: &Book, sheet: usize, (row, col): Place) -> String {
    let left = book.sheets[sheet].cells.range((row, 0)..(row, col));
    let mut words = left.rev().filter_map(|(_, raw)| match raw {
        Raw::Text(t) if !t.trim().is_empty() => Some(t.trim()),
        _ => None,
    });
    let words: String = words.next().unwrap_or_default().chars().take(40).collect();
    if words.is_empty() {
        words
    } else {
        format!(" ({words})")
    }
}

/// Why a result is none.
fn fault(got: Option<&Val>) -> Option<&'static str> {
    match got {
        Some(Val::Num(n)) if n.is_nan() => Some("finds nothing (#N/A)"),
        Some(Val::Num(n)) if n.is_infinite() => Some("divides by zero"),
        _ => None,
    }
}

pub fn report(zip: &Zip) -> Report {
    let (book, _) = open(zip);
    let mut out = Report::default();
    for (n, page) in book.sheets.iter().enumerate() {
        for (&(row, col), raw) in &page.cells {
            let Raw::Formula(f, _) = raw else { continue };
            out.formulas += 1;
            let got = book.val(n, (row, col), 0);
            let place = format!("{}!{}{}", page.name, letters(col), row + 1);
            if book.circles.borrow().contains(&(n, (row, col))) {
                out.wrong.push(format!(
                    "{place} `={f}` needs its own result (circular; its rows are probably off by one)"
                ));
            } else if let Some(why) = fault(got.as_ref()) {
                out.wrong.push(format!("{place} `={f}` {why}"));
            } else if got.is_none() {
                out.unsure.push(format!("{place} `={f}`"));
            } else {
                let above = row.checked_sub(1).and_then(|r| page.cells.get(&(r, col)));
                let again = matches!(above, Some(Raw::Formula(a, _)) if shape(a) == shape(f));
                if !again {
                    let label = label(&book, n, (row, col));
                    let words = book.words(n, (row, col), raw);
                    out.results.push(format!("{place}{label} = {words}"));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::super::zip::pack;
    use super::*;

    #[test]
    #[ignore = "shows the report on the file in AUREO_FILE"]
    fn a_file_from_outside() {
        let file = std::env::var("AUREO_FILE").expect("AUREO_FILE");
        let zip = super::super::super::zip::Zip::open(std::path::Path::new(&file)).expect("zip");
        println!("{:#?}", report(&zip));
    }

    #[test]
    fn results_come_with_their_words() {
        let xml = "<sheetData><row r=\"1\"><c r=\"A1\" t=\"str\"><v>Bus</v></c><c r=\"B1\"><v>40</v></c><c r=\"C1\"><f>B1*2</f></c></row>\
<row r=\"2\"><c r=\"A2\" t=\"str\"><v>Food</v></c><c r=\"B2\"><v>60</v></c><c r=\"C2\"><f>B2*2</f></c></row>\
<row r=\"3\"><c r=\"A3\" t=\"str\"><v>Total</v></c><c r=\"B3\"><f>SUM(B1:B2)</f></c><c r=\"C3\"><f>C3+1</f></c><c r=\"D3\"><f>XIRR(B1:B2)</f></c></row></sheetData>";
        let links = "<Relationship Id=\"r1\" Target=\"worksheets/sheet1.xml\"/>";
        let book = "<sheets><sheet name=\"Trip\" r:id=\"r1\"/></sheets>";
        let z = Zip::read_all(pack(&[
            ("xl/workbook.xml", book),
            ("xl/_rels/workbook.xml.rels", links),
            ("xl/worksheets/sheet1.xml", xml),
        ]));
        let got = report(&z.expect("zip"));
        assert_eq!(got.formulas, 5);
        assert_eq!(got.results, ["Trip!C1 (Bus) = 80", "Trip!B3 (Total) = 100"]);
        assert_eq!(got.unsure, ["Trip!D3 `=XIRR(B1:B2)`"]);
        assert!(got.wrong[0].starts_with("Trip!C3 `=C3+1` needs its own result"));
    }
}
