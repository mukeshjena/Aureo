//! Draws a placed and routed diagram, and finds free places for the words beside its arrows.

use super::super::palette::{shade, Theme};
use super::super::svg::bounds::{width, Bounds};
use super::super::svg::read::escape;
use super::super::svg::{wrap, FONT};
use super::face::{LABEL, LABEL_LINE, LABEL_W, SMALL, SMALL_LINE, TITLE, TITLE_LINE};
use super::place::{Layout, Spot};
use super::read::Flow;
use super::route::{hits, Point};

/// Words beside an arrow, and the space they take.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub lines: Vec<String>,
    pub at: Spot,
}

/// A diagram ready to be drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub layout: Layout,
    pub routes: Vec<Vec<Point>>,
    pub labels: Vec<Option<Label>>,
    /// The part of the plane that is shown: left, top, width, height.
    pub view: (f64, f64, f64, f64),
}

/// Space between an arrow and its words.
const BESIDE: f64 = 7.0;
const EDGE: f64 = 6.0;

/// Finds places for the words of all arrows.
pub fn labels(flow: &Flow, layout: &Layout, routes: &[Vec<Point>]) -> Vec<Option<Label>> {
    let all = layout.spots.iter();
    let (left, right) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, r), s| {
        (l.min(s.x), r.max(s.right()))
    });
    let mut done: Vec<Option<Label>> = Vec::new();
    for (i, a) in flow.arrows.iter().enumerate() {
        if a.label.is_empty() {
            done.push(None);
            continue;
        }
        let mut best: Option<(f64, Label)> = None;
        for room in [LABEL_W, 78.0, 54.0] {
            let lines = wrap(&a.label, room, LABEL, false, 3);
            let w = lines
                .iter()
                .map(|l| width(l, LABEL, false))
                .fold(0.0, f64::max);
            let h = lines.len() as f64 * LABEL_LINE;
            let narrow = (LABEL_W - room) * 0.25 + (lines.len() as f64 - 1.0) * 4.0;
            for (at, cost) in places(&routes[i], w, h) {
                let boxes = layout.spots.iter().filter(|s| s.near(&at, 2.0)).count();
                let words = done
                    .iter()
                    .flatten()
                    .filter(|l| l.at.near(&at, 3.0))
                    .count();
                let lines_hit = routes
                    .iter()
                    .flat_map(|r| r.windows(2))
                    .filter(|p| hits(&at, p[0], p[1], 1.0))
                    .count();
                // Words close to another arrow seem to belong to that one.
                let others = routes.iter().enumerate().filter(|(k, _)| *k != i);
                let close = others
                    .flat_map(|(_, r)| r.windows(2))
                    .filter(|p| hits(&at, p[0], p[1], 9.0))
                    .count();
                let over = (left - 4.0 - at.x).max(0.0) + (at.right() - right - 4.0).max(0.0);
                let total = cost
                    + narrow
                    + boxes as f64 * 1000.0
                    + words as f64 * 700.0
                    + lines_hit as f64 * 260.0
                    + close as f64 * 34.0
                    + over * 1.2;
                if best.as_ref().is_none_or(|b| total < b.0) {
                    let lines = lines.clone();
                    best = Some((total, Label { lines, at }));
                }
            }
        }
        done.push(best.map(|b| b.1));
    }
    done
}

/// Where words of that size could stand along an arrow, with how good each place is.
fn places(route: &[Point], w: f64, h: f64) -> Vec<(Spot, f64)> {
    let mut out = Vec::new();
    for (k, p) in route.windows(2).enumerate() {
        let (a, b) = (p[0], p[1]);
        let long = (a.0 - b.0).abs() + (a.1 - b.1).abs();
        let flat = (a.1 - b.1).abs() < 0.02;
        // A long piece in the middle of the way is the best one.
        let ends = if k == 0 || k + 2 == route.len() {
            5.0
        } else {
            0.0
        };
        let base = ends - long.min(150.0) * 0.12;
        for (t, off) in [(0.5, 0.0), (0.35, 3.0), (0.65, 3.0), (0.2, 6.0), (0.8, 6.0)] {
            let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            let mut put = |x: f64, y: f64, more: f64| {
                out.push((Spot { x, y, w, h }, base + off + more));
            };
            if flat {
                let tight = if w > long { (w - long) * 0.3 } else { 0.0 };
                put(x - w / 2.0, y - h - BESIDE + 2.0, tight);
                put(x - w / 2.0, y + BESIDE - 2.0, 4.0 + tight);
            } else {
                let tight = if h > long { (h - long) * 0.3 } else { 0.0 };
                put(x + BESIDE, y - h / 2.0, tight);
                put(x - w - BESIDE, y - h / 2.0, 2.0 + tight);
            }
        }
    }
    out
}

