//! Works out the everyday formulas of a sheet. What is not known gives nothing, and the cell then
//! shows the formula itself. A division by nothing is an endless number; something that was looked
//! up and not found is no number at all.

mod calls;
mod rule;

use super::{column, Place};

/// Brackets inside brackets.
const NESTED: usize = 24;

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Empty,
    Num(f64),
    Text(String),
}

impl Val {
    fn num(&self) -> Option<f64> {
        match self {
            Self::Empty => Some(0.0),
            Self::Num(n) => Some(*n),
            Self::Text(_) => None,
        }
    }

    fn text(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Num(n) => n.to_string(),
            Self::Text(t) => t.clone(),
        }
    }
}

/// The cells a formula asks for.
#[derive(Debug, Clone, Copy)]
pub enum Ask<'a> {
    /// The sheet's name, the first place and the last.
    Range(Option<&'a str>, Place, Place),
    /// A column of a table by their names, or only its cell in the row of the formula. Without a
    /// name it is the table the formula stands in.
    Column(&'a str, &'a str, bool),
    /// What a name stands for.
    Name(&'a str),
}

/// Filled cells, each with its place counted from the first of the range.
pub type Found = Vec<(Place, Val)>;

/// Gives what was asked for; the number says how many brackets are open.
type Cells<'a> = &'a mut dyn FnMut(Ask, usize) -> Option<Found>;

struct Reader<'a> {
    rest: &'a str,
    cells: Cells<'a>,
    nested: usize,
}

pub fn work_out(formula: &str, cells: Cells) -> Option<Val> {
    let mut reader = Reader {
        rest: formula.trim().trim_start_matches('='),
        cells,
        nested: 0,
    };
    let got = reader.compare()?;
    reader.rest.trim().is_empty().then_some(got)
}

/// The cells a name stands for, as it is written in the file: `Plan!$B$9`.
pub fn refer(meant: &str, cells: Cells) -> Option<Found> {
    let mut reader = Reader {
        rest: meant.trim(),
        cells,
        nested: 0,
    };
    let got = reader.range()?;
    reader.rest.trim().is_empty().then_some(got)
}

/// "$B$7" is row 6, column 1; "B" alone is a whole column, which starts at row 0.
pub fn place(word: &str, end: bool) -> Option<Place> {
    let word = word.replace('$', "").to_ascii_uppercase();
    let letters = word.bytes().take_while(u8::is_ascii_uppercase).count();
    let col = column(&word).filter(|_| (1..=3).contains(&letters))?;
    let row = match &word[letters..] {
        "" => usize::from(end) * (usize::MAX - 1),
        n => n.parse::<usize>().ok()?.checked_sub(1)?,
    };
    Some((row, col))
}

impl<'a> Reader<'a> {
    fn eat(&mut self, sign: &str) -> bool {
        let rest = self.rest.trim_start();
        let Some(after) = rest.strip_prefix(sign) else {
            return false;
        };
        self.rest = after;
        true
    }

    fn compare(&mut self) -> Option<Val> {
        self.nested += 1;
        if self.nested > NESTED {
            return None;
        }
        let mut left = self.join()?;
        // The longer signs first.
        while let Some(sign) = ["<=", ">=", "<>", "<", ">", "="]
            .into_iter()
            .find(|s| self.eat(s))
        {
            let right = self.join()?;
            let order = match (left.num(), right.num()) {
                (Some(a), Some(b)) => a.partial_cmp(&b)?,
                _ => left.text().to_lowercase().cmp(&right.text().to_lowercase()),
            };
            let yes = match sign {
                "<=" => order.is_le(),
                ">=" => order.is_ge(),
                "<>" => order.is_ne(),
                "<" => order.is_lt(),
                ">" => order.is_gt(),
                _ => order.is_eq(),
            };
            left = Val::Num(f64::from(u8::from(yes)));
        }
        self.nested -= 1;
        Some(left)
    }

