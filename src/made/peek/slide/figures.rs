//! Tables and charts on a slide; a chart is drawn from the numbers that are kept in it.

use std::fmt::Write;

use super::paint::{tint, Theme};
use super::shape::Scene;
use super::text::{safe, Look, Shape};
use super::tree::Node;

/// The style tables have unless another is chosen: a coloured head and bands.
const BANDS: &str = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}";

/// Points of a line that are drawn.
const POINTS: usize = 200;
/// The drawing is this wide; its height follows the place it has.
const WIDE: f64 = 1000.0;

struct Set {
    name: String,
    values: Vec<f64>,
    colour: String,
    /// Colours of single points.
    own: Vec<(usize, String)>,
}

fn kept(node: Option<&Node>) -> Vec<String> {
    let Some(all) = node.and_then(|n| n.deep("strCache").or_else(|| n.deep("numCache"))) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for one in all.all("pt") {
        let at = one.number("idx").unwrap_or_default().max(0.0) as usize;
        if at < POINTS {
            out.resize(out.len().max(at + 1), String::new());
            out[at] = one.get("v").map(|v| v.text.clone()).unwrap_or_default();
        }
    }
    out
}

/// A round number at or above the highest value, for the end of the axis.
fn top(most: f64) -> f64 {
    if most <= 0.0 {
        return 1.0;
    }
    let size = 10f64.powf(most.log10().floor());
    let steps = [1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0];
    let step = steps.iter().find(|s| *s * size >= most * 0.999);
    step.unwrap_or(&10.0) * size
}

/// Into how many parts an axis that ends there is divided, so that all have round numbers.
fn parts(end: f64) -> i32 {
    let first = end / 10f64.powf(end.log10().floor());
    match (first * 10.0).round() as i32 {
        15 | 30 | 60 => 3,
        10 | 25 | 50 | 100 => 5,
        _ => 4,
    }
}

fn short(text: &str, most: usize) -> String {
    let mut cut: String = text.chars().take(most).collect();
    if cut.len() < text.len() {
        cut.pop();
        cut.push('\u{2026}');
    }
    safe(&cut)
}

