//! The language of box diagrams, made so small that every model writes it right:
//!
//! ```text
//! api = Your .NET API | Producer | teal
//! queue = Queue | Holds them safely | purple
//! api -> queue -> worker
//! worker -> queue: ack
//! queue --> dead: failed
//! ```
//!
//! `->` is a line, `-->` a dashed one. The way Mermaid writes boxes and arrows is understood too.

use super::super::palette::known;

/// One box.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Node {
    pub id: String,
    pub title: String,
    /// The small line under the title.
    pub small: String,
    /// A name of the palette.
    pub color: &'static str,
}

/// One arrow, between boxes given by their place in the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrow {
    pub from: usize,
    pub to: usize,
    pub label: String,
    pub dashed: bool,
    /// Has a head at both ends.
    pub both: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Flow {
    pub nodes: Vec<Node>,
    pub arrows: Vec<Arrow>,
    /// Asked to run from top to bottom.
    pub down: bool,
}

/// More than this cannot be read on a screen anyway.
const MOST_NODES: usize = 36;
const MOST_ARROWS: usize = 72;

/// Arrows as they may be written, longer ones first. The number says: 0 a line, 1 a dashed one,
/// 2 backwards, 3 both ways, 4 Mermaid's usual arrow, which is dashed only next to plain ones.
const SIGNS: [(&str, u8); 19] = [
    ("<-.->", 3),
    ("<-->", 3),
    ("-.->", 1),
    ("--->", 4),
    ("<->", 3),
    ("==>", 0),
    ("-->", 4),
    ("..>", 1),
    ("- ->", 1),
    ("->>", 0),
    ("->", 0),
    ("=>", 0),
    ("~>", 1),
    ("<--", 5),
    ("<-", 2),
    ("---", 0),
    ("\u{2192}", 0),
    ("\u{21e2}", 1),
    ("\u{2190}", 2),
];

/// A line cut at its arrows: the pieces of text, and the kind of each arrow between them. Text in
/// quotes and brackets is not looked into.
fn cut(line: &str) -> (Vec<&str>, Vec<u8>) {
    let (mut parts, mut kinds) = (Vec::new(), Vec::new());
    let (mut start, mut i) = (0, 0);
    let (mut quote, mut deep) = (false, 0_i32);
    while i < line.len() {
        let rest = &line[i..];
        let Some(c) = rest.chars().next() else { break };
        if !quote && deep <= 0 {
            if let Some((sign, kind)) = SIGNS.iter().find(|(s, _)| rest.starts_with(s)) {
                parts.push(&line[start..i]);
                kinds.push(*kind);
                i += sign.len();
                start = i;
                continue;
            }
        }
        match c {
            '"' => quote = !quote,
            '[' | '(' | '{' if !quote => deep += 1,
            ']' | ')' | '}' if !quote => deep -= 1,
            _ => {}
        }
        i += c.len_utf8();
    }
    parts.push(&line[start..]);
    (parts, kinds)
}

