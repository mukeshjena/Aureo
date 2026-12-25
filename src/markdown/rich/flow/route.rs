//! Leads the arrows around the boxes. Every arrow is the cheapest way over a net of lines that
//! run between the boxes: short, with few corners, and not on top of or across other arrows.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::place::{Layout, Spot};
use super::read::Flow;

/// How far lines stay away from boxes they do not belong to.
const CLEAR: f64 = 7.0;
/// Where an arrow may turn first after it left its box.
const STUB: f64 = 12.0;
const CORNER: f64 = 26.0;
const CROSSING: f64 = 34.0;
const ON_TOP: f64 = 9.0;

pub type Point = (f64, f64);

/// Right, down, left, up.
const WAYS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// A place on the edge of a box where an arrow can begin or end.
#[derive(Clone, Copy)]
struct Port {
    /// The point on the edge, and where the net begins.
    edge: Point,
    out: Point,
    /// The way that leads out of the box.
    way: usize,
    cost: f64,
}

/// The ports of a box. `sides` has what each side costs, in the order of `WAYS`.
fn ports(s: &Spot, sides: [f64; 4]) -> Vec<Port> {
    let mut all = Vec::new();
    for (way, cost) in sides.into_iter().enumerate() {
        let (dx, dy) = WAYS[way];
        let (dx, dy) = (f64::from(dx), f64::from(dy));
        for (off, more) in [(0.0, 0.0), (-14.0, 20.0), (14.0, 20.0)] {
            let edge = (
                s.mid_x() + dx * s.w / 2.0 + dy.abs() * off,
                s.mid_y() + dy * s.h / 2.0 + dx.abs() * off,
            );
            all.push(Port {
                edge,
                out: (edge.0 + dx * STUB, edge.1 + dy * STUB),
                way,
                cost: cost + more,
            });
        }
    }
    all
}

struct Net<'a> {
    spots: &'a [Spot],
    xs: Vec<f64>,
    ys: Vec<f64>,
    /// Whether the way right of, or below, a crossing is free.
    right: Vec<bool>,
    below: Vec<bool>,
}

fn sorted(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    v
}

fn index(lines: &[f64], v: f64) -> Option<usize> {
    lines.iter().position(|l| (l - v).abs() < 0.02)
}

impl<'a> Net<'a> {
    fn new(spots: &'a [Spot]) -> Self {
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        for s in spots {
            for p in ports(s, [0.0; 4]) {
                xs.push(p.out.0);
                ys.push(p.out.1);
            }
            // Lanes past the box on every side.
            for d in [20.0, 28.0] {
                xs.extend([s.x - d, s.right() + d]);
                ys.extend([s.y - d, s.bottom() + d]);
            }
            for o in spots {
                let (gx, gy) = (o.x - s.right(), o.y - s.bottom());
                if gx > 0.0 && gx < 160.0 {
                    xs.push(s.right() + gx / 2.0);
                }
                if gy > 0.0 && gy < 120.0 {
                    ys.push(s.bottom() + gy / 2.0);
                }
            }
        }
        let (xs, ys) = (sorted(xs), sorted(ys));
        let mut net = Self {
            spots,
            right: vec![false; xs.len() * ys.len()],
            below: vec![false; xs.len() * ys.len()],
            xs,
            ys,
        };
        for j in 0..net.ys.len() {
            for i in 0..net.xs.len() {
                let (x, y) = (net.xs[i], net.ys[j]);
                let at = net.at(i, j);
                net.right[at] = i + 1 < net.xs.len() && net.free((x, y), (net.xs[i + 1], y));
                net.below[at] = j + 1 < net.ys.len() && net.free((x, y), (x, net.ys[j + 1]));
            }
        }
        net
    }

    fn at(&self, i: usize, j: usize) -> usize {
        j * self.xs.len() + i
    }

    /// Whether a line touches no box.
    fn free(&self, a: Point, b: Point) -> bool {
        !self.spots.iter().any(|s| hits(s, a, b, CLEAR))
    }
}

/// Whether a straight line comes closer than `gap` to a box.
pub fn hits(s: &Spot, a: Point, b: Point, gap: f64) -> bool {
    a.0.min(b.0) < s.right() + gap
        && a.0.max(b.0) > s.x - gap
        && a.1.min(b.1) < s.bottom() + gap
        && a.1.max(b.1) > s.y - gap
}

/// A line already drawn, with the arrow it belongs to.
struct Drawn {
    a: Point,
    b: Point,
    arrow: usize,
}