/// The chart as a picture, `ratio` being its height by its width.
pub fn draw(file: &Node, theme: &Theme, ratio: f64) -> Option<String> {
    let area = file.deep("plotArea")?;
    let plot = area.kids.iter().find(|k| k.name().ends_with("Chart"))?;
    let mut labels = Vec::new();
    let mut sets = Vec::new();
    let named = |n: usize| {
        let rgb = theme.named(&format!("accent{}", n % 6 + 1));
        let [r, g, b] = rgb.unwrap_or([70.0, 110.0, 180.0]);
        format!("rgb({r},{g},{b})")
    };
    for (n, ser) in plot.all("ser").enumerate() {
        let paint = |node: &Node| {
            let own = node.get("spPr")?;
            let line = own.get("ln").and_then(|l| theme.fill(l, None)).flatten();
            theme.fill(own, None).flatten().or(line)
        };
        let values = kept(ser.get("val").or_else(|| ser.get("yVal")));
        let own = ser.all("dPt").filter_map(|p| {
            let at = p.get("idx")?.number("val")?;
            Some((at.max(0.0) as usize, paint(p)?))
        });
        sets.push(Set {
            name: kept(ser.get("tx")).into_iter().next().unwrap_or_default(),
            values: values.iter().map(|v| v.parse().unwrap_or(0.0)).collect(),
            colour: paint(ser).unwrap_or_else(|| named(n)),
            own: own.collect(),
        });
        if labels.is_empty() {
            labels = kept(ser.get("cat").or_else(|| ser.get("xVal")));
        }
    }
    let count = sets
        .iter()
        .map(|s| s.values.len())
        .max()
        .filter(|c| *c > 0)?;
    labels.resize(count, String::new());
    let code = plot
        .deep("dLbls")
        .and_then(|l| l.get("numFmt")?.at("formatCode"))
        .or_else(|| plot.deep("formatCode").map(|f| f.text.as_str()));
    let code = code.filter(|c| *c != "General").unwrap_or("0.##");
    let shape = Shape::read(&super::super::office::plain(code));
    // The words are as the chart says, else as text on the slide is.
    let said = file
        .get("chartSpace/txPr")
        .and_then(|t| t.deep("solidFill"));
    let ink = said.and_then(|s| theme.colour(s, None)).unwrap_or_else(|| {
        let [r, g, b] = theme.named("tx1").unwrap_or([28.0, 33.0, 40.0]);
        format!("rgb({r},{g},{b})")
    });
    let ink = ink.as_str();
    let numbers = plot.deep("showVal").and_then(|v| v.is_on("val")) == Some(true);
    let high = (WIDE * ratio).clamp(200.0, 3000.0);
    let lying = plot.get("barDir").and_then(|d| d.at("val")) == Some("bar");
    let stacked = plot.get("grouping").and_then(|g| g.at("val"));
    let stacked = stacked.is_some_and(|g| g.contains("tacked"));
    let round = plot.name().starts_with("pie") || plot.name().starts_with("doughnut");
    let mut out = String::new();
    // The names of the lines or bars above the drawing, when there are several.
    let mut above = 20.0;
    let several: Vec<(String, String)> = if round {
        let own = |n: usize| {
            let said = sets[0].own.iter().find(|(at, _)| *at == n);
            said.map_or_else(|| named(n), |(_, c)| c.clone())
        };
        let all = labels.iter().enumerate();
        all.map(|(n, l)| (l.clone(), own(n))).collect()
    } else if sets.len() > 1 {
        let all = sets.iter();
        all.map(|s| (s.name.clone(), s.colour.clone())).collect()
    } else {
        Vec::new()
    };
    if round {
        return pie(
            &sets[0],
            &several,
            &shape,
            high,
            plot.name() != "pieChart",
            ink,
        );
    }
    if !several.is_empty() {
        let mut x = 10.0;
        for (name, colour) in several.iter().take(6) {
            let name = short(name, 22);
            out += &format!("<rect x=\"{x}\" y=\"14\" width=\"22\" height=\"22\" rx=\"5\" fill=\"{colour}\"/><text x=\"{}\" y=\"34\">{name}</text>", x + 32.0);
            x += 62.0 + name.chars().count() as f64 * 14.0;
        }
        above = 66.0;
    }
    let total = |n: usize| -> f64 { sets.iter().filter_map(|s| s.values.get(n)).sum() };
    let all = || sets.iter().flat_map(|s| s.values.iter().copied());
    let most = match stacked {
        true => (0..count).map(total).fold(0.0, f64::max),
        false => all().fold(0.0, f64::max),
    };
    let end = top(most);
    let least = all().fold(0.0, f64::min);
    let least = if least < 0.0 { -top(-least) } else { 0.0 };
    let bars = plot.name().starts_with("bar");
    let groups = if stacked { 1.0 } else { sets.len() as f64 };
    if lying && bars {
        let widest = labels.iter().map(|l| l.chars().count()).max();
        let left = (widest.unwrap_or(0).min(24) as f64 * 14.0 + 24.0).min(WIDE * 0.42);
        let (room, step) = (WIDE - left - 110.0, (high - above - 10.0) / count as f64);
        let x = |v: f64| left + (v - least) / (end - least) * room;
        for (n, label) in labels.iter().enumerate() {
            // The first one stands at the bottom, as in the file.
            let y = above + step * (count - 1 - n) as f64;
            out += &format!(
                "<text x=\"{}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
                left - 14.0,
                y + step / 2.0 + 9.0,
                short(label, 24)
            );
            let (thick, mut from) = ((step * 0.68).min(110.0) / groups, 0.0);
            for (s, set) in sets.iter().enumerate() {
                let v = set.values.get(n).copied().unwrap_or(0.0);
                let line = if stacked {
                    0.0
                } else {
                    groups - 1.0 - s as f64
                };
                let up = y + (step - thick * groups) / 2.0 + thick * line;
                let (a, b) = if stacked { (from, from + v) } else { (0.0, v) };
                from = b;
                let colour = set.colour_of(n);
                out += &format!("<rect x=\"{:.1}\" y=\"{up:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"4\" fill=\"{colour}\"/>", x(a.min(b)), (x(b) - x(a)).abs(), thick * 0.94);
                if !stacked {
                    out += &format!(
                        "<text class=\"n\" x=\"{:.1}\" y=\"{:.1}\">{}</text>",
                        x(b.max(0.0)) + 12.0,
                        up + thick / 2.0 + 8.0,
                        shape.of(v)
                    );
                } else if numbers && (x(b) - x(a)).abs() > 50.0 {
                    let mid = f64::midpoint(x(a), x(b));
                    out += &format!("<text class=\"n on\" x=\"{mid:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>", up + thick / 2.0 + 8.0, shape.of(v));
                }
            }
        }
    } else {
        let (left, below) = (if bars && sets.len() == 1 { 10.0 } else { 90.0 }, 48.0);
        let (room, tall) = (WIDE - left - 20.0, high - above - below - 30.0);
        let step = room / count as f64;
        let y = |v: f64| above + 30.0 + (end - v) / (end - least) * tall;
        if left > 50.0 {
            let step = end / f64::from(parts(end));
            for part in (least / step).ceil() as i32..=parts(end) {
                let v = step * f64::from(part);
                out += &format!("<path d=\"M{left} {0:.1}H{1}\" stroke=\"#8a919b\" stroke-opacity=\".25\"/><text x=\"{2}\" y=\"{3:.1}\" text-anchor=\"end\">{4}</text>", y(v), WIDE - 20.0, left - 12.0, y(v) + 8.0, shape.of(v));
            }
        }
        let every = (count as f64 / 12.0).ceil().max(1.0) as usize;
        let letters = (step * every as f64 / 12.5).max(3.0) as usize;
        for (n, label) in labels.iter().enumerate().step_by(every) {
            let x = left + step * (n as f64 + 0.5);
            out += &format!(
                "<text x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>",
                high - 14.0,
                short(label, letters)
            );
        }
        let mut from = vec![0.0; count];
        for (s, set) in sets.iter().enumerate() {
            let mut line = String::new();
            for (n, v) in set.values.iter().copied().enumerate() {
                let mid = left + step * (n as f64 + 0.5);
                let (a, b) = if stacked {
                    (from[n], from[n] + v)
                } else {
                    (0.0, v)
                };
                from[n] = b;
                if !bars {
                    line += &format!("{}{mid:.1} {:.1}", if n == 0 { "M" } else { "L" }, y(b));
                    continue;
                }
                let thick = (step * 0.66).min(150.0) / groups;
                let at = mid - thick * groups / 2.0 + if stacked { 0.0 } else { thick * s as f64 };
                let colour = set.colour_of(n);
                out += &format!("<rect x=\"{at:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"4\" fill=\"{colour}\"/>", y(a.max(b)), thick * 0.94, (y(a) - y(b)).abs());
                let few = sets.len() == 1 && count <= 14 || numbers && count * sets.len() <= 14;
                if few && !stacked {
                    let mid = at + thick * 0.47;
                    out += &format!("<text class=\"n\" x=\"{mid:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>", y(b.max(0.0)) - 12.0, shape.of(v));
                } else if stacked && numbers && (y(a) - y(b)).abs() > 40.0 {
                    let up = f64::midpoint(y(a), y(b)) + 8.0;
                    out += &format!("<text class=\"n on\" x=\"{mid:.1}\" y=\"{up:.1}\" text-anchor=\"middle\">{}</text>", shape.of(v));
                }
            }
            if !bars {
                let colour = &set.colour;
                out += &format!("<path d=\"{line}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"6\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>");
            }
        }
    }
    Some(framed(&out, high, ink))
}

fn framed(inside: &str, high: f64, ink: &str) -> String {
    format!("<svg style=\"color:{ink}\" viewBox=\"0 0 {WIDE} {high:.0}\" width=\"100%\" height=\"100%\">{inside}</svg>")
}

impl Set {
    fn colour_of(&self, n: usize) -> &str {
        let own = self.own.iter().find(|(at, _)| *at == n);
        own.map_or(&self.colour, |(_, c)| c)
    }
}

fn pie(
    set: &Set,
    names: &[(String, String)],
    shape: &Shape,
    high: f64,
    ring: bool,
    ink: &str,
) -> Option<String> {
    let all: f64 = set.values.iter().map(|v| v.max(0.0)).sum();
    if all <= 0.0 {
        return None;
    }
    let r = (high / 2.0 - 16.0).min(WIDE * 0.27);
    let (x, y, mut at, mut out) = (r + 20.0, high / 2.0, 0.0, String::new());
    // One share as a thick line around the middle; a whole circle works that way too.
    let (mid, thick) = if ring {
        (r * 0.8, r * 0.4)
    } else {
        (r / 2.0, r)
    };
    let round = std::f64::consts::TAU * mid;
    for (v, (_, colour)) in set.values.iter().zip(names) {
        let part = v.max(0.0) / all;
        out += &format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{mid:.1}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{thick:.1}\" stroke-dasharray=\"{:.2} {round:.2}\" stroke-dashoffset=\"{:.2}\" transform=\"rotate(-90 {x:.1} {y:.1})\"/>", part * round, -at * round);
        at += part;
    }
    let step = (high / names.len() as f64).min(64.0);
    let from = y - step * names.len() as f64 / 2.0;
    for (n, (name, colour)) in names.iter().enumerate() {
        let (left, up) = (2.0 * r + 70.0, from + step * (n as f64 + 0.5));
        let value = shape.of(set.values.get(n).copied().unwrap_or(0.0));
        out += &format!("<rect x=\"{left:.1}\" y=\"{:.1}\" width=\"22\" height=\"22\" rx=\"5\" fill=\"{colour}\"/><text x=\"{:.1}\" y=\"{:.1}\">{} <tspan class=\"n\">{value}</tspan></text>", up - 14.0, left + 34.0, up + 6.0, short(name, 20));
    }
    Some(framed(&out, high, ink))
}