fn clean(text: &str) -> String {
    let t = text.replace("<br/>", " ").replace("<br />", " ");
    let t = t.replace("<br>", " ").replace("\\n", " ").replace("**", "");
    let t = t.trim().trim_matches(['"', '`']).trim();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A box written with brackets: its name and what stands in them.
fn bracket(text: &str) -> Option<(&str, &str)> {
    let open = text.find(['[', '(', '{'])?;
    let name = text[..open].trim();
    let single = !name.is_empty() && !name.contains(char::is_whitespace);
    let inner = text[open..]
        .trim_start_matches(['[', '(', '{', '/', '\\'])
        .trim_end_matches([']', ')', '}', '/', '\\', ' ']);
    single.then_some((name, inner))
}

impl Flow {
    /// The box a word stands for; one that was not described yet gets the word as its title.
    fn node(&mut self, word: &str) -> Option<usize> {
        let word = word.split(":::").next().unwrap_or(word).trim();
        if let Some((id, inner)) = bracket(word) {
            let at = self.named(id)?;
            self.describe(at, inner);
            return Some(at);
        }
        self.named(&clean(word))
    }

    fn named(&mut self, id: &str) -> Option<usize> {
        if id.is_empty() {
            return None;
        }
        let same = |a: &str| a.eq_ignore_ascii_case(id);
        let by_id = self.nodes.iter().position(|n| same(&n.id));
        let found = by_id.or_else(|| self.nodes.iter().position(|n| same(&n.title)));
        if found.is_some() || self.nodes.len() >= MOST_NODES {
            return found;
        }
        self.nodes.push(Node {
            id: id.to_string(),
            title: id.to_string(),
            ..Node::default()
        });
        Some(self.nodes.len() - 1)
    }

    /// Takes `Title | small line | colour` in; the colour may stand anywhere.
    fn describe(&mut self, at: usize, text: &str) {
        let text = text.replace("<br/>", "|").replace("<br>", "|");
        let mut words = Vec::new();
        for field in text.replace("\\n", "|").split('|') {
            let field = clean(field);
            let bare = field.trim_matches(['(', ')', '[', ']']);
            let bare = bare.strip_prefix("color:").unwrap_or(bare);
            if let Some(color) = known(bare).filter(|_| !words.is_empty()) {
                self.nodes[at].color = color;
            } else if !field.is_empty() {
                words.push(field);
            }
        }
        let mut words = words.into_iter();
        if let Some(title) = words.next() {
            self.nodes[at].title = title;
        }
        let small = words.collect::<Vec<_>>().join(", ");
        if !small.is_empty() {
            self.nodes[at].small = small;
        }
    }

    /// `a, b` or `a & b`: several boxes at one end of an arrow.
    fn ends(&mut self, text: &str) -> Vec<usize> {
        let mut out = Vec::new();
        let (mut start, mut deep, mut quote) = (0, 0, false);
        for (i, c) in text.char_indices() {
            match c {
                '"' => quote = !quote,
                '[' | '(' | '{' => deep += 1,
                ']' | ')' | '}' => deep -= 1,
                ',' | '&' if deep == 0 && !quote => {
                    out.extend(self.node(&text[start..i]));
                    start = i + 1;
                }
                _ => {}
            }
        }
        out.extend(self.node(&text[start..]));
        out
    }

    /// A line with arrows. `soft` says that `-->` is meant as the dashed kind.
    fn arrows_of(&mut self, parts: &[&str], kinds: &[u8], soft: bool) {
        let mut before: Vec<usize> = Vec::new();
        // Mermaid can write the words of an arrow in its middle: `a -- yes --> b`.
        let mut waiting = String::new();
        for (i, part) in parts.iter().enumerate() {
            let mut part = part.trim();
            let mut label = std::mem::take(&mut waiting);
            if let Some((inner, rest)) = part.strip_prefix('|').and_then(|p| p.split_once('|')) {
                label = clean(inner);
                part = rest.trim();
            }
            if let Some((own, said)) = part.split_once(" -- ") {
                waiting = clean(said);
                part = own.trim();
            }
            if i + 1 == parts.len() {
                if let Some((own, said)) = after_colon(part) {
                    label = clean(said);
                    part = own;
                }
            }
            let now = self.ends(part);
            if i > 0 {
                let kind = kinds[i - 1];
                for &a in &before {
                    for &b in &now {
                        if self.arrows.len() >= MOST_ARROWS {
                            return;
                        }
                        let back = matches!(kind, 2 | 5);
                        let (from, to) = if back { (b, a) } else { (a, b) };
                        self.arrows.push(Arrow {
                            from,
                            to,
                            label: label.clone(),
                            dashed: kind == 1 || (matches!(kind, 4 | 5) && soft),
                            both: kind == 3,
                        });
                    }
                }
            }
            before = now;
        }
    }
}

/// `b: words` in its two parts, leaving brackets, quotes and addresses alone.
fn after_colon(text: &str) -> Option<(&str, &str)> {
    let from = text.rfind([']', ')', '}']).map_or(0, |i| i + 1);
    let at = from + text[from..].find(':')?;
    let (own, said) = (&text[..at], text[at + 1..].trim());
    (!own.trim().is_empty() && !said.is_empty() && !said.starts_with([':', '/']))
        .then_some((own, said))
}

/// Whether the words ask for a drawing from top to bottom.
fn downwards(words: &str) -> bool {
    let w = words
        .trim()
        .trim_matches([':', '=', ' '])
        .to_ascii_lowercase();
    matches!(
        w.as_str(),
        "down" | "td" | "tb" | "vertical" | "top-down" | "top to bottom"
    )
}

/// Whether they ask for the usual way, from left to right.
fn sideways(words: &str) -> bool {
    let w = words.trim();
    matches!(
        w,
        "" | "right" | "lr" | "rl" | "horizontal" | "left-right" | "left to right" | "row"
    )
}

/// Reads a diagram. `None` when it has no boxes.
pub fn read(source: &str) -> Option<Flow> {
    let mut flow = Flow::default();
    let lines: Vec<&str> = source
        .lines()
        .flat_map(|l| {
            if l.contains('"') {
                vec![l]
            } else {
                l.split(';').collect()
            }
        })
        .map(|l| l.trim().trim_end_matches(';'))
        .filter(|l| !l.is_empty() && !["#", "%%", "//", "```"].iter().any(|c| l.starts_with(c)))
        .collect();
    let plain = lines.iter().any(|l| cut(l).1.contains(&0));
    // Arrows wait until every box is known, so that a name never becomes a second box.
    let mut later = Vec::new();
    for line in lines {
        let low = line.to_ascii_lowercase();
        let first = low.split([' ', ':', '=']).next().unwrap_or_default();
        let rest = low[first.len()..].trim_matches([' ', ':', '=']);
        let (parts, kinds) = cut(line);
        if kinds.is_empty() {
            match first {
                "direction" | "flow" | "flowchart" | "graph" | "layout"
                    if downwards(rest) || sideways(rest) =>
                {
                    flow.down |= downwards(rest);
                    continue;
                }
                "title" | "subgraph" | "end" | "classdef" | "class" | "style" | "linkstyle"
                    if !line.contains(['|', '[', '=']) =>
                {
                    continue;
                }
                "nodes" | "arrows" | "edges" | "boxes" if rest.is_empty() => continue,
                _ => {}
            }
        }
        // `- ` in front makes it an item of a list.
        let line = line.strip_prefix("- ").unwrap_or(line).trim();
        if !kinds.is_empty() {
            let boxed = parts[0].contains('=') && !parts[0].contains(['[', '(']);
            if boxed {
                // `a = Title with -> in it` is a box.
                if let Some((id, text)) = line.split_once('=') {
                    let at = flow.named(&clean(id))?;
                    flow.describe(at, text);
                }
            } else {
                later.push(line);
            }
            continue;
        }
        let split = line.find(['=', ':', '[', '(', '{', '|']);
        match split.map(|i| (i, line.as_bytes()[i])) {
            Some((i, b'=' | b':')) => {
                if let Some(at) = flow.named(&clean(&line[..i])) {
                    let text = line[i + 1..].trim();
                    let text = text
                        .strip_prefix('[')
                        .and_then(|t| t.strip_suffix(']'))
                        .unwrap_or(text);
                    flow.describe(at, text);
                }
            }
            Some((i, b'|')) => {
                if let Some(at) = flow.named(&clean(&line[..i])) {
                    flow.describe(at, line);
                }
            }
            _ => {
                flow.node(line);
            }
        }
    }
    for line in later {
        let (parts, kinds) = cut(line);
        flow.arrows_of(&parts, &kinds, plain);
    }
    flow.color();
    (!flow.nodes.is_empty()).then_some(flow)
}

impl Flow {
    /// Boxes without a colour are grey; when nobody gave any, where it begins is teal, where it
    /// ends grey and what is between purple.
    fn color(&mut self) {
        let none = self.nodes.iter().all(|n| n.color.is_empty());
        for (i, n) in self.nodes.iter_mut().enumerate() {
            if !n.color.is_empty() {
                continue;
            }
            let goes = self.arrows.iter().any(|a| a.from == i && a.to != i);
            let comes = self.arrows.iter().any(|a| a.to == i && a.from != i);
            n.color = match (none, comes, goes) {
                (true, false, true) => "teal",
                (true, true, true) => "purple",
                _ => "grey",
            };
        }
    }

    /// The diagram in words, one arrow a line.
    pub fn told(&self) -> String {
        let name = |i: usize| self.nodes[i].title.as_str();
        let mut out: Vec<String> = Vec::new();
        for a in &self.arrows {
            let sign = if a.both { "\u{2194}" } else { "\u{2192}" };
            let mut line = format!("{} {sign} {}", name(a.from), name(a.to));
            if !a.label.is_empty() {
                line.push_str(&format!(" ({})", a.label));
            }
            out.push(line);
        }
        for (i, n) in self.nodes.iter().enumerate() {
            if !self.arrows.iter().any(|a| a.from == i || a.to == i) {
                out.push(n.title.clone());
            }
        }
        out.join("\n")
    }

    /// The same as sentences for reading aloud.
    pub fn spoken(&self) -> String {
        let told = self.told();
        let lines = told.lines().map(|l| {
            let l = l
                .replace('\u{2192}', "to")
                .replace('\u{2194}', "to and from");
            format!("{}.", l.replace(" (", ", ").replace(')', ""))
        });
        lines.collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_documented_form_is_read() {
        let f = read(
            "api = Your .NET API | Producer | teal\nqueue = Queue | Holds them safely | purple\n\
api -> queue -> worker\nworker -> queue: ack: done, remove it\nqueue --> dead: failed",
        )
        .expect("flow");
        assert_eq!(f.nodes.len(), 4);
        assert_eq!(
            (f.nodes[0].title.as_str(), f.nodes[0].color),
            ("Your .NET API", "teal")
        );
        assert_eq!(f.nodes[1].small, "Holds them safely");
        assert_eq!(f.nodes[2].color, "grey");
        assert_eq!(f.arrows.len(), 4);
        assert_eq!(f.arrows[2].label, "ack: done, remove it");
        assert!(f.arrows[3].dashed && !f.arrows[0].dashed);
        assert!(!f.down);
    }

    #[test]
    fn other_ways_of_writing_it_work_too() {
        let f = read(
            "```\nflowchart TD\nA[\"Start here\"] --> B(Check<br/>twice)\nB -->|yes| C & D\nB -- no --> A;\nstyle A fill:#fff\n",
        )
        .expect("flow");
        assert!(f.down);
        assert_eq!(f.nodes.len(), 4);
        assert_eq!(
            (f.nodes[1].title.as_str(), f.nodes[1].small.as_str()),
            ("Check", "twice")
        );
        assert_eq!(f.arrows.len(), 4);
        assert_eq!(
            (f.arrows[1].label.as_str(), f.arrows[3].label.as_str()),
            ("yes", "no")
        );
        assert!(f.arrows.iter().all(|a| !a.dashed), "only one kind of arrow");
        let list =
            read("- user: User | teal\n- Web server\nuser \u{2192} Web server").expect("flow");
        assert_eq!(list.nodes.len(), 2);
        assert_eq!((list.arrows[0].from, list.arrows[0].to), (0, 1));
        let back = read("a <- b\nc <-> a").expect("flow");
        assert_eq!((back.arrows[0].from, back.arrows[0].to), (1, 0));
        assert!(back.arrows[1].both);
    }

    #[test]
    fn colours_are_given_when_nobody_did() {
        let f = read("a -> b -> c").expect("flow");
        let colors: Vec<_> = f.nodes.iter().map(|n| n.color).collect();
        assert_eq!(colors, ["teal", "purple", "grey"]);
    }

    #[test]
    fn it_can_be_told_in_words() {
        let f = read("a = Shop\nb = Queue\na -> b: order\nc = Alone").expect("flow");
        assert_eq!(f.told(), "Shop \u{2192} Queue (order)\nAlone");
        assert_eq!(f.spoken(), "Shop to Queue, order. Alone.");
        assert!(read("\n# nothing\n").is_none());
    }
}