    fn join(&mut self) -> Option<Val> {
        let mut left = self.sum()?;
        while self.eat("&") {
            left = Val::Text(left.text() + &self.sum()?.text());
        }
        Some(left)
    }

    fn sum(&mut self) -> Option<Val> {
        let mut left = self.product()?;
        loop {
            left = if self.eat("+") {
                Val::Num(left.num()? + self.product()?.num()?)
            } else if self.eat("-") {
                Val::Num(left.num()? - self.product()?.num()?)
            } else {
                return Some(left);
            }
        }
    }

    fn product(&mut self) -> Option<Val> {
        let mut left = self.power()?;
        loop {
            left = if self.eat("*") {
                Val::Num(left.num()? * self.power()?.num()?)
            } else if self.eat("/") {
                let (over, by) = (left.num()?, self.power()?.num()?);
                Val::Num(if by == 0.0 { f64::INFINITY } else { over / by })
            } else {
                return Some(left);
            }
        }
    }

    fn power(&mut self) -> Option<Val> {
        let mut left = self.one()?;
        loop {
            left = if self.eat("^") {
                Val::Num(left.num()?.powf(self.one()?.num()?))
            } else if self.eat("%") {
                Val::Num(left.num()? / 100.0)
            } else {
                return Some(left);
            }
        }
    }

    fn one(&mut self) -> Option<Val> {
        self.nested += 1;
        if self.nested > NESTED {
            return None;
        }
        let got = self.single();
        self.nested -= 1;
        got
    }