impl Scene<'_> {
    pub fn table(&self, table: &Node, out: &mut String) {
        let about = table.get("tblPr");
        let bands = about
            .and_then(|a| a.get("tableStyleId"))
            .is_some_and(|s| s.text == BANDS);
        let on = |name| about.and_then(|a| a.is_on(name)) == Some(true);
        let rgb = |name: &str, share: f64| {
            let own = self.theme.named(name).unwrap_or([80.0, 90.0, 110.0]);
            let [r, g, b] = tint(own, share);
            format!("rgb({r:.0},{g:.0},{b:.0})")
        };
        out.push_str("<table><colgroup>");
        let columns = || {
            table
                .get("tblGrid")
                .into_iter()
                .flat_map(|g| g.all("gridCol"))
        };
        for column in columns() {
            let wide = self.long(column.number("w").unwrap_or_default());
            let _ = write!(out, "<col style=\"width:{wide}\">");
        }
        out.push_str("</colgroup>");
        for (n, row) in table.all("tr").enumerate() {
            let high = self.long(row.number("h").unwrap_or_default());
            let _ = write!(out, "<tr style=\"height:{high}\">");
            let head = n == 0 && on("firstRow");
            for cell in row.all("tc") {
                if cell.is_on("hMerge") == Some(true) || cell.is_on("vMerge") == Some(true) {
                    continue;
                }
                let about = cell.get("tcPr");
                let own = about.and_then(|a| self.theme.fill(a, None));
                let fill = own.unwrap_or_else(|| match (bands, head) {
                    (true, true) => Some(rgb("accent1", 1.0)),
                    (true, false) if on("bandRow") => {
                        let odd = (n + usize::from(!on("firstRow"))) % 2 == 1;
                        Some(rgb("accent1", if odd { 0.4 } else { 0.2 }))
                    }
                    _ => None,
                });
                let edge =
                    |name, usual| self.long(about.and_then(|a| a.number(name)).unwrap_or(usual));
                let mut css = format!(
                    "padding:{} {} {} {}",
                    edge("marT", 45_720.0),
                    edge("marR", 91_440.0),
                    edge("marB", 45_720.0),
                    edge("marL", 91_440.0)
                );
                match about.and_then(|a| a.at("anchor")) {
                    Some("ctr") => css += ";vertical-align:middle",
                    Some("b") => css += ";vertical-align:bottom",
                    _ => {}
                }
                if let Some(fill) = fill {
                    let _ = write!(css, ";background:{fill}");
                }
                for (name, side) in [
                    ("lnB", "bottom"),
                    ("lnT", "top"),
                    ("lnL", "left"),
                    ("lnR", "right"),
                ] {
                    let line = about.and_then(|a| a.get(name));
                    if let Some(Some(colour)) = line.and_then(|l| self.theme.fill(l, None)) {
                        let thick = line.and_then(|l| l.number("w")).unwrap_or(12_700.0);
                        let _ = write!(
                            css,
                            ";border-{side}:max(1px,{}) solid {colour}",
                            self.long(thick)
                        );
                    } else if bands {
                        let _ = write!(css, ";border-{side}:1px solid #fff");
                    }
                }
                let span = |name, attr| {
                    let n = cell.number(name).filter(|n| *n > 1.0)?;
                    Some(format!(" {attr}=\"{n}\""))
                };
                let spans = [span("gridSpan", "colspan"), span("rowSpan", "rowspan")];
                let spans: String = spans.into_iter().flatten().collect();
                let look = Look {
                    theme: self.theme,
                    levels: vec![self.usual],
                    wide: self.wide,
                    colour: (bands && head).then(|| rgb("bg1", 1.0)),
                    bold: bands && head,
                    title: false,
                    number: self.number,
                };
                let words = cell.get("txBody").map(|b| look.paragraphs(b));
                let words = words.unwrap_or_default();
                let _ = write!(out, "<td{spans} style=\"{css}\">{words}</td>");
            }
            out.push_str("</tr>");
        }
        out.push_str("</table>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_axis_has_round_numbers() {
        assert_eq!([10.0, 50.0, 0.8, 60.0].map(parts), [5, 5, 4, 3]);
        assert!((top(7.0) - 8.0).abs() < 1e-9 && (top(41.0) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn every_kind_is_drawn() {
        let points = |tag: &str, all: &[&str]| {
            let pts = all.iter().enumerate();
            let pts = pts.map(|(n, v)| format!("<c:pt idx=\"{n}\"><c:v>{v}</c:v></c:pt>"));
            format!("<c:{tag}>{}</c:{tag}>", pts.collect::<String>())
        };
        let ser = format!(
            "<c:ser><c:tx>{}</c:tx><c:cat>{}</c:cat><c:val>{}</c:val></c:ser>",
            points("strCache", &["Trees"]),
            points("strCache", &["A & b", "C"]),
            points("numCache", &["2", "6"]),
        );
        for (kind, more, want) in [
            ("barChart", "<c:barDir val=\"bar\"/>", "<rect"),
            ("barChart", "<c:barDir val=\"col\"/>", "<rect"),
            ("lineChart", "", "<path"),
            ("pieChart", "", "<circle"),
            ("doughnutChart", "", "<circle"),
        ] {
            let xml = format!(
                "<c:chart><c:plotArea><c:{kind}>{more}{ser}{ser}</c:{kind}></c:plotArea></c:chart>"
            );
            let svg = draw(&Node::read(&xml), &Theme::default(), 0.6).expect(kind);
            assert!(svg.contains(want) && !svg.contains("NaN"), "{kind}: {svg}");
        }
        assert!(draw(&Node::read("<c:chart/>"), &Theme::default(), 0.6).is_none());
    }
}
