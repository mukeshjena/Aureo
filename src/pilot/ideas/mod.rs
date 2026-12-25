//! What Pilot's page suggests to ask. The model writes several boards at once, so most pulls show
//! a new one without a request; until then a mix of the built-in ones stands in.

mod pool;
mod read;

use serde::{Deserialize, Serialize};

pub use read::parse;

/// Suggestions on a board: fewer look empty, more are not read.
const LEAST: usize = 5;
const MOST: usize = 10;
/// Boards the model writes with one request.
const BOARDS: usize = 3;
/// Suggestions remembered, so they do not come back soon.
const SEEN: usize = 60;
/// Longer ones do not fit a card.
const LONGEST: usize = 90;
/// Colours closer than this look the same.
const APART: u64 = 45;

/// Names of icons a suggestion may carry.
pub const ICONS: [&str; 24] = [
    "search", "globe", "bulb", "chart", "sun", "moon", "music", "map", "clock", "bell", "camera",
    "play", "phone", "bolt", "chat", "code", "app", "picture", "file", "folder", "list", "speaker",
    "star", "download",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// Answered at once.
    Ask,
    /// Made in the background.
    Make,
    /// Done on the phone.
    Phone,
}

/// How much room a suggestion takes in a bento.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Size {
    #[default]
    Small,
    /// Both columns.
    Wide,
    /// One column, as high as two small ones; on the left or on the right.
    Tall,
    TallRight,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Idea {
    pub kind: Kind,
    /// One of `ICONS`, or anything else for the icon of the kind.
    pub icon: String,
    pub text: String,
    #[serde(default)]
    pub size: Size,
}

/// How a part of a board is drawn. The model puts boards together out of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Shape {
    /// One large card.
    Hero,
    /// Two coloured cards beside each other.
    Duo,
    /// One tall card, two small ones beside it.
    Mosaic,
    /// Cards of different sizes that fill two columns.
    Bento,
    /// Two by two.
    Grid,
    /// Tall cards to swipe through.
    Rail,
    /// Lines below each other.
    List,
    /// Small ones that flow.
    Chips,
}

/// Each shape with the word the model uses for it, and how many suggestions it holds.
pub const SHAPES: [(Shape, &str, usize, usize); 8] = [
    (Shape::Hero, "hero", 1, 1),
    (Shape::Duo, "duo", 2, 2),
    (Shape::Mosaic, "mosaic", 3, 3),
    (Shape::Bento, "bento", 4, 7),
    (Shape::Grid, "grid", 4, 4),
    (Shape::Rail, "rail", 3, 5),
    (Shape::List, "list", 2, 4),
    (Shape::Chips, "chips", 3, 5),
];

impl Shape {
    fn holds(self) -> (usize, usize) {
        let own = SHAPES.iter().find(|(s, ..)| *s == self);
        own.map_or((1, 1), |(_, _, least, most)| (*least, *most))
    }

    /// The shape for so many when the wanted one does not hold them.
    fn fitting(n: usize) -> Self {
        match n {
            1 => Self::Hero,
            2 => Self::Duo,
            3 => Self::Mosaic,
            4 => Self::Grid,
            _ => Self::Rail,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub shape: Shape,
    /// A small heading, or nothing.
    pub title: String,
    pub ideas: Vec<Idea>,
}

/// What is on the page at one time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub title: String,
    /// A short line below the title.
    pub line: String,
    /// Its two colours, as angles.
    pub hues: (u64, u64),
    pub blocks: Vec<Block>,
}

impl Board {
    fn ideas(&self) -> impl Iterator<Item = &Idea> {
        self.blocks.iter().flat_map(|b| &b.ideas)
    }

    fn shapes(&self) -> Vec<Shape> {
        self.blocks.iter().map(|b| b.shape).collect()
    }

    /// Gives every block a shape that holds what is in it. `false` when too little is left.
    fn settle(&mut self) -> bool {
        self.blocks.retain(|b| !b.ideas.is_empty());
        for b in &mut self.blocks {
            let (least, most) = b.shape.holds();
            if b.ideas.len() < least {
                b.shape = Shape::fitting(b.ideas.len());
            }
            b.ideas.truncate(most);
            if b.shape == Shape::Bento {
                pack(&mut b.ideas);
            }
        }
        self.blocks.len() > 1 && self.ideas().count() >= LEAST
    }
}

/// Changes the sizes where needed, so the cards fill their two columns without a gap.
fn pack(ideas: &mut [Idea]) {
    let (mut at, mut right) = (0, false);
    while at < ideas.len() {
        let left = ideas.len() - at;
        let (size, takes) = match ideas[at].size {
            Size::Tall | Size::TallRight if left > 2 => (Size::Tall, 3),
            Size::Wide => (Size::Wide, 1),
            _ if left > 1 => (Size::Small, 2),
            _ => (Size::Wide, 1),
        };
        for i in &mut ideas[at..at + takes] {
            i.size = Size::Small;
        }
        ideas[at].size = match size {
            // Tall ones stand on the one side and then on the other.
            Size::Tall if right => Size::TallRight,
            other => other,
        };
        right ^= size == Size::Tall;
        at += takes;
    }
}

fn far(a: u64, b: u64) -> u64 {
    let d = a.abs_diff(b) % 360;
    d.min(360 - d)
}

/// The board on the page, those that follow, and what was there before.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    pub board: Board,
    /// Counts the boards, so each one comes in anew.
    pub turn: u32,
    /// The part of the day all this is for.
    pub part: String,
    next: Vec<Board>,
    seen: Vec<String>,
}

