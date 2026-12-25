//! The charts of an Excel file, as settings for the app's own drawing of charts. Scripts save a
//! chart without its numbers, so these are taken from the cells it points to.

use serde_json::{json, Value};

use super::super::office::{plain, tags, value};
use super::super::zip::Zip;
use super::{formula, Book, Raw, Style, Val};

/// Charts of a sheet, and points of a line, that are drawn.
const CHARTS: usize = 8;
const POINTS: usize = 200;

/// What a chart takes from the cells: where they are, and what they held when it was saved.
#[derive(Default)]
struct Source {
    place: String,
    kept: Vec<String>,
}

#[derive(Default)]
struct Series {
    kind: &'static str,
    /// The room below a line is filled.
    area: bool,
    name: Source,
    labels: Source,
    values: Source,
}

#[derive(Default)]
struct Chart {
    title: String,
    /// Its bars lie.
    lying: bool,
    stacked: bool,
    sets: Vec<Series>,
}

/// A cell as it is shown, its number, and how that is written.
type Cell = (String, Option<f64>, Style);

/// The name of a tag without the set it is from, and whether it closes.
fn name(tag: &str) -> (&str, bool) {
    let (tag, closes) = match tag.strip_prefix('/') {
        Some(rest) => (rest, true),
        None => (tag, false),
    };
    let end = tag.find([' ', '/', '\n', '\r', '\t']).unwrap_or(tag.len());
    let word = &tag[..end];
    (word.rsplit(':').next().unwrap_or(word), closes)
}

/// The kinds that can be drawn, by the names of the file.
fn kind(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "barChart" | "bar3DChart" => "bar",
        "lineChart" | "line3DChart" | "areaChart" | "area3DChart" => "line",
        "pieChart" | "pie3DChart" | "ofPieChart" => "pie",
        "doughnutChart" => "doughnut",
        "radarChart" => "radar",
        "scatterChart" | "bubbleChart" => "scatter",
        _ => return None,
    })
}

impl Chart {
    fn read(xml: &str) -> Self {
        let mut out = Self::default();
        let (mut now, mut area, mut titled) = (None, false, false);
        let mut set: Option<Series> = None;
        let mut part = "";
        for (tag, words) in tags(xml) {
            let (name, closes) = name(tag);
            if let Some(kind) = kind(name).filter(|_| !closes) {
                (now, area) = (Some(kind), name.starts_with("area"));
                continue;
            }
            match name {
                // Those of the axes come after the first plot.
                "title" => titled = now.is_none() && !closes && !tag.ends_with('/'),
                "t" if titled => out.title.push_str(&plain(words)),
                "barDir" => out.lying = value(tag, "val") == Some("bar"),
                "grouping" => {
                    let way = value(tag, "val").unwrap_or_default();
                    out.stacked |= matches!(way, "stacked" | "percentStacked");
                }
                "ser" if closes => out.sets.extend(set.take()),
                "ser" => {
                    set = now.map(|kind| Series {
                        kind,
                        area,
                        ..Series::default()
                    });
                }
                "tx" | "cat" | "xVal" | "val" | "yVal" => part = if closes { "" } else { name },
                "f" | "v" if !closes => {
                    let Some(set) = set.as_mut() else { continue };
                    let source = match part {
                        "tx" => &mut set.name,
                        "cat" | "xVal" => &mut set.labels,
                        "val" | "yVal" => &mut set.values,
                        _ => continue,
                    };
                    if name == "f" {
                        source.place = plain(words);
                    } else if source.kept.len() < POINTS {
                        source.kept.push(plain(words));
                    }
                }
                _ => {}
            }
        }
        out
    }
}

