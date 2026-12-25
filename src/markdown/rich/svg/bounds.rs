//! How much room words and drawings take. The app cannot measure letters here, so widths are
//! estimates for the plain fonts of phones and desktops, rather too wide than too narrow.

use super::read::El;

/// The width of one line of words.
pub fn width(text: &str, size: f64, bold: bool) -> f64 {
    let em: f64 = text
        .chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.27,
            'f' | 't' | 'r' | 'I' | '(' | ')' | '[' | ']' | '/' | '-' | ' ' => 0.35,
            'm' | 'w' | 'M' | 'W' | '@' | '%' => 0.88,
            '\u{200b}'..='\u{200f}' | '\u{300}'..='\u{36f}' => 0.0,
            c if c.is_ascii_uppercase() => 0.67,
            c if c.is_ascii() => 0.555,
            // Chinese, Japanese, Korean and pictures are as wide as they are high.
            '\u{1100}'..='\u{11ff}' | '\u{2e80}'..='\u{ffdc}' | '\u{1f000}'..='\u{1ffff}' => 1.0,
            _ => 0.62,
        })
        .sum();
    em * size * if bold { 1.06 } else { 1.0 }
}

/// A rectangle that grows around what is put into it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Bounds {
    pub const NONE: Self = Self {
        x0: f64::INFINITY,
        y0: f64::INFINITY,
        x1: f64::NEG_INFINITY,
        y1: f64::NEG_INFINITY,
    };

    pub fn add(&mut self, x: f64, y: f64) {
        self.x0 = self.x0.min(x);
        self.y0 = self.y0.min(y);
        self.x1 = self.x1.max(x);
        self.y1 = self.y1.max(y);
    }

    pub fn add_box(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.add(x, y);
        self.add(x + w, y + h);
    }

    pub fn is_none(&self) -> bool {
        self.x0 > self.x1
    }
}

/// What a drawing covers, and whether that is known for all its parts.
pub struct Measured {
    pub bounds: Bounds,
    pub sure: bool,
}

pub fn measure(root: &El) -> Measured {
    let mut m = Measured {
        bounds: Bounds::NONE,
        sure: true,
    };
    for e in root.els() {
        part(e, (0.0, 0.0), 16.0, "start", &mut m);
    }
    m
}

/// `translate(3 4)` as numbers; other movements are not followed.
fn moved(el: &El) -> Option<(f64, f64)> {
    let Some(t) = el.get("transform") else {
        return Some((0.0, 0.0));
    };
    let inner = t.trim().strip_prefix("translate(")?.strip_suffix(')')?;
    let mut n = numbers(inner).into_iter();
    Some((n.next()?, n.next().unwrap_or(0.0)))
}

fn part(el: &El, at: (f64, f64), size: f64, anchor: &str, m: &mut Measured) {
    let Some((dx, dy)) = moved(el) else {
        m.sure = false;
        return;
    };
    let (ox, oy) = (at.0 + dx, at.1 + dy);
    let n = |a: &str| el.num(a).unwrap_or(0.0);
    let size = el.num("font-size").unwrap_or(size);
    let anchor = el.get("text-anchor").unwrap_or(anchor);
    match el.name.as_str() {
        "g" | "a" => {
            for e in el.els() {
                part(e, (ox, oy), size, anchor, m);
            }
        }
        "rect" | "image" | "foreignObject" => {
            // A width in percent depends on the page and says nothing.
            if let (Some(w), Some(h)) = (el.num("width"), el.num("height")) {
                m.bounds.add_box(ox + n("x"), oy + n("y"), w, h);
            }
        }
        "circle" | "ellipse" => {
            let r = n("r");
            let (rx, ry) = (r.max(n("rx")), r.max(n("ry")));
            let (x, y) = (ox + n("cx") - rx, oy + n("cy") - ry);
            m.bounds.add_box(x, y, rx * 2.0, ry * 2.0);
        }
        "line" => {
            m.bounds.add(ox + n("x1"), oy + n("y1"));
            m.bounds.add(ox + n("x2"), oy + n("y2"));
        }
        "polyline" | "polygon" => {
            for p in numbers(el.get("points").unwrap_or_default())
                .as_chunks::<2>()
                .0
            {
                m.bounds.add(ox + p[0], oy + p[1]);
            }
        }
        "path" => {
            for (x, y) in path(el.get("d").unwrap_or_default()) {
                m.bounds.add(ox + x, oy + y);
            }
        }
        "text" => words(el, (ox, oy), size, anchor, m),
        "style" => m.sure = false,
        "defs" | "title" | "desc" | "marker" | "symbol" => {}
        _ => m.sure = false,
    }
}