/// What a step costs next to lines that are already there. Arrows from or to the same box may
/// share a line, when neither has words that would then belong to both.
fn beside(flow: &Flow, me: usize, a: Point, b: Point, drawn: &[Drawn]) -> f64 {
    let flat = (a.1 - b.1).abs() < 0.01;
    let mut cost = 0.0;
    let m = &flow.arrows[me];
    for d in drawn {
        let o = &flow.arrows[d.arrow];
        let family = (m.from == o.from || m.to == o.to)
            && m.dashed == o.dashed
            && m.label.is_empty()
            && o.label.is_empty();
        let other_flat = (d.a.1 - d.b.1).abs() < 0.01;
        let span = |p: f64, q: f64, r: f64, s: f64| p.max(q).min(r.max(s)) - p.min(q).max(r.min(s));
        if flat == other_flat {
            let (away, shared) = if flat {
                ((a.1 - d.a.1).abs(), span(a.0, b.0, d.a.0, d.b.0))
            } else {
                ((a.0 - d.a.0).abs(), span(a.1, b.1, d.a.1, d.b.1))
            };
            if away < 5.0 && shared > 0.01 {
                // Sharing means the very same line, not one just beside it.
                if !family || away > 0.05 {
                    cost += shared * ON_TOP + 40.0;
                }
            }
        } else if !family {
            let (h, v) = if flat {
                ((a, b), (d.a, d.b))
            } else {
                ((d.a, d.b), (a, b))
            };
            let (x, y) = (v.0 .0, h.0 .1);
            let inside = |n: f64, p: f64, q: f64| n > p.min(q) - 0.01 && n < p.max(q) + 0.01;
            if inside(x, h.0 .0, h.1 .0) && inside(y, v.0 .1, v.1 .1) {
                cost += CROSSING / 2.0;
            }
        }
    }
    cost
}

/// What the sides of both boxes cost for an arrow.
fn sides(down: bool, back: bool, itself: bool) -> ([f64; 4], [f64; 4]) {
    const NO: f64 = 400.0;
    match (down, back) {
        _ if itself => ([0.0, NO, NO, NO], [NO, NO, NO, 0.0]),
        (false, false) => ([0.0, 34.0, 90.0, 38.0], [90.0, 38.0, 0.0, 34.0]),
        (true, false) => ([20.0, 0.0, 21.0, 90.0], [55.0, 90.0, 54.0, 0.0]),
        (false, true) => ([130.0, 6.0, 130.0, 0.0], [130.0, 6.0, 130.0, 0.0]),
        (true, true) => ([0.0, 70.0, 5.0, 70.0], [0.0, 70.0, 5.0, 70.0]),
    }
}

