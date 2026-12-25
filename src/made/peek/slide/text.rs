//! The words of a shape with the sizes, colours and places they have on the slide. What a run
//! does not say itself is said by the shape, its place in the layout, or the master.

use super::paint::Theme;
use super::tree::Node;

/// A point in the units of the file.
const POINT: f64 = 12_700.0;

pub struct Look<'a> {
    pub theme: &'a Theme,
    /// Styles by level, the closest first.
    pub levels: Vec<&'a Node>,
    /// How wide the slide is.
    pub wide: f64,
    /// Said by the style of the shape.
    pub colour: Option<String>,
    pub bold: bool,
    /// The font of headings.
    pub title: bool,
    /// Of the slide.
    pub number: usize,
}

pub fn safe(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    text.replace('>', "&gt;").replace('"', "&quot;")
}

impl Look<'_> {
    /// A length of the file as a share of the slide's width, so that it grows with it.
    pub fn long(&self, units: f64) -> String {
        format!("{:.3}cqw", units / self.wide * 100.0)
    }

    /// Where a level says something, the closest first.
    fn said<'b, T>(&'b self, level: usize, take: impl Fn(&'b Node) -> Option<T>) -> Option<T> {
        let name = format!("lvl{}pPr", level + 1);
        let all = self.levels.iter();
        all.filter_map(|l| l.get(&name).or_else(|| l.get("defPPr")))
            .find_map(take)
    }

    /// The styles of a run as CSS, from what it and its paragraph say.
    fn run(&self, own: [Option<&Node>; 2], level: usize, scale: f64) -> String {
        let from = |take: &dyn Fn(&Node) -> Option<String>| {
            let mut near = own.iter().flatten().copied();
            near.find_map(take)
                .or_else(|| self.said(level, |l| l.get("defRPr").and_then(take)))
        };
        let at = |name: &'static str| from(&move |r| r.at(name).map(str::to_string));
        let size = at("sz").and_then(|s| s.parse::<f64>().ok());
        let size = size.unwrap_or(1800.0) / 100.0 * POINT * scale;
        let mut css = format!("font-size:{}", self.long(size));
        let mut near = own.iter().flatten();
        let said = near.find_map(|r| self.theme.fill(r, None)).flatten();
        let colour = said
            .or_else(|| self.colour.clone())
            .or_else(|| from(&|r| self.theme.fill(r, None).flatten()));
        if let Some(colour) = colour {
            css += &format!(";color:{colour}");
        }
        let on = |v: &str| v == "1" || v == "true";
        if at("b").map_or(self.bold, |v| on(&v)) {
            css += ";font-weight:700";
        }
        if at("i").is_some_and(|v| on(&v)) {
            css += ";font-style:italic";
        }
        if at("u").is_some_and(|v| v != "none") {
            css += ";text-decoration:underline";
        }
        if at("cap").is_some_and(|v| v == "all") {
            css += ";text-transform:uppercase";
        }
        if let Some(gap) = at("spc").and_then(|s| s.parse::<f64>().ok()) {
            css += &format!(";letter-spacing:{}", self.long(gap / 100.0 * POINT));
        }
        let own_font = from(&|r| r.get("latin")?.at("typeface").map(str::to_string));
        css + &format!(";font-family:{}", self.font(own_font.as_deref()))
    }

    fn font(&self, name: Option<&str>) -> String {
        let [head, text] = &self.theme.fonts;
        let name = match name {
            Some("+mj-lt") => head,
            Some("+mn-lt") => text,
            Some(own) => own,
            None if self.title => head,
            None => text,
        };
        let name: String = name
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-'))
            .collect();
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        let kind = if has(&["Consolas", "Courier", "Mono"]) {
            "monospace"
        } else if has(&[
            "Georgia", "Times", "Cambria", "Garamond", "Serif", "Palatino",
        ]) {
            "serif"
        } else {
            "sans-serif"
        };
        match name.is_empty() {
            true => kind.to_string(),
            // A phone answers to "Georgia" with a wider font, so there its double comes first.
            false if cfg!(target_os = "android") => format!("'Aureo {name}','{name}',{kind}"),
            false => format!("'{name}','Aureo {name}',{kind}"),
        }
    }

    /// What stands in front of a paragraph.
    fn mark(&self, own: Option<&Node>, level: usize, count: usize) -> Option<String> {
        let find = |n: &Node| {
            let known = ["buNone", "buChar", "buAutoNum"];
            let kid = n.kids.iter().find(|k| known.contains(&k.name()))?;
            Some(match kid.name() {
                "buChar" => {
                    let sign = kid.at("char").unwrap_or_default();
                    let font = n.get("buFont").and_then(|f| f.at("typeface"));
                    match (font.unwrap_or_default().starts_with("Wingdings"), sign) {
                        (true, "\u{fc}") => "\u{2713}".to_string(),
                        (true, "\u{d8}") => "\u{27a2}".to_string(),
                        (true, _) => "\u{25aa}".to_string(),
                        (false, sign) => safe(&super::super::office::plain(sign)),
                    }
                }
                "buAutoNum" => {
                    let start = kid.number("startAt").map_or(0, |s| s as usize - 1);
                    let n = count + start;
                    match kid.at("type").unwrap_or_default() {
                        t if t.starts_with("alpha") => {
                            let letter = char::from(b'a' + u8::try_from(n % 26).unwrap_or(0));
                            format!("{letter}.")
                        }
                        _ => format!("{}.", n + 1),
                    }
                }
                _ => String::new(),
            })
        };
        let mark = own.and_then(find).or_else(|| self.said(level, find))?;
        (!mark.is_empty()).then_some(mark)
    }

    /// The paragraphs of a box. `scale` is how much its letters were made smaller to fit.
    pub fn paragraphs(&self, body: &Node) -> String {
        let fit = body.get("bodyPr/normAutofit");
        let part = |name: &str| fit.and_then(|f| f.number(name)).map(|n| n / 100_000.0);
        let (scale, less) = (
            part("fontScale").unwrap_or(1.0),
            part("lnSpcReduction").unwrap_or_default(),
        );
        let (mut out, mut counts) = (String::new(), [0usize; 9]);
        for p in body.all("p") {
            let own = p.get("pPr");
            let level = own.and_then(|o| o.number("lvl")).unwrap_or_default();
            let level = (level.max(0.0) as usize).min(8);
            let at = |name: &'static str| {
                let of = move |n: &Node| n.at(name).map(str::to_string);
                own.and_then(of).or_else(|| self.said(level, of))
            };
            let long = |name| at(name).and_then(|v| v.parse::<f64>().ok());
            let (left, first) = (
                long("marL").unwrap_or_default(),
                long("indent").unwrap_or_default(),
            );
            let mut css = match at("algn").as_deref() {
                Some("ctr") => "text-align:center".to_string(),
                Some("r") => "text-align:right".to_string(),
                Some("just") => "text-align:justify".to_string(),
                _ => String::new(),
            };
            for (name, side) in [("lnSpc", 0), ("spcBef", 1), ("spcAft", 2)] {
                let of = |n: &'_ Node| {
                    let kid = n.get(name)?.kids.first()?;
                    Some((kid.name() == "spcPct", kid.number("val")?))
                };
                let Some((share, val)) = own.and_then(of).or_else(|| self.said(level, of)) else {
                    continue;
                };
                css += &match (side, share) {
                    (0, true) => {
                        format!(";line-height:{:.3}", val / 100_000.0 * 1.2 * (1.0 - less))
                    }
                    (0, false) => format!(";line-height:{}", self.long(val / 100.0 * POINT)),
                    (_, true) => format!(
                        ";margin-{}:{:.2}em",
                        ["top", "bottom"][side - 1],
                        val / 100_000.0
                    ),
                    (_, false) => {
                        let long = self.long(val / 100.0 * POINT * scale);
                        format!(";margin-{}:{long}", ["top", "bottom"][side - 1])
                    }
                };
            }
            let all = own.and_then(|o| o.get("defRPr"));
            let runs: Vec<&Node> = p.kids.iter().collect();
            let mut words = String::new();
            for run in &runs {
                match run.name() {
                    "r" | "fld" => {
                        let text = run.get("t").map(|t| t.text.clone()).unwrap_or_default();
                        let text = match run.at("type") {
                            Some("slidenum") => self.number.to_string(),
                            _ => text,
                        };
                        let css = self.run([run.get("rPr"), all], level, scale);
                        words += &format!("<span style=\"{css}\">{}</span>", safe(&text));
                    }
                    "br" => words += "<br>",
                    _ => {}
                }
            }
            let first_run = runs.iter().find_map(|r| r.get("rPr"));
            if words.is_empty() {
                let css = self.run([p.get("endParaRPr"), all], level, scale);
                words = format!("<span style=\"{css}\">&nbsp;</span>");
            } else if let Some(mark) = self.mark(own, level, counts[level]) {
                counts[level] += 1;
                let css = self.run([first_run, all], level, scale);
                let room = self.long(-first.min(0.0));
                words = format!(
                    "<span style=\"display:inline-block;min-width:{room};text-indent:0;{css}\">{mark}</span>{words}"
                );
                counts[level + 1..].fill(0);
            }
            if left != 0.0 || first != 0.0 {
                let (left, first) = (self.long(left), self.long(first));
                css += &format!(";padding-left:{left};text-indent:{first}");
            }
            // The size of the line itself is that of its words, not of the page around it.
            let base = self.run([first_run, all], level, scale);
            let base = base.split(';').next().unwrap_or_default();
            out += &format!("<p style=\"{base};{css}\">{words}</p>");
        }
        out
    }
}

