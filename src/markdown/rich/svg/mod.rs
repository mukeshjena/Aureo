//! A model's drawing as a picture on the page.
//!
//! The markup never becomes part of the page. It is read into a tree of allowed parts, repaired,
//! put into the colours of both themes and handed over as an image, in which nothing can run or
//! load. The page shows the one that fits its theme.

pub mod bounds;
pub mod letters;
mod paint;
pub mod read;

use base64::Engine;

use super::palette::{light, rgb, Theme};
use bounds::{measure, Measured};
use paint::{each, Painter};
use read::{El, Node};

/// Letters of phones and desktops; an image cannot use the fonts of the page.
pub const FONT: &str = "system-ui,-apple-system,Roboto,'Segoe UI',sans-serif";

/// A picture for both themes.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    /// Addresses for `img`, light and dark.
    pub src: [String; 2],
    pub width: f64,
    pub height: f64,
    /// What it shows, for people who cannot see it.
    pub alt: String,
}

/// An SVG file as an address.
pub fn address(svg: &str) -> String {
    let data = base64::engine::general_purpose::STANDARD.encode(svg);
    format!("data:image/svg+xml;base64,{data}")
}

/// Space kept around what is drawn.
const EDGE: f64 = 4.0;
/// More empty space than this on a side is cut away.
const BLANK: f64 = 28.0;

/// Reads and repairs a drawing. `None` when there is nothing to show.
pub fn drawing(source: &str) -> Option<Drawing> {
    let mut root = read::read(source)?;
    let night = take_ground(&mut root)?;
    plain_words(&mut root);
    let (x, y, w, h) = view(&root)?;
    for gone in ["width", "height", "x", "y", "style"] {
        root.drop_attr(gone);
    }
    root.set("viewBox", format!("{} {} {} {}", r(x), r(y), r(w), r(h)));
    root.set("width", r(w).to_string());
    root.set("height", r(h).to_string());
    if root.get("font-family").is_none() {
        root.set("font-family", FONT);
    }
    let alt = named(&root);
    let src = Theme::BOTH.map(|theme| {
        let mut root = root.clone();
        Painter::new(theme, night, &root).paint(&mut root);
        // Movement the person did not ask for stands still.
        root.kids.insert(
            0,
            Node::El(El {
                name: "style".into(),
                attrs: Vec::new(),
                kids: vec![Node::Text(
                    "@media (prefers-reduced-motion:reduce){*{animation:none!important}}".into(),
                )],
            }),
        );
        root.attrs
            .insert(0, ("xmlns".into(), "http://www.w3.org/2000/svg".into()));
        let mut out = String::new();
        read::write(&root, &mut out);
        address(&out)
    });
    Some(Drawing {
        src,
        width: w,
        height: h,
        alt,
    })
}

fn r(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// The box the drawing says it needs.
fn written(root: &El) -> Option<(f64, f64, f64, f64)> {
    let v = bounds::numbers(root.get("viewBox").unwrap_or_default());
    if let [x, y, w, h] = v[..] {
        if w > 0.0 && h > 0.0 {
            return Some((x, y, w, h));
        }
    }
    let (w, h) = (root.num("width")?, root.num("height")?);
    (w > 0.0 && h > 0.0).then_some((0.0, 0.0, w, h))
}

/// The box that is shown: big enough for what is drawn, without wide empty edges.
fn view(root: &El) -> Option<(f64, f64, f64, f64)> {
    let Measured { bounds: b, sure } = measure(root);
    let Some((x, y, w, h)) = written(root) else {
        if b.is_none() {
            return None;
        }
        let (w, h) = (b.x1 - b.x0 + 2.0 * EDGE, b.y1 - b.y0 + 2.0 * EDGE);
        return (w <= 20_000.0 && h <= 20_000.0).then_some((b.x0 - EDGE, b.y0 - EDGE, w, h));
    };
    if b.is_none() {
        return Some((x, y, w, h));
    }
    let side = |from: f64, to: f64, size: f64, inwards: f64| {
        let out = inwards * (from - to);
        if out > 1.0 && out < size * 0.6 {
            // Something reaches over the edge.
            to - inwards * EDGE
        } else if sure && -out > BLANK {
            to - inwards * BLANK / 2.0
        } else {
            from
        }
    };
    let (x0, y0) = (side(x, b.x0, w, 1.0), side(y, b.y0, h, 1.0));
    let x1 = side(x + w, b.x1, w, -1.0);
    let y1 = side(y + h, b.y1, h, -1.0);
    Some((x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0)))
}

