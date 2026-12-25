//! Chains and circles in two columns.

use super::super::face::{face, height, label_size, longest, Face, LEAST_W};
use super::super::read::Flow;
use super::{Layout, Spot};

/// A long chain, or a circle, in two columns: a narrow page then shows it in half the height.
/// The chain turns back in every second row, so all its arrows are short and straight.
pub fn pairs(flow: &Flow, layers: &[Vec<usize>], room: f64) -> Option<Layout> {
    let n = flow.nodes.len();
    let chain: Vec<usize> = layers.iter().map(|l| l[0]).collect();
    if chain.len() != n {
        return None;
    }
    let step = |k: usize| (chain[k], chain[(k + 1) % n]);
    let count = |s: (usize, usize)| flow.arrows.iter().filter(|a| (a.from, a.to) == s).count();
    let circle = n > 3 && flow.arrows.len() == n && count(step(n - 1)) == 1;
    let calm = (0..n - 1).all(|k| count(step(k)) == 1);
    if !calm || !(circle || n > 4 && flow.arrows.len() == n - 1) {
        return None;
    }
    let lines = n.div_ceil(2);
    let cell = |k: usize| match k {
        _ if !circle => (k / 2, (k / 2 + k) % 2),
        0 => (0, 0),
        _ if k <= n / 2 => (k - 1, 1),
        _ if k == lines => (k - 1, 0),
        _ => (n - k, 0),
    };
    let mut table: Vec<Vec<(usize, usize)>> = vec![Vec::new(); lines];
    for (k, i) in chain.iter().enumerate() {
        table[cell(k).0].push((cell(k).1, *i));
    }
    let words = |a: &[(usize, usize)], b: &[(usize, usize)]| {
        let has = |l: &[(usize, usize)], i: usize| l.iter().any(|(_, x)| *x == i);
        let here = flow.arrows.iter();
        let here =
            here.filter(|r| has(a, r.from) && has(b, r.to) || has(b, r.from) && has(a, r.to));
        let sizes = here.map(|r| label_size(&r.label));
        sizes.fold((0.0, 0.0), |m, s| (f64::max(m.0, s.0), f64::max(m.1, s.1)))
    };
    let gap = table
        .iter()
        .map(|l| words(l, l).0 + 24.0)
        .fold(30.0, f64::max);
    let w = (room - gap) / 2.0;
    let word = (0..n).map(|i| longest(flow, i)).fold(LEAST_W, f64::max);
    if w < word + 12.0 {
        return None;
    }
    let faces: Vec<Face> = (0..n).map(|i| face(flow, i, w)).collect();
    let mut spots = vec![Spot::default(); n];
    let mut y = 0.0;
    for (r, line) in table.iter().enumerate() {
        let h = line
            .iter()
            .map(|(_, i)| height(&faces[*i]))
            .fold(0.0, f64::max);
        for (c, i) in line {
            // The lowest box of a circle stands in the middle.
            let middle = circle && line.len() == 1;
            let x = if middle {
                (room - w) / 2.0
            } else {
                *c as f64 * (w + gap)
            };
            spots[*i] = Spot { x, y, w, h };
        }
        let below = table.get(r + 1).map_or(0.0, |l| words(line, l).1);
        y += h + f64::max(30.0, below + 14.0);
    }
    Some(Layout {
        spots,
        faces,
        down: false,
    })
}
