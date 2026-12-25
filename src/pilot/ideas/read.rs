//! Reads what the model wrote.

use super::{same, Block, Board, Idea, Kind, Shape, Size, LONGEST, MOST, SHAPES};

/// Reads the boards out of a reply. Lines that are something else are passed over. While the
/// reply is still being written, the last board is left out.
pub fn parse(reply: &str, finished: bool) -> Vec<Board> {
    let mut all: Vec<Board> = Vec::new();
    let clean = |s: &str| s.trim_matches(['"', '*', ' ']).to_string();
    for line in reply.lines() {
        let f: Vec<&str> = line.trim().split('|').map(str::trim).collect();
        let kind = match f.as_slice() {
            ["S", a, b, title, rest @ ..] if !title.is_empty() => {
                let hue = |s: &str| s.parse::<u64>().ok().map(|h| h % 360);
                let first = hue(a).unwrap_or(title.len() as u64 * 47 % 360);
                all.push(Board {
                    title: clean(title),
                    line: rest.first().map(|l| clean(l)).unwrap_or_default(),
                    hues: (first, hue(b).unwrap_or((first + 60) % 360)),
                    blocks: Vec::new(),
                });
                continue;
            }
            ["B", shape, rest @ ..] => {
                let word = shape.to_lowercase();
                let known = SHAPES.iter().find(|(_, w, ..)| *w == word);
                if let Some(board) = all.last_mut() {
                    board.blocks.push(Block {
                        shape: known.map_or(Shape::List, |k| k.0),
                        title: rest.first().map(|t| clean(t)).unwrap_or_default(),
                        ideas: Vec::new(),
                    });
                }
                continue;
            }
            ["A", ..] => Kind::Ask,
            ["M", ..] => Kind::Make,
            ["P", ..] => Kind::Phone,
            _ => continue,
        };
        let (Some(board), [_, icon, text, rest @ ..]) = (all.last_mut(), f.as_slice()) else {
            continue;
        };
        let full = board.ideas().count() >= MOST;
        let odd = text.is_empty() || text.chars().count() > LONGEST || text.contains(['[', '<']);
        if full || odd || board.ideas().any(|i| same(&i.text, text)) {
            continue;
        }
        if let Some(block) = board.blocks.last_mut() {
            block.ideas.push(Idea {
                kind,
                icon: icon.to_lowercase(),
                text: clean(text),
                size: match rest.first().map(|s| s.to_lowercase()).as_deref() {
                    Some("wide") => Size::Wide,
                    Some("tall") => Size::Tall,
                    _ => Size::Small,
                },
            });
        }
    }
    if !finished {
        all.pop();
    }
    all.retain_mut(Board::settle);
    all
}