impl Source {
    /// The cells it points to, row by row.
    fn found(&self, book: &Book) -> Option<Vec<Cell>> {
        let (sheet, range) = self.place.rsplit_once('!')?;
        let sheet = sheet.trim_matches('\'').replace("''", "'");
        let mut all = book.sheets.iter();
        let sheet = all.position(|s| s.name.eq_ignore_ascii_case(&sheet))?;
        let (from, to) = range.split_once(':').unwrap_or((range, range));
        let (mut from, to) = (formula::place(from, false)?, formula::place(to, true)?);
        if from.0 != to.0 {
            // Labels in groups have a column for each; the last one is the closest.
            from.1 = to.1;
        }
        let page = &book.sheets[sheet];
        let places = (from.0..=to.0).flat_map(|r| (from.1..=to.1).map(move |c| (r, c)));
        let cell = |at| {
            let Some(raw) = page.cells.get(&at) else {
                return (String::new(), None, Style::Plain);
            };
            let number = match book.val(sheet, at, 0) {
                Some(Val::Num(n)) if n.is_finite() => Some(n),
                _ => None,
            };
            let style = match raw {
                Raw::Number(_, style) | Raw::Formula(_, style) => *style,
                Raw::Text(_) => Style::Plain,
            };
            (book.words(sheet, at, raw), number, style)
        };
        let mut cells: Vec<Cell> = places.take(POINTS).map(cell).collect();
        let full = cells.iter().rposition(|c| !c.0.is_empty())? + 1;
        cells.truncate(full);
        Some(cells)
    }

    fn cells(&self, book: &Book) -> Vec<Cell> {
        let kept = |v: &String| (v.clone(), v.trim().parse().ok(), Style::Plain);
        self.found(book)
            .unwrap_or_else(|| self.kept.iter().map(kept).collect())
    }
}

/// A number without what counting in halves adds at its end.
fn round(n: f64) -> f64 {
    (n * 1e6).round() / 1e6
}

/// The settings of a chart; nothing when it has no numbers or is of a kind that is not drawn.
fn settings(chart: &Chart, book: &Book) -> Option<String> {
    let first = chart.sets.first()?.kind;
    let (mut sets, mut labels, mut unit) = (Vec::new(), Vec::new(), None);
    for set in &chart.sets {
        let values = set.values.cells(book);
        if values.iter().all(|v| v.1.is_none()) {
            continue;
        }
        let style = values.iter().find(|v| v.1.is_some()).map(|v| v.2);
        let percent = matches!(style, Some(Style::Percent(_)));
        let own = match style {
            Some(Style::Money(sign, _)) => sign.to_string(),
            Some(Style::Percent(_)) => "%".to_string(),
            _ => String::new(),
        };
        // Two kinds of numbers have no sign in common.
        let same = unit.as_ref().is_none_or(|u| *u == own);
        unit = Some(if same { own } else { String::new() });
        let of = |n: f64| round(if percent { n * 100.0 } else { n });
        let across = set.labels.cells(book);
        let numbers: Vec<Value> = match set.kind {
            "scatter" => {
                let x = |i: usize| across.get(i).and_then(|l| l.1).unwrap_or(i as f64 + 1.0);
                let points = values.iter().enumerate();
                points
                    .filter_map(|(i, v)| Some(json!({"x": round(x(i)), "y": of(v.1?)})))
                    .collect()
            }
            _ => values.iter().map(|v| json!(v.1.map(of))).collect(),
        };
        if labels.is_empty() && set.kind != "scatter" {
            labels = across.into_iter().map(|l| l.0).collect();
            // Without any, the points are counted.
            labels.extend((labels.len()..values.len()).map(|n| (n + 1).to_string()));
        }
        let name = set.name.cells(book).into_iter().next();
        let mut one = json!({"label": name.map(|n| n.0).unwrap_or_default(), "data": numbers});
        if set.kind != first {
            one["type"] = json!(set.kind);
        }
        if set.area {
            one["fill"] = json!(true);
        }
        sets.push(one);
    }
    let title = match (chart.title.trim(), sets.as_slice()) {
        (_, []) => return None,
        ("", [one]) => one["label"].clone(),
        (title, _) => json!(title),
    };
    let mut out = json!({
        "type": first,
        "data": {"labels": labels, "datasets": sets},
        "options": {"plugins": {"title": {"text": title}}},
        "unit": unit.unwrap_or_default(),
    });
    if first == "bar" && chart.lying {
        out["options"]["indexAxis"] = json!("y");
    }
    if chart.stacked {
        out["options"]["scales"] = json!({"x": {"stacked": true}, "y": {"stacked": true}});
    }
    Some(out.to_string())
}

