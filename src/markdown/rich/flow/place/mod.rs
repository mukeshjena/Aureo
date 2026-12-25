//! Gives every box its place. Boxes stand in layers, each after the ones that lead to it: as
//! columns on a wide page, as rows on a narrow one. Arrows that lead back are left out for this.

mod pairs;

use super::face::{face, height, label_size, longest, wish, Face, LEAST_W};
use super::read::Flow;
use pairs::pairs;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Spot {
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    pub fn mid_x(&self) -> f64 {
        self.x + self.w / 2.0
    }
    pub fn mid_y(&self) -> f64 {
        self.y + self.h / 2.0
    }
    /// Whether two boxes come closer than `gap`.
    pub fn near(&self, o: &Self, gap: f64) -> bool {
        self.x < o.right() + gap
            && o.x < self.right() + gap
            && self.y < o.bottom() + gap
            && o.y < self.bottom() + gap
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub spots: Vec<Spot>,
    pub faces: Vec<Face>,
    /// Rows from top to bottom instead of columns.
    pub down: bool,
}

/// Which arrows lead back to something that comes before them.
pub fn backs(flow: &Flow) -> Vec<bool> {
    fn visit(at: usize, flow: &Flow, state: &mut [u8], back: &mut [bool]) {
        state[at] = 1;
        for (i, a) in flow.arrows.iter().enumerate().filter(|(_, a)| a.from == at) {
            match state[a.to] {
                0 => visit(a.to, flow, state, back),
                1 => back[i] = true,
                _ => {}
            }
        }
        state[at] = 2;
    }
    let n = flow.nodes.len();
    let (mut state, mut back) = (vec![0; n], vec![false; flow.arrows.len()]);
    // Where nothing leads to comes first; a circle begins with its first box.
    let starts = (0..n).filter(|i| !flow.arrows.iter().any(|a| a.to == *i && a.from != *i));
    for i in starts.chain(0..n).collect::<Vec<_>>() {
        if state[i] == 0 {
            visit(i, flow, &mut state, &mut back);
        }
    }
    back
}

/// The layer of every box: one more than the last box that leads to it.
fn layers(flow: &Flow, back: &[bool]) -> Vec<usize> {
    let mut layer = vec![0; flow.nodes.len()];
    let forward = || flow.arrows.iter().zip(back).filter(|(_, b)| !**b);
    for _ in 0..flow.nodes.len() {
        let mut still = true;
        for (a, _) in forward() {
            if layer[a.to] <= layer[a.from] {
                layer[a.to] = layer[a.from] + 1;
                still = false;
            }
        }
        if still {
            break;
        }
    }
    layer
}

/// The boxes of each layer, ordered so that arrows cross as little as possible.
fn ordered(flow: &Flow, back: &[bool], layer: &[usize]) -> Vec<Vec<usize>> {
    let count = layer.iter().max().map_or(0, |m| m + 1);
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (i, l) in layer.iter().enumerate() {
        rows[*l].push(i);
    }
    let mut place = vec![0.0; layer.len()];
    let settle = |rows: &[Vec<usize>], place: &mut [f64]| {
        for row in rows {
            for (k, i) in row.iter().enumerate() {
                place[*i] = k as f64 - (row.len() as f64 - 1.0) / 2.0;
            }
        }
    };
    settle(&rows, &mut place);
    for round in 0..4 {
        for l in 0..count {
            let l = if round % 2 == 0 { l } else { count - 1 - l };
            let pull = |i: usize| {
                let near: Vec<f64> = flow
                    .arrows
                    .iter()
                    .zip(back)
                    .filter(|(_, b)| !**b)
                    .filter_map(|(a, _)| match round % 2 {
                        0 if a.to == i => Some(place[a.from]),
                        1 if a.from == i => Some(place[a.to]),
                        _ => None,
                    })
                    .collect();
                if near.is_empty() {
                    place[i]
                } else {
                    near.iter().sum::<f64>() / near.len() as f64
                }
            };
            let mut with: Vec<(f64, usize)> = rows[l].iter().map(|i| (pull(*i), *i)).collect();
            with.sort_by(|a, b| a.0.total_cmp(&b.0));
            rows[l] = with.into_iter().map(|(_, i)| i).collect();
            settle(&rows[l..=l], &mut place);
        }
    }
    rows
}

/// Rows from top to bottom, no wider than `room`.
fn rows(flow: &Flow, layers: &[Vec<usize>], room: f64) -> Layout {
    const GAP: f64 = 14.0;
    // A layer that is too wide goes on below, in lines of about the same length.
    let most = |l: &[usize]| {
        let word = l.iter().map(|i| longest(flow, *i)).fold(0.0, f64::max);
        let least = (word + 12.0).max(LEAST_W);
        let most = ((room + GAP) / (least + GAP)).floor().max(1.0) as usize;
        l.len().div_ceil(l.len().div_ceil(most).max(1)).max(1)
    };
    let lines: Vec<&[usize]> = layers.iter().flat_map(|l| l.chunks(most(l))).collect();
    // Rows of one box have one width, so a chain has straight edges.
    let single = lines
        .iter()
        .filter(|l| l.len() == 1)
        .map(|l| wish(flow, l[0]))
        .fold(130.0, f64::max);
    let n = flow.nodes.len();
    let mut out = Layout {
        spots: vec![Spot::default(); n],
        faces: vec![Face::default(); n],
        down: true,
    };
    let mut y = 0.0;
    for (r, line) in lines.iter().enumerate() {
        let k = line.len() as f64;
        let w = if line.len() == 1 {
            single.min(room)
        } else {
            let wide = line.iter().map(|i| wish(flow, *i)).fold(0.0, f64::max);
            wide.min((room - (k - 1.0) * GAP) / k)
        };
        // Two boxes stand apart so that an arrow can pass between them.
        let gap = if line.len() == 1 {
            0.0
        } else {
            GAP.max(((room - k * w) / k).min(36.0))
        };
        let mut x = (room - k * w - (k - 1.0) * gap) / 2.0;
        for i in *line {
            out.faces[*i] = face(flow, *i, w);
        }
        let h = line
            .iter()
            .map(|i| height(&out.faces[*i]))
            .fold(0.0, f64::max);
        for i in *line {
            out.spots[*i] = Spot { x, y, w, h };
            x += w + gap;
        }
        let next = lines.get(r + 1).copied().unwrap_or_default();
        y += h + between(flow, line, next, 34.0);
    }
    out
}

/// The space between two rows: more when words or several arrows stand in it.
fn between(flow: &Flow, above: &[usize], below: &[usize], least: f64) -> f64 {
    let here = |a: usize, b: usize| {
        (above.contains(&a) && below.contains(&b)) || (above.contains(&b) && below.contains(&a))
    };
    let mut space = least;
    let mut froms: Vec<usize> = Vec::new();
    for a in flow.arrows.iter().filter(|a| here(a.from, a.to)) {
        if !a.label.is_empty() {
            let bend = if above.len() + below.len() > 2 {
                22.0
            } else {
                14.0
            };
            space = space.max(label_size(&a.label).1 + bend);
        }
        if !froms.contains(&a.from) {
            froms.push(a.from);
        }
    }
    space + 8.0 * (froms.len().saturating_sub(1).min(3) as f64)
}

/// Boxes that end a branch and can hang under the box that leads to them, as pairs of both.
fn hanging(flow: &Flow, back: &[bool], layers: &[Vec<usize>]) -> Vec<(usize, usize)> {
    let next = |i: usize| -> Vec<usize> {
        let of = flow.arrows.iter().zip(back);
        of.filter(|(a, b)| a.from == i && !**b)
            .map(|(a, _)| a.to)
            .collect()
    };
    let ends = |i: usize| !flow.arrows.iter().any(|a| a.from == i);
    let alone = |i: usize| flow.arrows.iter().filter(|a| a.to == i).count() == 1;
    let single = |i: usize| layers.iter().any(|l| l.len() == 1 && l[0] == i);
    let mut out: Vec<(usize, usize)> = Vec::new();
    // Boxes are only alone in their column once others hang, so this is looked at from the front.
    let mut free: Vec<usize> = Vec::new();
    for l in layers {
        let rest: Vec<usize> = l.iter().copied().filter(|i| !free.contains(i)).collect();
        for u in rest.iter().copied().filter(|_| rest.len() == 1) {
            let after = next(u);
            if after.len() != 2 {
                continue;
            }
            let leaf = after.iter().copied().find(|v| ends(*v) && alone(*v));
            let goes_on = after.iter().any(|v| !ends(*v));
            if let Some(v) = leaf.filter(|_| goes_on) {
                out.push((u, v));
                free.push(v);
            }
        }
    }
    // The last box joins them below, so that the line of boxes is one shorter.
    if let (false, Some([v])) = (out.is_empty(), layers.last().map(Vec::as_slice)) {
        let from = flow.arrows.iter().find(|a| a.to == *v).map(|a| a.from);
        if let Some(u) = from.filter(|u| next(*u).len() == 1 && ends(*v) && alone(*v)) {
            let stands = single(u)
                || free.iter().any(|f| {
                    layers
                        .iter()
                        .any(|l| l.len() == 2 && l.contains(f) && l.contains(&u))
                });
            if stands && !free.contains(&u) && !free.contains(v) && layers.len() > 3 {
                out.push((u, *v));
            }
        }
    }
    out
}

/// Columns from left to right, no wider than `room`; a long line of them goes on below.
/// Also says whether boxes beside each other had to be broken into bands.
fn columns(flow: &Flow, back: &[bool], layers: &[Vec<usize>], room: f64) -> (Layout, bool) {
    let hung = hanging(flow, back, layers);
    let stacks: Vec<Vec<usize>> = layers
        .iter()
        .map(|l| {
            let stay = l.iter().filter(|i| !hung.iter().any(|(_, v)| v == *i));
            stay.copied().collect::<Vec<_>>()
        })
        .filter(|l| !l.is_empty())
        .collect();
    let n = flow.nodes.len();
    let wide = (0..n).map(|i| wish(flow, i)).fold(0.0, f64::max);
    // The space between two columns, which has room for the words of the arrows in it.
    let gap_after = |c: usize| -> f64 {
        let Some(next) = stacks.get(c + 1) else {
            return 0.0;
        };
        let here = &stacks[c];
        let words = flow
            .arrows
            .iter()
            .zip(back)
            .filter(|(a, b)| !**b && here.contains(&a.from) && next.contains(&a.to))
            .map(|(a, _)| label_size(&a.label).0)
            .fold(0.0, f64::max);
        let many = if here.len() + next.len() > 2 {
            38.0
        } else {
            30.0
        };
        if words > 0.0 {
            (words + 24.0).max(many)
        } else {
            many
        }
    };
    // As few bands as possible, all about equally long.
    let mut bands = 1;
    let (per, w) = loop {
        let per = stacks.len().div_ceil(bands).max(1);
        let gaps = (0..stacks.len())
            .step_by(per)
            .map(|s| {
                (s..(s + per - 1).min(stacks.len()))
                    .map(gap_after)
                    .sum::<f64>()
            })
            .fold(0.0, f64::max);
        let fits = (room - gaps) / per as f64;
        // Words may wrap a little before the line is broken.
        if fits >= wide.min(112.0) || per == 1 {
            break (per, wide.min(fits).max(LEAST_W));
        }
        bands += 1;
    };
    let mut out = Layout {
        spots: vec![Spot::default(); n],
        faces: (0..n).map(|i| face(flow, i, w)).collect(),
        down: false,
    };
    let h = out.faces.iter().map(height).fold(0.0, f64::max);
    const STACK: f64 = 26.0;
    let mut top = 0.0;
    for (b, band) in stacks.chunks(per).enumerate() {
        let tall = band.iter().map(Vec::len).max().unwrap_or(1) as f64;
        let middle = top + (tall * h + (tall - 1.0) * STACK) / 2.0;
        let mut x = 0.0;
        let mut low = top;
        for (c, stack) in band.iter().enumerate() {
            let k = stack.len() as f64;
            let mut y = middle - (k * h + (k - 1.0) * STACK) / 2.0;
            for i in stack {
                out.spots[*i] = Spot { x, y, w, h };
                y += h + STACK;
                low = f64::max(low, y - STACK);
            }
            for (u, v) in hung.iter().filter(|(u, _)| stack.contains(u)) {
                let words = flow.arrows.iter().filter(|a| a.from == *u && a.to == *v);
                let label = words.map(|a| label_size(&a.label).1).fold(0.0, f64::max);
                let y = out.spots[*u].bottom() + 48.0_f64.max(label + 26.0);
                out.spots[*v] = Spot { x, y, w, h };
                low = f64::max(low, y + h);
            }
            x += w + gap_after(b * per + c);
        }
        top = low + 46.0;
    }
    (out, bands > 1 && stacks.iter().any(|l| l.len() > 1))
}

/// Places the boxes for a page of that width. A narrow page gets rows, unless a few boxes fit
/// beside each other.
pub fn place(flow: &Flow, back: &[bool], room: f64) -> Layout {
    let layer = layers(flow, back);
    let order = ordered(flow, back, &layer);
    let narrow = room < 480.0;
    if let Some(two) = pairs(flow, &order, room).filter(|_| narrow) {
        return two;
    }
    if flow.down {
        return rows(flow, &order, room);
    }
    let (across, broken) = columns(flow, back, &order, room);
    // Branches that would have to go on below are clearer from top to bottom.
    if broken {
        return rows(flow, &order, room.min(560.0));
    }
    if narrow {
        let right = across.spots.iter().map(Spot::right).fold(0.0, f64::max);
        let one_line = order.len() <= 3
            && order.iter().all(|l| l.len() == 1)
            && across.spots.iter().all(|s| s.y == 0.0);
        let calm = across
            .faces
            .iter()
            .all(|f| f.title.len() == 1 && f.small.len() <= 1);
        if !(one_line && calm && right <= room) {
            return rows(flow, &order, room);
        }
    }
    across
}

#[cfg(test)]
mod tests {
    use super::super::read::read;
    use super::*;

    fn at(source: &str, room: f64) -> (Flow, Layout) {
        let flow = read(source).expect("flow");
        let back = backs(&flow);
        let l = place(&flow, &back, room);
        (flow, l)
    }

    const RABBIT: &str = "a = Your .NET API | Producer\ne = Exchange | Routes messages\nq = Queue | Holds them safely\n\
c = Consumer | Reads, sends, acks\nd = Dead-letter | Failed messages\no = Opera PMS | XML over TCP/IP\n\
a -> e -> q -> c -> o\nc -> q: ack\nq --> d";

    #[test]
    fn a_wide_page_gets_a_line_with_branches_below() {
        let (_, l) = at(RABBIT, 740.0);
        let s = &l.spots;
        assert!(s[..4]
            .windows(2)
            .all(|p| p[0].right() < p[1].x && p[0].y == p[1].y));
        assert!(s[4].x == s[2].x && s[4].y > s[2].bottom());
        assert!(s[5].x == s[3].x && s[5].y == s[4].y);
        assert!(!l.down);
    }

    #[test]
    fn a_narrow_page_gets_rows() {
        let (_, l) = at(RABBIT, 324.0);
        assert!(l.down);
        assert!(l.spots.iter().all(|s| s.x >= -0.1 && s.right() <= 324.1));
        assert!(l.spots[..4].windows(2).all(|p| p[0].bottom() < p[1].y));
        let (_, few) = at("a -> b -> c", 324.0);
        assert!(!few.down, "three short boxes fit beside each other");
    }

    #[test]
    fn a_long_chain_turns_back_on_a_narrow_page() {
        let (_, l) = at("a -> b -> c -> d -> e -> f", 328.0);
        let s = &l.spots;
        assert!(s[2].x == s[1].x && s[3].x == s[0].x && s[3].y == s[2].y);
        assert!(s.iter().all(|s| s.right() <= 328.1) && s[5].bottom() < 260.0);
        // A circle goes down on the right and up on the left.
        let (_, l) = at("a -> b -> c -> d -> e -> a", 328.0);
        let s = &l.spots;
        assert!(s[2].x == s[1].x && s[4].x == s[0].x && s[4].y == s[2].y);
        assert!(s[3].y > s[2].bottom() && s[3].x > s[0].x && s[3].x < s[1].x);
    }

    #[test]
    fn circles_end() {
        let flow = read("a -> b -> c -> a\nc -> c").expect("flow");
        assert_eq!(backs(&flow), [false, false, true, true]);
        assert_eq!(layers(&flow, &backs(&flow)), [0, 1, 2]);
    }

    #[test]
    fn a_long_line_goes_on_below() {
        let (_, l) = at("a1->a2->a3->a4->a5->a6->a7->a8->a9->a10", 740.0);
        assert!(l.spots.iter().all(|s| s.right() <= 740.0));
        assert!(l.spots[9].y > l.spots[0].bottom());
    }
}