/// What is written around a number, such as "$" or "%", and how many places it has.
pub struct Shape {
    before: String,
    after: String,
    places: usize,
    percent: bool,
}

impl Shape {
    pub fn read(code: &str) -> Self {
        let code = code.split(';').next().unwrap_or_default();
        // A sign in quotes only stands there; the others change the number.
        let percent = code.split('"').step_by(2).any(|p| p.contains('%'));
        let code = code.replace(['"', '\\'], "");
        let digit = |c: char| matches!(c, '0' | '#' | ',' | '.');
        let (Some(from), Some(to)) = (code.find(digit), code.rfind(digit)) else {
            return Self::read("0.##");
        };
        let core = &code[from..=to];
        let own = !core.contains('#') || core.contains('.');
        let places = core.split_once('.').map_or(0, |(_, p)| p.len());
        Self {
            before: code[..from].to_string(),
            after: code[to + 1..].to_string(),
            places: if own { places } else { 0 },
            percent,
        }
    }

    pub fn of(&self, n: f64) -> String {
        let n = if self.percent { n * 100.0 } else { n };
        let mut text = format!("{:.*}", self.places, n.abs());
        if self.places > 0 {
            text = text.trim_end_matches('0').trim_end_matches('.').to_string();
        }
        let whole = text.split('.').next().unwrap_or_default().len();
        for at in (1..whole).rev().filter(|at| (whole - at) % 3 == 0) {
            text.insert(at, ',');
        }
        let sign = if n < 0.0 { "-" } else { "" };
        safe(&format!("{sign}{}{text}{}", self.before, self.after))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_the_file_says() {
        let of = |code: &str, n: f64| Shape::read(code).of(n);
        assert_eq!(of("0.0\"\u{b0}C\"", 2.5), "2.5\u{b0}C");
        assert_eq!(of("$#,##0", 12_345.0), "$12,345");
        assert_eq!(of("0%", 0.42), "42%");
        assert_eq!(of("0.##", -1234.5), "-1,234.5");
        assert_eq!(of("General", 3.0), "3");
        assert_eq!(of("0\"%\"", 42.0), "42%");
    }
}
