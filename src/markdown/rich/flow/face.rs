//! The words in a box and beside an arrow: how wide they are and how they are broken into lines.

use super::super::svg::bounds::width;
use super::super::svg::wrap;
use super::read::Flow;

/// Sizes of the letters, and the height of their lines.
pub const TITLE: f64 = 14.0;
pub const SMALL: f64 = 12.0;
pub const TITLE_LINE: f64 = 18.0;
pub const SMALL_LINE: f64 = 16.0;
/// Space in a box beside and above its words.
const PAD_X: f64 = 10.0;
const PAD_Y: f64 = 11.0;
pub const LEAST_W: f64 = 84.0;
const MOST_W: f64 = 176.0;
const LEAST_H: f64 = 44.0;
/// Size of the words beside arrows.
pub const LABEL: f64 = 12.0;
pub const LABEL_LINE: f64 = 15.0;
/// Widest line of words beside an arrow.
pub const LABEL_W: f64 = 116.0;

/// The words of a box in lines.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Face {
    pub title: Vec<String>,
    pub small: Vec<String>,
}

/// The width a box would like for its words.
pub fn wish(flow: &Flow, i: usize) -> f64 {
    let n = &flow.nodes[i];
    let w = width(&n.title, TITLE, true).max(width(&n.small, SMALL, false));
    (w + 2.0 * PAD_X).clamp(LEAST_W, MOST_W)
}

/// The width of the longest word in a box.
pub fn longest(flow: &Flow, i: usize) -> f64 {
    let n = &flow.nodes[i];
    let of = |t: &str, size: f64, bold: bool| {
        let words = t.split_whitespace().map(|w| width(w, size, bold));
        words.fold(0.0, f64::max)
    };
    of(&n.title, TITLE, true).max(of(&n.small, SMALL, false))
}

pub fn face(flow: &Flow, i: usize, w: f64) -> Face {
    let n = &flow.nodes[i];
    // A long word may come nearer to the edge before it is broken.
    let long = longest(flow, i).min(w - 10.0);
    let room = (w - 2.0 * PAD_X).max(long);
    Face {
        title: wrap(&n.title, room, TITLE, true, 3),
        small: if n.small.is_empty() {
            Vec::new()
        } else {
            wrap(&n.small, room, SMALL, false, 3)
        },
    }
}

pub fn height(f: &Face) -> f64 {
    let words = f.title.len() as f64 * TITLE_LINE + f.small.len() as f64 * SMALL_LINE;
    (words + 2.0 * PAD_Y).max(LEAST_H)
}

/// The room words beside an arrow need, as width and height.
pub fn label_size(label: &str) -> (f64, f64) {
    let lines = wrap(label, LABEL_W, LABEL, false, 3);
    let w = lines
        .iter()
        .map(|l| width(l, LABEL, false))
        .fold(0.0, f64::max);
    (w, lines.len() as f64 * LABEL_LINE)
}

#[cfg(test)]
mod tests {
    use super::super::read::read;
    use super::*;

    #[test]
    fn a_box_as_wide_as_its_words_does_not_break_them() {
        let flow = read("a = Consumer | Reads, sends, acks\na -> b").expect("flow");
        let f = face(&flow, 0, wish(&flow, 0));
        assert_eq!((f.title.len(), f.small.len()), (1, 1));
        // A single word goes nearer to the edge instead of losing its last letters.
        let flow = read("a = Notification\na -> b").expect("flow");
        assert_eq!(face(&flow, 0, longest(&flow, 0) + 12.0).title.len(), 1);
    }
}