    fn single(&mut self) -> Option<Val> {
        if self.eat("-") {
            return Some(Val::Num(-self.one()?.num()?));
        }
        if self.eat("+") {
            return self.one();
        }
        if self.eat("(") {
            let inner = self.compare()?;
            return self.eat(")").then_some(inner);
        }
        if self.eat("\"") {
            let (text, rest) = self.rest.split_once('"')?;
            self.rest = rest;
            // Two quotes mean one, which is rare enough to leave.
            return (!rest.starts_with('"')).then(|| Val::Text(text.to_string()));
        }
        let rest = self.rest.trim_start();
        if rest.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
            let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.');
            let (number, after) = rest.split_at(end.unwrap_or(rest.len()));
            self.rest = after;
            return number.parse().ok().map(Val::Num);
        }
        let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && !"$_.".contains(c));
        let word = &rest[..end.unwrap_or(rest.len())];
        if rest[word.len()..].starts_with('(') {
            self.rest = &rest[word.len() + 1..];
            return self.function(&word.to_ascii_uppercase());
        }
        match word.to_ascii_uppercase().as_str() {
            "TRUE" | "FALSE" => {
                self.rest = &rest[word.len()..];
                Some(Val::Num(f64::from(u8::from(word.len() == 4))))
            }
            _ => {
                let mut found = self.range()?;
                // An empty cell comes too, when it is the only one.
                (found.len() == 1).then(|| found.remove(0).1)
            }
        }
    }

    /// What stands in square brackets behind the name of a table: a column, maybe of this row.
    fn column_of(&mut self, table: &'a str, inside: &'a str) -> Option<Found> {
        let mut deep = 0usize;
        let end = inside.find(|c| {
            deep = match c {
                '[' => deep + 1,
                ']' => deep.saturating_sub(1),
                _ => deep,
            };
            deep == 0
        })?;
        let named = &inside[1..end];
        let own = named
            .strip_prefix('@')
            .or_else(|| named.strip_prefix("[#This Row],"));
        let column = own.unwrap_or(named);
        let column = column
            .strip_prefix('[')
            .and_then(|c| c.strip_suffix(']'))
            .unwrap_or(column);
        if column.contains(['[', ']', '#', ',']) {
            return None;
        }
        let got = (self.cells)(Ask::Column(table, column, own.is_some()), self.nested)?;
        self.rest = &inside[end + 1..];
        Some(got)
    }

    /// The values of "B2", "B2:C9", "Plan!B2", "'My plan'!B:B" or "Costs[Amount]", when one
    /// stands here.
    fn range(&mut self) -> Option<Found> {
        let mut rest = self.rest.trim_start();
        let mut sheet = None;
        if let Some(quoted) = rest.strip_prefix('\'') {
            let (name, after) = quoted.split_once("'!")?;
            (sheet, rest) = (Some(name), after);
        }
        let word = |s: &'a str| {
            let end = s.find(|c: char| !c.is_alphanumeric() && c != '$' && c != '_');
            s.split_at(end.unwrap_or(s.len()))
        };
        let (mut from, mut after) = word(rest);
        if sheet.is_none() && after.starts_with('[') {
            return self.column_of(from, after);
        }
        if let (None, Some(more)) = (sheet, after.strip_prefix('!')) {
            sheet = Some(from);
            (from, after) = word(more);
        }
        let mut to = from;
        let numbered = from.ends_with(|c: char| c.is_ascii_digit());
        if let Some(more) = after.strip_prefix(':') {
            (to, after) = word(more);
        } else if sheet.is_none() && !from.is_empty() && !(numbered && place(from, false).is_some())
        {
            let got = (self.cells)(Ask::Name(from), self.nested)?;
            self.rest = after;
            return Some(got);
        } else if !numbered {
            return None;
        }
        let (a, b) = (place(from, false)?, place(to, true)?);
        let (first, last) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
        let got = (self.cells)(Ask::Range(sheet, first, last), self.nested)?;
        self.rest = after;
        Some(got)
    }

    /// One argument: a range gives many values, anything else one.
    fn argument(&mut self) -> Option<Found> {
        let before = self.rest;
        if let Some(all) = self.range() {
            if self.rest.trim_start().starts_with([',', ')']) {
                return Some(all);
            }
        }
        self.rest = before;
        Some(vec![((0, 0), self.compare()?)])
    }

    fn function(&mut self, name: &str) -> Option<Val> {
        let mut args: Vec<Found> = Vec::new();
        while !self.eat(")") {
            if !args.is_empty() && !self.eat(",") {
                return None;
            }
            args.push(self.argument()?);
        }
        calls::call(name, &args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A1 to A3 hold 10, 20 and "x"; everything else is empty.
    fn work(formula: &str) -> Option<Val> {
        work_out(formula, &mut |ask, _| {
            let (from, to) = match ask {
                Ask::Range(None | Some("Plan"), from, to) => (from, to),
                Ask::Column("Costs", "My amount", false) => ((0, 0), (2, 0)),
                Ask::Column("" | "Costs", "My amount", true) => ((1, 0), (1, 0)),
                _ => return None,
            };
            let all = [
                (0, Val::Num(10.0)),
                (1, Val::Num(20.0)),
                (2, Val::Text("x".into())),
            ];
            if from == to {
                let hit = all.into_iter().find(|(r, _)| (*r, 0) == from);
                return Some(vec![((0, 0), hit.map_or(Val::Empty, |h| h.1))]);
            }
            let rows = all.into_iter().filter(|(r, _)| (from.0..=to.0).contains(r));
            let rows = rows.filter(|_| from.1 == 0);
            Some(rows.map(|(r, v)| ((r - from.0, 0), v)).collect())
        })
    }

    #[test]
    fn everyday_formulas_are_worked_out() {
        for (formula, wanted) in [
            ("1+2*3", 7.0),
            ("(1+2)*3-4/2", 7.0),
            ("-A1+$A$2", 10.0),
            ("SUM(A1:A3)", 30.0),
            ("SUM(A:A, 5, A1*2)", 55.0),
            ("Plan!A1+'Plan'!A2", 30.0),
            ("AVERAGE(A1:A2)", 15.0),
            ("MAX(A1:A3)-MIN(A1:A3)", 10.0),
            ("COUNTA(A1:A3)+COUNT(A1:A3)", 5.0),
            ("ROUND(A1/3, 1)", 3.3),
            ("IF(A1>=10, A2, 0)", 20.0),
            ("IF(B1=0,0,A1/B1)", 0.0),
            ("IFERROR(A1/B1, -1)", -1.0),
            ("A1*15%", 1.5),
            ("2^3", 8.0),
            ("SUM(Costs[My amount])", 30.0),
            ("[@[My amount]]*2+[@My amount]", 60.0),
            ("Costs[[#This Row],[My amount]]", 20.0),
            ("SUMIF(A1:A3,\">10\")", 20.0),
            ("SUMIFS(A1:A3,A1:A3,\">=\"&A1,A1:A3,\"<20\")", 10.0),
            ("COUNTIF(A:A,\"X\")", 1.0),
            ("AVERAGEIF(A1:A3,\">1\",A1:A3)", 15.0),
            ("MAXIFS(A1:A3,A1:A3,\"<20\")", 10.0),
            ("SUBTOTAL(109,Costs[My amount])", 30.0),
            ("SUBTOTAL(1,A1:A3)", 15.0),
            ("MEDIAN(A1:A3,60)", 20.0),
            ("SUMPRODUCT(A1:A3,A1:A3)", 500.0),
            ("LARGE(A1:A3,1)-SMALL(A1:A3,1)", 10.0),
            ("RANK(A1,A1:A3)", 2.0),
            ("IF(AND(A1>5,NOT(A2<5)),1,2)", 1.0),
            ("IFS(A1>10,1,OR(A1=10,A2=1),2)", 2.0),
            ("VLOOKUP(20,A1:B3,1,FALSE)", 20.0),
            ("VLOOKUP(15,A1:B3,1)", 10.0),
            ("MATCH(\"X\",A1:A3,0)", 3.0),
            ("INDEX(A1:A3,MATCH(20,A1:A3,0))", 20.0),
            ("_xlfn.XLOOKUP(7,A1:A3,A1:A3,5)", 5.0),
            ("IFNA(VLOOKUP(7,A1:B3,1,0),-1)", -1.0),
            ("ROUNDUP(3.2,0)+ROUNDDOWN(3.8,0)+ROUND(1.005,2)", 8.01),
            ("ROUNDUP(3,0)+INT(-1.5)+MOD(-3,5)", 3.0),
            ("YEAR(DATE(2026,14,1))*100+MONTH(DATE(2026,14,1))", 202702.0),
            ("DATE(2026,12,24)", 46380.0),
            ("LEN(TRIM(\" a  b \"))", 3.0),
        ] {
            assert_eq!(work(formula), Some(Val::Num(wanted)), "{formula}");
        }
        assert_eq!(work("A3&\" and \"&A1"), Some(Val::Text("x and 10".into())));
        assert!(matches!(work("A1/B1"), Some(Val::Num(n)) if n.is_infinite()));
        assert!(matches!(work("MATCH(7,A1:A3,0)"), Some(Val::Num(n)) if n.is_nan()));
        for (formula, wanted) in [
            (
                "\"Total \"&TEXT(A1*1234.5,\"$#,##0.00\")",
                "Total $12,345.00",
            ),
            ("TEXT(0.256,\"0%\")&TEXT(A1,\"0.0\")", "26%10.0"),
            (
                "LEFT(\"Hello\",2)&RIGHT(\"Hello\",2)&MID(\"Hello\",3,1)",
                "Helol",
            ),
            ("CONCATENATE(UPPER(A3),\"-\",A1)", "X-10"),
        ] {
            assert_eq!(work(formula), Some(Val::Text(wanted.into())), "{formula}");
        }
    }

    #[test]
    fn anything_else_is_left_as_it_is() {
        let deep = "(".repeat(5000);
        for formula in [
            "OFFSET(A1,1,0)",
            "A3+1",
            "Other!A1",
            "A1:A2",
            "1 2",
            "",
            "SUM(A1",
            &deep,
            "TODAY()",
            "ÄÖ+1",
        ] {
            assert_eq!(work(formula), None, "{formula}");
        }
    }
}