/// The files of a kind that another file of the archive points to, such as "charts", each with
/// the name it goes by there.
fn linked(zip: &Zip, file: &str, kind: &str) -> Vec<(String, String)> {
    let Some((folder, short)) = file.rsplit_once('/') else {
        return Vec::new();
    };
    let links = zip.read(&format!("{folder}/_rels/{short}.rels"));
    let links = links.unwrap_or_default();
    let mark = format!("{kind}/");
    let all = tags(&links).filter_map(|(tag, _)| {
        let (_, name) = value(tag, "Target")?.rsplit_once(&mark)?;
        Some((value(tag, "Id")?.to_string(), format!("xl/{kind}/{name}")))
    });
    all.collect()
}

/// The charts of a drawing from top to bottom; the file has them in any order.
fn placed(zip: &Zip, drawing: &str) -> Vec<String> {
    let files = linked(zip, drawing, "charts");
    let xml = zip.read(drawing).unwrap_or_default();
    let (mut at, mut corner, mut found) = ([0usize; 2], false, Vec::new());
    for (tag, words) in tags(&xml) {
        let (name, closes) = name(tag);
        match name {
            "from" => corner = !closes,
            "row" if corner && !closes => at[0] = words.trim().parse().unwrap_or_default(),
            "col" if corner && !closes => at[1] = words.trim().parse().unwrap_or_default(),
            "chart" => {
                let mut all = files.iter();
                let file = all.find(|(id, _)| value(tag, "r:id") == Some(id));
                found.extend(file.map(|(_, file)| (at, file.clone())));
            }
            _ => {}
        }
    }
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, file)| file).collect()
}

/// The charts on a sheet, by the file of the sheet.
pub fn of(zip: &Zip, book: &Book, file: &str) -> Vec<String> {
    let drawings = linked(zip, file, "drawings").into_iter();
    let charts = drawings.flat_map(|(_, d)| placed(zip, &d));
    charts
        .take(CHARTS)
        .filter_map(|c| settings(&Chart::read(&zip.read(&c)?), book))
        .collect()
}

/// How many the file has.
pub fn count(zip: &Zip) -> usize {
    let chart = |n: &&String| n.starts_with("xl/charts/chart") && n.ends_with(".xml");
    zip.names().iter().filter(chart).count()
}

#[cfg(test)]
mod tests {
    use super::super::super::zip::pack;
    use super::super::super::{CARD, WHOLE};
    use super::super::sheets;
    use super::*;

    const LINK: &str = "<Relationships><Relationship Id=\"r1\" Target=\"";

    const DRAWING: &str = "<xdr:wsDr><xdr:oneCellAnchor><xdr:from><xdr:col>0</xdr:col><xdr:row>6</xdr:row></xdr:from><c:chart xmlns:c=\"c\" r:id=\"r1\"/></xdr:oneCellAnchor></xdr:wsDr>";

    fn drawn(sheet: &str, chart: &str) -> Vec<Value> {
        let (to_drawing, to_chart) = (
            format!("{LINK}../drawings/drawing1.xml\"/></Relationships>"),
            format!("{LINK}/xl/charts/chart1.xml\"/></Relationships>"),
        );
        let book = "<sheets><sheet name=\"By kind\" r:id=\"r1\"/></sheets>";
        let books = format!("{LINK}worksheets/sheet1.xml\"/></Relationships>");
        let z = Zip::read_all(pack(&[
            ("xl/workbook.xml", book),
            ("xl/_rels/workbook.xml.rels", &books),
            ("xl/worksheets/sheet1.xml", sheet),
            ("xl/worksheets/_rels/sheet1.xml.rels", &to_drawing),
            ("xl/drawings/drawing1.xml", DRAWING),
            ("xl/drawings/_rels/drawing1.xml.rels", &to_chart),
            ("xl/charts/chart1.xml", chart),
        ]));
        let z = z.expect("zip");
        assert_eq!(count(&z), 1);
        // The card has no room for one.
        let card = sheets(&z, &CARD).map(|(g, _)| g).unwrap_or_default();
        assert!(card.iter().all(|g| g.charts.is_empty()));
        let (grids, _) = sheets(&z, &WHOLE).expect("sheets");
        let read = |c: &String| serde_json::from_str(c).expect("json");
        grids[0].charts.iter().map(read).collect()
    }