fn same(a: &str, b: &str) -> bool {
    let plain = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    plain(a) == plain(b)
}

impl Stock {
    /// Boards of another part of the day are of no use any more.
    pub fn at(&mut self, part: &str) {
        if self.part != part {
            self.next.clear();
            self.part = part.to_string();
        }
    }

    /// Shows the next board, which looks different from the last one. `dice` is any number; it
    /// decides what the model has not.
    pub fn turn(&mut self, dice: u64) {
        let last = std::mem::take(&mut self.board);
        self.board = match self.next.is_empty() {
            true => pool::mix(&self.part, &self.seen, &last.shapes(), dice),
            false => self.next.remove(0),
        };
        if self.board.shapes() == last.shapes() {
            self.board.blocks.reverse();
        }
        if self.turn > 0 && far(self.board.hues.0, last.hues.0) < APART {
            let (a, b) = self.board.hues;
            self.board.hues = ((a + 2 * APART) % 360, (b + 2 * APART) % 360);
        }
        self.turn = self.turn.wrapping_add(1);
        let shown: Vec<String> = self.board.ideas().map(|i| i.text.clone()).collect();
        self.seen.extend(shown);
        let old = self.seen.len().saturating_sub(SEEN);
        self.seen.drain(..old);
    }

    /// Nothing is left for the next pull.
    pub fn needs(&self) -> bool {
        self.next.is_empty()
    }

    /// Takes in what the model wrote for `part`, without what was there lately.
    pub fn add(&mut self, part: &str, boards: Vec<Board>) {
        if part != self.part {
            return;
        }
        for mut b in boards {
            for block in &mut b.blocks {
                let new = |i: &Idea| !self.seen.iter().any(|s| same(s, &i.text));
                block.ideas.retain(new);
            }
            if b.settle() {
                self.next.push(b);
            }
        }
    }