/// The way of one arrow over the net.
fn way(
    net: &Net,
    flow: &Flow,
    me: usize,
    layout: &Layout,
    back: bool,
    drawn: &[Drawn],
) -> Vec<Point> {
    let a = &flow.arrows[me];
    let (s, t) = (&layout.spots[a.from], &layout.spots[a.to]);
    let under = (s.mid_x() - t.mid_x()).abs() < 1.0;
    let (mut leave, mut arrive) = sides(layout.down || (under && !back), back, a.from == a.to);
    // Forward, but to the left or upwards, in a chain that turns back.
    let left = (s.mid_y() - t.mid_y()).abs() < 1.0 && t.right() < s.x;
    if !layout.down && !back && a.from != a.to {
        if left {
            (leave, arrive) = (arrive, leave);
        } else if under && t.bottom() < s.y {
            leave.swap(1, 3);
            arrive.swap(1, 3);
        }
    }
    let (width, places) = (net.xs.len(), net.xs.len() * net.ys.len());
    let spot = |p: &Port| Some((index(&net.xs, p.out.0)?, index(&net.ys, p.out.1)?));
    // A port is of use when its first step touches no other box.
    let open = |p: &Port, own: usize| {
        !net.spots
            .iter()
            .enumerate()
            .any(|(i, s)| i != own && hits(s, p.edge, p.out, 2.0))
    };
    let begins: Vec<Port> = ports(s, leave)
        .into_iter()
        .filter(|p| open(p, a.from))
        .collect();
    let ends: Vec<Port> = ports(t, arrive)
        .into_iter()
        .filter(|p| open(p, a.to))
        .collect();

    let mut best = vec![f64::INFINITY; places * 4];
    let mut came = vec![usize::MAX; places * 4];
    let mut first = vec![usize::MAX; places * 4];
    let mut queue = BinaryHeap::new();
    // Whole numbers can be ordered; a hundredth is exact enough.
    let key = |c: f64| (c * 100.0) as u64;
    for (k, p) in begins.iter().enumerate() {
        let Some((i, j)) = spot(p) else { continue };
        let state = net.at(i, j) * 4 + p.way;
        let cost = p.cost + STUB + beside(flow, me, p.edge, p.out, drawn);
        if cost < best[state] {
            (best[state], first[state]) = (cost, k);
            queue.push(Reverse((key(cost), state)));
        }
    }
    // A goal is reached going against the way that leads out of the box.
    let goals: Vec<(usize, usize)> = ends
        .iter()
        .enumerate()
        .filter_map(|(k, p)| spot(p).map(|(i, j)| (net.at(i, j) * 4 + (p.way + 2) % 4, k)))
        .collect();
    let mut found: Option<(f64, usize, usize)> = None;
    while let Some(Reverse((c, state))) = queue.pop() {
        if c > key(best[state]) {
            continue;
        }
        if found.is_some_and(|f| c > key(f.0)) {
            break;
        }
        let (place, dir) = (state / 4, state % 4);
        for (goal, k) in &goals {
            // The last corner may be right in front of the box.
            if goal / 4 == place && (dir + 2) % 4 != goal % 4 {
                let p = &ends[*k];
                let turn = if goal % 4 == dir { 0.0 } else { CORNER };
                let total =
                    best[state] + turn + p.cost + STUB + beside(flow, me, p.out, p.edge, drawn);
                if found.is_none_or(|f| total < f.0) {
                    found = Some((total, state, *k));
                }
            }
        }
        let (i, j) = (place % width, place / width);
        for (next, (dx, dy)) in WAYS.iter().enumerate() {
            if next == (dir + 2) % 4 {
                continue;
            }
            let (Some(ni), Some(nj)) = (
                i.checked_add_signed(*dx as isize).filter(|n| *n < width),
                j.checked_add_signed(*dy as isize)
                    .filter(|n| *n < net.ys.len()),
            ) else {
                continue;
            };
            let low = net.at(i.min(ni), j.min(nj));
            if !(if *dx != 0 {
                net.right[low]
            } else {
                net.below[low]
            }) {
                continue;
            }
            let (from, to) = ((net.xs[i], net.ys[j]), (net.xs[ni], net.ys[nj]));
            let mut cost = best[state] + (from.0 - to.0).abs() + (from.1 - to.1).abs();
            cost += beside(flow, me, from, to, drawn);
            // Lines close to a box look as if they belonged to it.
            if net.spots.iter().any(|s| hits(s, from, to, 13.0)) {
                cost += 0.2 * ((from.0 - to.0).abs() + (from.1 - to.1).abs());
            }
            if next != dir {
                cost += CORNER;
            }
            let state_next = net.at(ni, nj) * 4 + next;
            if cost < best[state_next] - 0.005 {
                best[state_next] = cost;
                came[state_next] = state;
                first[state_next] = first[state];
                queue.push(Reverse((key(cost), state_next)));
            }
        }
    }
    let Some((_, mut state, k)) = found else {
        // Cannot happen while there is space around the boxes; a straight line is still an answer.
        return vec![(s.mid_x(), s.mid_y()), (t.mid_x(), t.mid_y())];
    };
    let mut points = vec![ends[k].edge, ends[k].out];
    let start = first[state];
    while state != usize::MAX {
        let place = state / 4;
        points.push((net.xs[place % width], net.ys[place / width]));
        state = came[state];
    }
    points.push(begins[start].edge);
    points.reverse();
    straight(points)
}

/// Leaves only the corners.
fn straight(points: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for p in points {
        if out
            .last()
            .is_some_and(|l| (l.0 - p.0).abs() < 0.02 && (l.1 - p.1).abs() < 0.02)
        {
            continue;
        }
        if let [.., a, b] = out[..] {
            let flat = (a.1 - b.1).abs() < 0.02 && (b.1 - p.1).abs() < 0.02;
            let steep = (a.0 - b.0).abs() < 0.02 && (b.0 - p.0).abs() < 0.02;
            if flat || steep {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}

/// The corners of every arrow, from box to box.
pub fn routes(flow: &Flow, back: &[bool], layout: &Layout) -> Vec<Vec<Point>> {
    let net = Net::new(&layout.spots);
    let mut out = vec![Vec::new(); flow.arrows.len()];
    let mut drawn: Vec<Drawn> = Vec::new();
    // Short ways first, so that long ones and those that lead back go around them.
    let mut order: Vec<usize> = (0..flow.arrows.len()).collect();
    let far = |i: &usize| {
        let a = &flow.arrows[*i];
        let (s, t) = (&layout.spots[a.from], &layout.spots[a.to]);
        let way = (s.mid_x() - t.mid_x()).abs() + (s.mid_y() - t.mid_y()).abs();
        (back[*i], way as u64)
    };
    order.sort_by_key(far);
    for i in order {
        let points = way(&net, flow, i, layout, back[i], &drawn);
        drawn.extend(points.windows(2).map(|p| Drawn {
            a: p[0],
            b: p[1],
            arrow: i,
        }));
        out[i] = points;
    }
    out
}