fn words(el: &El, at: (f64, f64), size: f64, anchor: &str, m: &mut Measured) {
    let lines: Vec<&El> = el
        .els()
        .filter(|e| e.num("x").is_some() || e.num("y").is_some())
        .collect();
    let mut line = |e: &El, x: f64, y: f64| {
        let w = width(e.words().trim(), e.num("font-size").unwrap_or(size), false);
        let left = match e.get("text-anchor").unwrap_or(anchor) {
            "middle" => x - w / 2.0,
            "end" => x - w,
            _ => x,
        };
        m.bounds
            .add_box(at.0 + left, at.1 + y - size * 0.8, w, size * 1.05);
    };
    let (x, y) = (el.num("x").unwrap_or(0.0), el.num("y").unwrap_or(0.0));
    if lines.is_empty() {
        line(el, x, y);
        return;
    }
    let mut below = y;
    for e in lines {
        let step = e.get("dy").map_or(0.0, |d| match d.strip_suffix("em") {
            Some(em) => em.parse::<f64>().unwrap_or(0.0) * size,
            None => d.parse().unwrap_or(0.0),
        });
        below = e.num("y").unwrap_or(below) + step;
        line(e, e.num("x").unwrap_or(x), below);
    }
}

/// All numbers in a text, however they are written together.
pub fn numbers(text: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut now = String::new();
    let mut end = |now: &mut String| {
        if let Ok(n) = now.parse::<f64>() {
            out.push(n);
        }
        now.clear();
    };
    for c in text.chars() {
        match c {
            '0'..='9' | 'e' | 'E' if c.is_ascii_digit() || !now.is_empty() => now.push(c),
            '.' if !now.contains('.') => now.push(c),
            '.' => {
                end(&mut now);
                now.push(c);
            }
            '-' | '+' if now.ends_with(['e', 'E']) => now.push(c),
            '-' | '+' => {
                end(&mut now);
                now.push(c);
            }
            _ => end(&mut now),
        }
    }
    end(&mut now);
    out
}

/// The points a path goes through or is pulled towards.
fn path(d: &str) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let (mut x, mut y) = (0.0_f64, 0.0_f64);
    let mut from = (0.0, 0.0);
    let is_step = |c: char| "MmLlHhVvCcSsQqTtAaZz".contains(c);
    let mut rest = d;
    while let Some(at) = rest.find(is_step) {
        let step = rest[at..].chars().next().unwrap_or('Z');
        let after = &rest[at + 1..];
        let end = after.find(is_step).unwrap_or(after.len());
        let n = numbers(&after[..end]);
        rest = &after[end..];
        let near = step.is_ascii_lowercase();
        let (count, kind) = match step.to_ascii_uppercase() {
            'H' | 'V' => (1, step.to_ascii_uppercase()),
            'C' => (6, 'P'),
            'S' | 'Q' => (4, 'P'),
            'A' => (7, 'A'),
            'Z' => {
                (x, y) = from;
                continue;
            }
            _ => (2, 'P'),
        };
        for (i, p) in n.chunks_exact(count).enumerate() {
            let (bx, by) = if near { (x, y) } else { (0.0, 0.0) };
            match kind {
                'H' => x = bx + p[0],
                'V' => y = by + p[0],
                'A' => (x, y) = (bx + p[5], by + p[6]),
                _ => {
                    for q in p.as_chunks::<2>().0 {
                        (x, y) = (bx + q[0], by + q[1]);
                        out.push((x, y));
                    }
                }
            }
            if step.eq_ignore_ascii_case(&'M') && i == 0 {
                from = (x, y);
            }
            out.push((x, y));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::read::read;
    use super::*;

    #[test]
    fn numbers_and_paths_are_followed() {
        assert_eq!(numbers("1.5-2,3e1 .5.25"), [1.5, -2.0, 30.0, 0.5, 0.25]);
        let p = path("M10 10 h5 v5 l-20 0 z m1 1");
        assert!(
            p.contains(&(15.0, 15.0)) && p.contains(&(-5.0, 15.0)) && p.contains(&(11.0, 11.0))
        );
    }

    #[test]
    fn a_drawing_is_measured_with_its_words() {
        let r = read(
            "<svg><g transform=\"translate(10,20)\"><rect x=\"0\" y=\"0\" width=\"50\" height=\"10\"/></g>\
<text x=\"60\" y=\"50\" text-anchor=\"middle\" font-size=\"10\">hello</text></svg>",
        );
        let m = measure(&r.expect("drawing"));
        assert!(m.sure);
        assert_eq!((m.bounds.x0, m.bounds.y0), (10.0, 20.0));
        assert!(m.bounds.x1 > 65.0 && m.bounds.y1 > 50.0);
        let turned = read("<svg><g transform=\"rotate(4)\"><rect width=\"3\"/></g></svg>");
        assert!(!measure(&turned.expect("drawing")).sure);
    }

    #[test]
    fn wide_letters_are_wider() {
        assert!(width("WWW", 10.0, false) > width("iii", 10.0, false) * 2.0);
        assert!(width("abc", 10.0, true) > width("abc", 10.0, false));
    }
}
