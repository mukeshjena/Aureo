//! The named tables of an Excel file, whose columns formulas call by name: `Costs[Amount]`.

use super::super::office::{is, plain, tags, value};
use super::super::zip::Zip;
use super::{formula, Place};

pub struct Table {
    name: String,
    /// The sheet it lies on, by number.
    pub sheet: usize,
    /// Its rows without the heading and the totals.
    from: Place,
    to: Place,
    columns: Vec<String>,
}

impl Table {
    fn read(xml: &str, sheet: usize) -> Option<Self> {
        let (tag, _) = tags(xml).find(|(tag, _)| is(tag, "table"))?;
        let (from, to) = value(tag, "ref")?.split_once(':')?;
        let (from, to) = (formula::place(from, false)?, formula::place(to, true)?);
        let count = |name: &str, usual: usize| {
            let given = value(tag, name).and_then(|n| n.parse().ok());
            given.unwrap_or(usual)
        };
        let columns = tags(xml).filter(|(tag, _)| is(tag, "tableColumn"));
        Some(Self {
            name: plain(value(tag, "displayName").or_else(|| value(tag, "name"))?),
            sheet,
            from: (from.0 + count("headerRowCount", 1), from.1),
            to: (to.0.checked_sub(count("totalsRowCount", 0))?, to.1),
            columns: columns
                .filter_map(|(tag, _)| value(tag, "name").map(plain))
                .collect(),
        })
    }

    /// Where a column lies: all of it, or only the cell in `row`.
    pub fn column(&self, name: &str, row: Option<usize>) -> Option<(Place, Place)> {
        let at = self
            .columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(name))?;
        let col = self.from.1 + at;
        let (first, last) = match row {
            Some(row) => (row, row),
            None => (self.from.0, self.to.0),
        };
        let inside = first >= self.from.0 && last <= self.to.0 && first <= last;
        inside.then_some(((first, col), (last, col)))
    }

    /// The table with this name; without one, the table that holds the cell, also in the row of
    /// its totals.
    pub fn find<'a>(all: &'a [Self], name: &str, sheet: usize, at: Place) -> Option<&'a Self> {
        all.iter().find(|t| match name {
            "" => {
                t.sheet == sheet
                    && (t.from.0..=t.to.0 + 1).contains(&at.0)
                    && (t.from.1..=t.to.1).contains(&at.1)
            }
            n => t.name.eq_ignore_ascii_case(n),
        })
    }
}

/// The tables on a sheet, by the file of the sheet.
pub fn of(zip: &Zip, file: &str, sheet: usize) -> Vec<Table> {
    let short = file.rsplit('/').next().unwrap_or(file);
    let links = zip.read(&format!("xl/worksheets/_rels/{short}.rels"));
    let links = links.unwrap_or_default();
    let targets = tags(&links).filter_map(|(tag, _)| value(tag, "Target"));
    let files = targets.filter_map(|t| t.rsplit_once("tables/").map(|(_, name)| name));
    files
        .filter_map(|name| Table::read(&zip.read(&format!("xl/tables/{name}"))?, sheet))
        .collect()
}