    /// The request for more boards. `lately` is what the person asked Pilot before.
    pub fn prompt(&self, day: &str, lately: &[String]) -> String {
        let list = |all: &[String]| all.join("; ");
        let shapes: Vec<String> = SHAPES
            .iter()
            .map(|(_, word, least, most)| match least == most {
                true => format!("{word} ({least})"),
                false => format!("{word} ({least}-{most})"),
            })
            .collect();
        let mut said = format!(
            "You design the start screen of Pilot, a voice assistant on an Android phone. Make \
{BOARDS} screens that differ in mood, colours and layout. It is {day}, {part}. Output only these \
lines, fields separated by |, nothing else:\n\
S|first colour|second colour|heading of 2 to 5 words|one friendly line of up to 9 words\n\
B|shape|small heading of 1 to 3 words, or empty\n\
A|icon|something to ask: facts, news, prices, advice, ideas, learning\n\
M|icon|something it makes in the background: a small app or game, PDF, slides, sheet, web page\n\
P|icon|something it does on the phone: alarm, timer, music, video, maps, torch, brightness, \
opening an app\n\
Each screen is one S line, then 2 or 3 blocks: a B line followed by its A, M and P lines. A \
screen has 6 to 9 of those and all three kinds. Colours are hues from 0 to 359 that look good \
together and suit the mood and the time of day. Shapes, with how many lines they hold: {shapes}. \
In a bento every line gets a size at its end, as in A|icon|text|wide: small, wide or tall, mixed \
well. Use a bento on most screens. Never use the same order of shapes twice.\n\
Write each A, M and P as the person would say it, complete, in 3 to 9 words, specific and \
surprising, across very different subjects. No names of people, no blanks to fill in, and nothing \
that calls, sends, buys, pays or deletes. Icon is one of: {icons}.",
            part = self.part,
            shapes = shapes.join(", "),
            icons = ICONS.join(", "),
        );
        if !lately.is_empty() {
            said += &format!(
                "\nThe person asked these lately; let about a third suit the same interests, \
without repeating them: {}",
                list(lately)
            );
        }
        if !self.seen.is_empty() {
            let from = self.seen.len().saturating_sub(24);
            said += &format!(
                "\nDo not write any of these again: {}",
                list(&self.seen[from..])
            );
        }
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(mark: &str) -> String {
        format!(
            "Here you go:\nS|210|280|Slow {mark}|Take your time\nB|hero|\nA|Music|{mark} one\n\
B|grid|Make\nM|app|{mark} two\nM|file|{mark} three\nP|clock|{mark} four\nP|map|{mark} five\n\
P|map|{mark} five\nA|sun|Tell me about [topic]\nB|rail|Odd\nA|bulb|{mark} six\nP|clock\n"
        )
    }

    #[test]
    fn boards_are_read_and_odd_lines_left_out() {
        let said = reply("one") + &reply("two") + "S|1|2|Half|x\nB|list|\nA|x|only this";
        let all = parse(&said, true);
        assert_eq!(all.len(), 2);
        assert_eq!(
            (all[0].title.as_str(), all[0].hues),
            ("Slow one", (210, 280))
        );
        // The last block has one suggestion only, so it is no rail.
        assert_eq!(all[0].shapes(), [Shape::Hero, Shape::Grid, Shape::Hero]);
        assert_eq!(
            (all[0].ideas().count(), all[0].line.as_str()),
            (6, "Take your time")
        );
        assert!(parse("no boards here\nA|x|lost", true).is_empty());
        // The board that is still being written has to wait.
        assert_eq!(parse(&(reply("one") + &reply("two")), false).len(), 1);
        let odd = parse(&reply("one").replace("210|280", "blue|999"), true);
        assert!(odd[0].hues.0 < 360 && odd[0].hues.1 == 279);
    }

    #[test]
    fn a_bento_has_no_gaps() {
        let sizes = [Size::Small, Size::Wide, Size::Tall];
        for code in 0..3usize.pow(7) {
            let n = 4 + code % 4;
            let mut ideas: Vec<Idea> = (0..n)
                .map(|i| Idea {
                    kind: Kind::Ask,
                    icon: String::new(),
                    text: i.to_string(),
                    size: sizes[code / 3usize.pow(i as u32) % 3],
                })
                .collect();
            pack(&mut ideas);
            // What stands beside a tall one is small, and small ones come in pairs.
            let mut at = 0;
            while at < n {
                let small = |i: usize| ideas.get(i).is_some_and(|x| x.size == Size::Small);
                at += match ideas[at].size {
                    Size::Wide => 1,
                    Size::Small => {
                        assert!(small(at + 1), "{ideas:?}");
                        2
                    }
                    Size::Tall | Size::TallRight => {
                        assert!(small(at + 1) && small(at + 2), "{ideas:?}");
                        3
                    }
                };
            }
        }
        let said = reply("one")
            .replace("|grid|", "|bento|")
            .replace("one two", "one two|tall");
        let got = parse(&said, true);
        assert_eq!(got[0].blocks[1].ideas[0].size, Size::Tall);
    }

    #[test]
    fn every_turn_looks_and_reads_differently() {
        let mut s = Stock::default();
        s.at("morning");
        let mut last = Stock::default();
        for dice in 0..60u64 {
            s.turn(dice.wrapping_mul(7_919));
            let count = s.board.ideas().count();
            assert!((LEAST..=MOST).contains(&count), "{dice}");
            for k in [Kind::Ask, Kind::Make, Kind::Phone] {
                assert!(s.board.ideas().any(|i| i.kind == k), "{dice}");
            }
            for b in &s.board.blocks {
                let (least, most) = b.shape.holds();
                assert!((least..=most).contains(&b.ideas.len()), "{dice} {b:?}");
            }
            if s.turn > 1 {
                assert_ne!(s.board.shapes(), last.board.shapes());
                assert!(!s.board.ideas().any(|i| last.board.ideas().any(|o| o == i)));
                assert!(far(s.board.hues.0, last.board.hues.0) >= APART);
            }
            assert!(s.seen.len() <= SEEN);
            last = s.clone();
        }
    }

    #[test]
    fn written_boards_come_first_and_only_for_their_time() {
        let mut s = Stock::default();
        s.at("morning");
        s.turn(3);
        assert!(s.needs());
        s.add("evening", parse(&reply("late"), true));
        assert!(s.needs());
        s.add("morning", parse(&reply("early"), true));
        assert!(!s.needs());
        s.turn(4);
        assert_eq!(s.board.title, "Slow early");
        // What was on the page is not taken again.
        s.add("morning", parse(&reply("early"), true));
        assert!(s.needs());
        s.add("morning", parse(&reply("next"), true));
        s.at("evening");
        assert!(s.needs());
    }

    #[test]
    fn the_request_tells_what_to_leave_out() {
        let mut s = Stock::default();
        s.at("morning");
        s.turn(3);
        let said = s.prompt("Friday", &["Play jazz".into()]);
        let first = s.board.ideas().next().expect("one").text.clone();
        assert!(said.contains(&first) && said.contains("Play jazz"));
        assert!(said.contains("Friday, morning") && said.contains("rail (3-5)"));
        assert!(!Stock::default().prompt("Friday", &[]).contains("lately"));
    }
}