/// Takes a painted background away, since drawings stand on the page itself. Says whether it was
/// a dark one, and `None` when nothing else was drawn.
fn take_ground(root: &mut El) -> Option<bool> {
    let mut dark = None;
    let mut see = |color: &str| {
        if let Some((r, g, b, a)) = rgb(color) {
            if a > 0.5 {
                dark = Some(light((r, g, b)) < 0.35);
            }
        }
    };
    for rule in root.get("style").unwrap_or_default().split(';') {
        if let Some((name, value)) = rule.split_once(':') {
            if name.trim().starts_with("background") {
                see(value);
            }
        }
    }
    let view = written(root);
    let covers = |e: &El| {
        let full = |a: &str, all: Option<f64>| {
            e.get(a) == Some("100%")
                || matches!((e.num(a), all), (Some(n), Some(all)) if n >= all * 0.98)
        };
        e.name == "rect"
            && e.get("class").is_none()
            && e.get("stroke").is_none_or(|s| s == "none")
            && e.num("fill-opacity").is_none_or(|o| o > 0.6)
            && full("width", view.map(|v| v.2))
            && full("height", view.map(|v| v.3))
    };
    let first = root
        .kids
        .iter()
        .position(|k| matches!(k, Node::El(e) if !matches!(e.name.as_str(), "defs" | "style" | "title" | "desc")));
    if let Some(at) = first {
        let ground = matches!(&root.kids[at], Node::El(e) if covers(e));
        if ground {
            if let Node::El(e) = root.kids.remove(at) {
                see(e.get("fill").unwrap_or_default());
            }
        }
    }
    root.els()
        .any(|e| !matches!(e.name.as_str(), "defs" | "style" | "title" | "desc"))
        .then_some(dark.unwrap_or(false))
}

/// Pieces of a page inside a drawing become plain words in their place.
fn plain_words(el: &mut El) {
    for k in &mut el.kids {
        let Node::El(e) = k else { continue };
        if e.name != "foreignObject" {
            plain_words(e);
            continue;
        }
        let said = e.words().split_whitespace().collect::<Vec<_>>().join(" ");
        let n = |a: &str| e.num(a).unwrap_or(0.0);
        let (x, y, w, h) = (n("x"), n("y"), n("width").max(40.0), n("height"));
        let lines = wrap(&said, w, 12.0, false, 6);
        let top = y + h / 2.0 - (lines.len() as f64 - 1.0) * 7.5 + 4.0;
        let mut text = El {
            name: "text".into(),
            ..El::default()
        };
        text.set("text-anchor", "middle");
        text.set("font-size", "12");
        for (i, l) in lines.into_iter().enumerate() {
            let mut line = El {
                name: "tspan".into(),
                kids: vec![Node::Text(l)],
                ..El::default()
            };
            line.set("x", r(x + w / 2.0).to_string());
            line.set("y", r(top + i as f64 * 15.0).to_string());
            text.kids.push(Node::El(line));
        }
        *e = text;
    }
}

/// Words in lines no wider than `room`, at most `most` of them.
pub fn wrap(text: &str, room: f64, size: f64, bold: bool, most: usize) -> Vec<String> {
    let wide = |s: &str| bounds::width(s, size, bold);
    let mut lines: Vec<String> = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("there is always one line");
        if !line.is_empty() && wide(line) + wide(" ") + wide(word) <= room + 0.5 {
            line.push(' ');
            line.push_str(word);
            continue;
        }
        if !line.is_empty() {
            lines.push(String::new());
        }
        // A word longer than a line is broken where the line is full.
        for c in word.chars() {
            let line = lines.last_mut().expect("there is always one line");
            if !line.is_empty() && wide(line) + wide(c.encode_utf8(&mut [0; 4])) > room + 0.5 {
                lines.push(String::new());
            }
            if let Some(line) = lines.last_mut() {
                line.push(c);
            }
        }
    }
    if lines.len() > most {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            last.push('\u{2026}');
        }
    }
    lines
}