/// What is shown: everything drawn, and at least `least` wide.
pub fn view(
    layout: &Layout,
    routes: &[Vec<Point>],
    labels: &[Option<Label>],
    least: f64,
) -> (f64, f64, f64, f64) {
    let mut b = Bounds::NONE;
    for s in layout
        .spots
        .iter()
        .chain(labels.iter().flatten().map(|l| &l.at))
    {
        b.add_box(s.x, s.y, s.w, s.h);
    }
    for (x, y) in routes.iter().flatten() {
        b.add(*x, *y);
    }
    let (w, h) = (b.x1 - b.x0 + 2.0 * EDGE, b.y1 - b.y0 + 2.0 * EDGE);
    let more = (least - w).max(0.0);
    (b.x0 - EDGE - more / 2.0, b.y0 - EDGE, w + more, h)
}

fn n(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}

fn text(out: &mut String, words: &str, x: f64, y: f64, look: &str) {
    out.push_str(&format!("<text x=\"{}\" y=\"{}\" {look}>", n(x), n(y)));
    escape(words, out);
    out.push_str("</text>");
}

/// An open arrow head at `to`, seen from `from`.
fn head(from: Point, to: Point) -> String {
    let long = ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2))
        .sqrt()
        .max(0.01);
    let (dx, dy) = ((to.0 - from.0) / long, (to.1 - from.1) / long);
    let (bx, by) = (to.0 - dx * 6.0, to.1 - dy * 6.0);
    format!(
        "<path d=\"M{} {}L{} {}L{} {}\"/>",
        n(bx - dy * 4.0),
        n(by + dx * 4.0),
        n(to.0),
        n(to.1),
        n(bx + dy * 4.0),
        n(by - dx * 4.0)
    )
}

/// Moves the end of a line a little back, so that its head does not touch the box.
fn short(from: Point, to: Point) -> Point {
    let long = ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2))
        .sqrt()
        .max(0.01);
    let back = 1.5_f64.min(long / 2.0) / long;
    (to.0 - (to.0 - from.0) * back, to.1 - (to.1 - from.1) * back)
}

/// The diagram as a picture file in the colours of a theme.
pub fn draw(flow: &Flow, plan: &Plan, theme: Theme) -> String {
    let (x, y, w, h) = plan.view;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\" font-family=\"{FONT}\">",
        n(x), n(y), n(w), n(h), n(w), n(h)
    );
    out.push_str(&format!(
        "<g fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\">",
        theme.arrow()
    ));
    for (a, route) in flow.arrows.iter().zip(&plan.routes) {
        let [first, second, ..] = route[..] else {
            continue;
        };
        let mut points = route.clone();
        let last = points.len() - 1;
        points[last] = short(points[last - 1], points[last]);
        if a.both {
            points[0] = short(second, first);
        }
        let d: Vec<String> = points
            .iter()
            .map(|p| format!("{} {}", n(p.0), n(p.1)))
            .collect();
        let dashes = if a.dashed {
            " stroke-dasharray=\"4 5\""
        } else {
            ""
        };
        out.push_str(&format!("<path d=\"M{}\"{dashes}/>", d.join("L")));
        out.push_str(&head(points[last - 1], points[last]));
        if a.both {
            out.push_str(&head(points[1], points[0]));
        }
    }
    out.push_str("</g>");
    for ((node, s), face) in flow
        .nodes
        .iter()
        .zip(&plan.layout.spots)
        .zip(&plan.layout.faces)
    {
        let Some(c) = shade(node.color, theme) else {
            continue;
        };
        out.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\".75\"/>",
            n(s.x), n(s.y), n(s.w), n(s.h), c.fill, c.line
        ));
        let (t, m) = (face.title.len() as f64, face.small.len() as f64);
        let mut top = s.mid_y() - (t * TITLE_LINE + m * SMALL_LINE) / 2.0;
        let big = format!(
            "text-anchor=\"middle\" font-size=\"{TITLE}\" font-weight=\"600\" fill=\"{}\"",
            c.title
        );
        for line in &face.title {
            text(&mut out, line, s.mid_x(), top + 13.8, &big);
            top += TITLE_LINE;
        }
        let small = format!(
            "text-anchor=\"middle\" font-size=\"{SMALL}\" fill=\"{}\"",
            c.words
        );
        for line in &face.small {
            text(&mut out, line, s.mid_x(), top + 12.0, &small);
            top += SMALL_LINE;
        }
    }
    for (label, route) in plan.labels.iter().zip(&plan.routes) {
        let Some(l) = label else { continue };
        // Beside a line the words begin at it; over a line they stand around its middle.
        let beside = route
            .windows(2)
            .any(|p| (p[0].0 - p[1].0).abs() < 0.02 && (p[0].0 + BESIDE - l.at.x).abs() < 0.02);
        let (x, anchor) = if beside {
            (l.at.x, "start")
        } else {
            (l.at.mid_x(), "middle")
        };
        let look = format!(
            "text-anchor=\"{anchor}\" font-size=\"{LABEL}\" fill=\"{}\"",
            theme.quiet()
        );
        for (i, line) in l.lines.iter().enumerate() {
            text(
                &mut out,
                line,
                x,
                l.at.y + 11.5 + i as f64 * LABEL_LINE,
                &look,
            );
        }
    }
    out.push_str("</svg>");
    out
}