    #[test]
    fn a_chart_takes_its_numbers_from_the_cells() {
        let sheet = "<sheetData><row r=\"1\"><c r=\"A1\" t=\"str\"><v>Kind</v></c><c r=\"B1\" t=\"str\"><v>Cost</v></c></row>\
<row r=\"2\"><c r=\"A2\" t=\"str\"><v>Food &amp; tea</v></c><c r=\"B2\"><v>10</v></c></row><row r=\"3\"><c r=\"A3\" t=\"str\"><v>Rent</v></c><c r=\"B3\"><f>B2*3</f></c></row></sheetData>";
        let chart = "<chartSpace><chart><title><tx><rich><a:p><a:r><a:t>Cost by kind</a:t></a:r></a:p></rich></tx></title><plotArea><barChart><barDir val=\"bar\"/><grouping val=\"clustered\"/>\
<ser><tx><strRef><f>'By kind'!B1</f></strRef></tx><cat><numRef><f>'By kind'!$A$2:$A$9</f></numRef></cat><val><numRef><f>'By kind'!$B$2:$B$9</f></numRef></val></ser></barChart>\
<catAx><title><tx><rich><a:t>Axis</a:t></rich></tx></title></catAx></plotArea></chart></chartSpace>";
        let got = drawn(sheet, chart);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0]["type"], "bar");
        assert_eq!(got[0]["data"]["labels"], json!(["Food & tea", "Rent"]));
        assert_eq!(
            got[0]["data"]["datasets"],
            json!([{"label": "Cost", "data": [10.0, 30.0]}])
        );
        assert_eq!(got[0]["options"]["indexAxis"], "y");
        assert_eq!(
            got[0]["options"]["plugins"]["title"]["text"],
            "Cost by kind"
        );
    }

    #[test]
    fn charts_as_excel_saves_them_are_read() {
        // Their tags have a letter in front, and numbers that were kept.
        let two = "<c:chart><c:plotArea><c:barChart><c:barDir val=\"col\"/><c:grouping val=\"stacked\"/><c:ser><c:tx><c:strRef><c:f>Gone!$B$1</c:f><c:strCache><c:pt idx=\"0\"><c:v>Sales</c:v></c:pt></c:strCache></c:strRef></c:tx>\
<c:cat><c:strRef><c:f>Gone!$A$2:$A$3</c:f><c:strCache><c:pt idx=\"0\"><c:v>Mon</c:v></c:pt><c:pt idx=\"1\"><c:v>Tue</c:v></c:pt></c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>Gone!$B$2:$B$3</c:f><c:numCache><c:pt idx=\"0\"><c:v>3</c:v></c:pt><c:pt idx=\"1\"><c:v>4.5</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser></c:barChart>\
<c:lineChart><c:ser><c:val><c:numRef><c:numCache><c:pt idx=\"0\"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser></c:lineChart></c:plotArea></c:chart>";
        // A sheet with nothing but a chart is shown as well.
        let got = drawn("<sheetData/>", two);
        assert_eq!(got[0]["data"]["labels"], json!(["Mon", "Tue"]));
        assert_eq!(
            got[0]["data"]["datasets"],
            json!([{"label": "Sales", "data": [3.0, 4.5]}, {"label": "", "data": [1.0], "type": "line"}])
        );
        assert_eq!(got[0]["options"]["scales"]["y"]["stacked"], true);
        assert!(got[0]["options"]["indexAxis"].is_null());
        let none = "<sheetData><row r=\"1\"><c r=\"A1\"><v>1</v></c></row></sheetData>";
        assert!(drawn(none, "<c:chart><c:surfaceChart/></c:chart>").is_empty());
    }

    #[test]
    fn charts_come_from_top_to_bottom() {
        let one = |row: u8, id: &str| {
            format!("<a><from><col>0</col><row>{row}</row></from><to><row>1</row></to><chart r:id=\"{id}\"/></a>")
        };
        let drawing = one(30, "a") + &one(2, "b") + &one(4, "gone");
        let links = "<r Id=\"a\" Target=\"../charts/chart1.xml\"/><r Id=\"b\" Target=\"../charts/chart2.xml\"/><r Id=\"gone\" Target=\"../media/image1.png\"/>";
        let z = Zip::read_all(pack(&[
            ("xl/drawings/drawing1.xml", &drawing),
            ("xl/drawings/_rels/drawing1.xml.rels", links),
        ]));
        let got = placed(&z.expect("zip"), "xl/drawings/drawing1.xml");
        assert_eq!(got, ["xl/charts/chart2.xml", "xl/charts/chart1.xml"]);
    }
}