/// The name a drawing gives itself, or the first words in it.
fn named(root: &El) -> String {
    let own = root
        .els()
        .find(|e| e.name == "title")
        .map(El::words)
        .or_else(|| root.get("aria-label").map(str::to_string))
        .filter(|t| !t.trim().is_empty());
    let said = own.unwrap_or_else(|| {
        let mut all = Vec::new();
        each(root, &mut |e| {
            if e.name == "text" {
                all.push(e.words().split_whitespace().collect::<Vec<_>>().join(" "));
            }
        });
        all.join(", ")
    });
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    if said.chars().count() > 300 {
        return said.chars().take(299).chain(['\u{2026}']).collect();
    }
    said
}

/// The title or label of a drawing, when it has one.
pub fn title(source: &str) -> Option<String> {
    let root = read::read(source)?;
    let own = root.els().find(|e| e.name == "title").map(El::words);
    own.or_else(|| root.get("aria-label").map(str::to_string))
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(d: &Drawing, theme: usize) -> String {
        let data = d.src[theme].split_once("base64,").expect("data").1;
        let bytes = base64::engine::general_purpose::STANDARD.decode(data);
        String::from_utf8(bytes.expect("base64")).expect("text")
    }

    #[test]
    fn a_drawing_becomes_two_safe_pictures() {
        let d = drawing(
            "<svg viewBox=\"0 0 340 60\"><title>Order flow</title><rect x=\"4\" y=\"4\" width=\"330\" height=\"50\" class=\"teal\"/>\
<script>x()</script></svg>",
        )
        .expect("drawing");
        assert_eq!(
            (d.width, d.height, d.alt.as_str()),
            (340.0, 60.0, "Order flow")
        );
        assert!(d.src[0] != d.src[1]);
        let light = file(&d, 0);
        assert!(light.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(!light.contains("script") && light.contains("#e1f5ee"));
        assert!(file(&d, 1).contains("#085041"));
    }

    #[test]
    fn a_missing_or_wrong_box_is_found_again() {
        let shape = "<rect x=\"10\" y=\"10\" width=\"100\" height=\"40\"/>";
        let d = drawing(&format!("<svg>{shape}</svg>")).expect("drawing");
        assert_eq!((d.width, d.height), (108.0, 48.0));
        let sized = drawing(&format!("<svg width=\"120\" height=\"60px\">{shape}</svg>"));
        assert_eq!(sized.expect("drawing").width, 120.0);
        // Too small, then much too large.
        let cut = drawing(&format!("<svg viewBox=\"0 0 90 60\">{shape}</svg>")).expect("drawing");
        assert_eq!(cut.width, 114.0);
        let wide = drawing(&format!("<svg viewBox=\"0 0 680 60\">{shape}</svg>")).expect("drawing");
        assert_eq!(wide.width, 124.0);
    }

    #[test]
    fn a_painted_background_is_taken_away() {
        let svg = |c: &str| {
            format!(
                "<svg viewBox=\"0 0 90 40\"><rect width=\"100%\" height=\"100%\" fill=\"{c}\"/>\
<text x=\"9\" y=\"20\" fill=\"#eeeeee\">word</text></svg>"
            )
        };
        let night = drawing(&svg("#0f172a")).expect("drawing");
        assert!(!file(&night, 0).contains("<rect"));
        // Light words were meant for a dark page, so the light one gets dark words.
        assert!(!file(&night, 0).contains("#eeeeee") && file(&night, 1).contains("#eeeeee"));
        assert!(
            drawing("<svg><rect width=\"100%\" height=\"100%\" fill=\"#fff\"/></svg>").is_none()
        );
    }

    #[test]
    fn page_parts_in_a_drawing_become_words() {
        let d = drawing(
            "<svg viewBox=\"0 0 100 40\"><foreignObject x=\"0\" y=\"0\" width=\"100\" height=\"40\">\
<div xmlns=\"http://www.w3.org/1999/xhtml\">Hello <b>there</b></div></foreignObject></svg>",
        )
        .expect("drawing");
        assert!(file(&d, 0).contains(">Hello there</tspan>"));
    }

    #[test]
    fn words_are_wrapped() {
        assert_eq!(wrap("one two three", 52.0, 12.0, false, 3).len(), 2);
        assert_eq!(
            wrap("one two three four five", 30.0, 12.0, false, 2)[1],
            "two\u{2026}"
        );
        assert!(wrap("Donaudampfschifffahrt", 40.0, 12.0, false, 9).len() > 2);
    }
}
