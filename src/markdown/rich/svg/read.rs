//! Reads the markup of a drawing, however it was written, into a small tree of allowed parts.
//! What a model often gets wrong is repaired on the way: a bare `&`, tags that never close,
//! values without quotes, a drawing that ends in the middle.

use super::letters::letters;

/// A part of a drawing.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    El(El),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Node>,
}

impl El {
    pub fn get(&self, name: &str) -> Option<&str> {
        let found = self.attrs.iter().find(|(n, _)| n == name);
        found.map(|(_, v)| v.as_str())
    }

    pub fn set(&mut self, name: &str, value: impl Into<String>) {
        let value = value.into();
        match self.attrs.iter_mut().find(|(n, _)| n == name) {
            Some((_, old)) => *old = value,
            None => self.attrs.push((name.to_string(), value)),
        }
    }

    pub fn drop_attr(&mut self, name: &str) {
        self.attrs.retain(|(n, _)| n != name);
    }

    /// A number, also when it is written with `px`.
    pub fn num(&self, name: &str) -> Option<f64> {
        let v = self.get(name)?.trim();
        let v = v.strip_suffix("px").unwrap_or(v).trim();
        v.parse::<f64>().ok().filter(|n| n.is_finite())
    }

    pub fn els(&self) -> impl Iterator<Item = &El> {
        self.kids.iter().filter_map(|k| match k {
            Node::El(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    /// The words in it.
    pub fn words(&self) -> String {
        let mut out = String::new();
        for k in &self.kids {
            match k {
                Node::Text(t) => out.push_str(t),
                Node::El(e) => out.push_str(&e.words()),
            }
        }
        out
    }
}

/// Longest source that is drawn, deepest nesting and most parts.
const MOST_BYTES: usize = 400_000;
const MOST_DEEP: usize = 48;
const MOST_PARTS: usize = 6000;

/// Shapes, which hold nothing but a name, a description or a movement.
const LEAVES: [&str; 10] = [
    "rect", "circle", "ellipse", "line", "polyline", "polygon", "path", "stop", "use", "image",
];
const IN_LEAF: [&str; 6] = [
    "title",
    "desc",
    "animate",
    "animateTransform",
    "animateMotion",
    "set",
];
const REST: [&str; 26] = [
    "svg",
    "g",
    "a",
    "defs",
    "text",
    "tspan",
    "textPath",
    "marker",
    "linearGradient",
    "radialGradient",
    "pattern",
    "clipPath",
    "mask",
    "symbol",
    "style",
    "filter",
    "feGaussianBlur",
    "feOffset",
    "feMerge",
    "feMergeNode",
    "feDropShadow",
    "feFlood",
    "feComposite",
    "feBlend",
    "feColorMatrix",
    "foreignObject",
];

/// The proper spelling of an allowed part.
fn allowed(name: &str) -> Option<&'static str> {
    let all = LEAVES.iter().chain(&IN_LEAF).chain(&REST);
    all.copied().find(|n| n.eq_ignore_ascii_case(name))
}

/// The proper spelling of an attribute; `None` when it has no place in a picture.
fn attribute(name: &str, value: &str) -> Option<String> {
    let name = name.strip_prefix("xlink:").unwrap_or(name);
    let mut chars = name.chars();
    let good = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let low = name.to_ascii_lowercase();
    if !good || low.starts_with("on") || low == "xmlns" {
        return None;
    }
    let v = value.trim().to_ascii_lowercase();
    if low == "href" && !(v.starts_with('#') || v.starts_with("data:image/")) {
        return None;
    }
    if v.contains("javascript:") || v.contains("url(http") || v.contains("url(//") {
        return None;
    }
    let proper = [
        "viewBox",
        "preserveAspectRatio",
        "refX",
        "refY",
        "markerWidth",
        "markerHeight",
        "markerUnits",
        "gradientUnits",
        "gradientTransform",
        "patternUnits",
        "patternTransform",
        "clipPathUnits",
        "maskUnits",
        "stdDeviation",
        "attributeName",
        "repeatCount",
        "textLength",
        "lengthAdjust",
        "startOffset",
    ];
    let known = proper.iter().find(|p| p.eq_ignore_ascii_case(name));
    Some(known.map_or_else(|| name.to_string(), ToString::to_string))
}

/// A tag's name, its attributes, and whether it closes itself. `None` when it is cut off.
type Tag<'a> = (&'a str, Vec<(String, String)>, bool);

/// Reads a tag from behind its `<`; also gives what follows it.
fn tag(text: &str) -> Option<(Tag<'_>, &str)> {
    let end = text.find(|c: char| c.is_whitespace() || c == '>' || c == '/')?;
    let (name, mut rest) = text.split_at(end);
    let mut attrs: Vec<(String, String)> = Vec::new();
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix("/>") {
            return Some(((name, attrs, true), after));
        }
        if let Some(after) = rest.strip_prefix('>') {
            return Some(((name, attrs, false), after));
        }
        if rest.starts_with(['/', '"', '\'', '=']) {
            rest = &rest[1..];
            continue;
        }
        let end = rest.find(|c: char| c.is_whitespace() || "=>/\"'".contains(c))?;
        let key = &rest[..end];
        rest = rest[end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''));
            if let Some(q) = quote {
                let end = after[1..].find(q)?;
                value = &after[1..=end];
                rest = &after[end + 2..];
            } else {
                let end = after.find(|c: char| c.is_whitespace() || c == '>')?;
                let end = if after[..end].ends_with('/') && after[end..].starts_with('>') {
                    end - 1
                } else {
                    end
                };
                (value, rest) = after.split_at(end);
            }
        }
        if let Some(key) = attribute(key, value) {
            // The same one twice would make the whole drawing unreadable.
            if !attrs.iter().any(|(k, _)| *k == key) {
                attrs.push((key, letters(value)));
            }
        }
    }
}

/// The open parts, from the drawing itself inwards. A part that is not allowed is kept as `None`
/// so that its end is found, while its content goes to the part around it.
struct Tree {
    open: Vec<El>,
    parts: usize,
}

impl Tree {
    fn close(&mut self) {
        if self.open.len() > 1 {
            if let (Some(done), Some(around)) = (self.open.pop(), self.open.last_mut()) {
                around.kids.push(Node::El(done));
            }
        }
    }

    fn top(&self) -> &str {
        self.open.last().map_or("", |e| e.name.as_str())
    }

    /// Ends shapes and words that were never closed before `next` begins.
    fn make_way(&mut self, next: &str) {
        while (LEAVES.contains(&self.top()) && !IN_LEAF.contains(&next))
            || (matches!(self.top(), "text" | "tspan" | "textPath")
                && !matches!(next, "tspan" | "textPath" | "a" | "title")
                && !IN_LEAF.contains(&next))
        {
            self.close();
        }
    }
}

/// The drawing in `source`, if there is one.
pub fn read(source: &str) -> Option<El> {
    let start = find(source, "<svg")?;
    let mut rest = &source[start..];
    if rest.len() > MOST_BYTES {
        return None;
    }
    let mut tree = Tree {
        open: Vec::new(),
        parts: 0,
    };
    while let Some(at) = rest.find('<') {
        let (before, after) = rest.split_at(at);
        if let Some(e) = tree.open.last_mut() {
            if !before.is_empty() {
                e.kids.push(Node::Text(letters(before)));
            }
        }
        let after = &after[1..];
        if let Some(note) = after.strip_prefix("!--") {
            rest = note.find("-->").map_or("", |e| &note[e + 3..]);
        } else if let Some(raw) = after.strip_prefix("![CDATA[") {
            let end = raw.find("]]>").unwrap_or(raw.len());
            if let Some(e) = tree.open.last_mut() {
                e.kids.push(Node::Text(raw[..end].to_string()));
            }
            rest = raw.get(end + 3..).unwrap_or("");
        } else if after.starts_with(['!', '?']) {
            rest = after.find('>').map_or("", |e| &after[e + 1..]);
        } else if let Some(name) = after.strip_prefix('/') {
            let end = name.find('>').unwrap_or(name.len());
            let closes = name[..end].trim();
            if let Some(i) = tree
                .open
                .iter()
                .rposition(|e| e.name.eq_ignore_ascii_case(closes))
            {
                if i == 0 {
                    break;
                }
                while tree.open.len() > i {
                    tree.close();
                }
            }
            rest = name.get(end + 1..).unwrap_or("");
        } else if after.starts_with(|c: char| c.is_ascii_alphabetic()) {
            // A tag that is cut off ends the drawing.
            let Some(((name, attrs, closed), next)) = tag(after) else {
                break;
            };
            rest = next;
            if name.eq_ignore_ascii_case("script") {
                rest = find(rest, "</script").map_or("", |e| &rest[e..]);
                continue;
            }
            // Parts of a page inside a drawing: only their words are kept.
            let Some(name) = allowed(name) else { continue };
            tree.parts += 1;
            if tree.parts > MOST_PARTS || tree.open.len() > MOST_DEEP {
                return None;
            }
            tree.make_way(name);
            let mut el = El {
                name: name.to_string(),
                attrs,
                kids: Vec::new(),
            };
            if name == "style" {
                let end = find(rest, "</style").unwrap_or(rest.len());
                let raw = rest[..end].replace("<![CDATA[", "").replace("]]>", "");
                if !closed {
                    el.kids.push(Node::Text(raw));
                    rest = &rest[end..];
                }
            }
            tree.open.push(el);
            if closed {
                tree.close();
            }
        } else {
            if let Some(e) = tree.open.last_mut() {
                e.kids.push(Node::Text("<".into()));
            }
            rest = after;
        }
    }
    // Words that were never closed are still words.
    if let Some(e) = tree.open.last_mut().filter(|_| !rest.contains('<')) {
        e.kids.push(Node::Text(letters(rest.trim_end())));
    }
    while tree.open.len() > 1 {
        tree.close();
    }
    let root = tree.open.pop()?;
    drawn(&root).then_some(root)
}

/// Where a tag begins, in capital or small letters.
fn find(text: &str, tag: &str) -> Option<usize> {
    text.char_indices().map(|(i, _)| i).find(|i| {
        text.as_bytes()
            .get(*i..i + tag.len())
            .is_some_and(|b| b.eq_ignore_ascii_case(tag.as_bytes()))
    })
}

/// Whether anything can be seen in it.
fn drawn(el: &El) -> bool {
    el.els().any(|e| match e.name.as_str() {
        "defs" | "style" | "title" | "desc" => false,
        "g" | "a" | "svg" | "symbol" => drawn(e),
        "text" | "foreignObject" => !e.words().trim().is_empty(),
        _ => true,
    })
}

/// The tree as a picture file.
pub fn write(el: &El, out: &mut String) {
    // Links lead nowhere from a picture.
    let name = if el.name == "a" { "g" } else { &el.name };
    out.push('<');
    out.push_str(name);
    for (k, v) in &el.attrs {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        escape(v, out);
        out.push('"');
    }
    if el.kids.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for k in &el.kids {
        match k {
            Node::Text(t) => escape(t, out),
            Node::El(e) => write(e, out),
        }
    }
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}

pub fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn again(source: &str) -> String {
        let mut out = String::new();
        write(&read(source).expect("drawing"), &mut out);
        out
    }

    #[test]
    fn usual_mistakes_are_repaired() {
        let bad = "Here: <svg viewbox='0 0 10 10'><rect x=1 y=2 width=3 height=4><text x=\"1\">R&D &rarr; <b>now</b></text><circle r=\"2\"/>";
        assert_eq!(
            again(bad),
            "<svg viewBox=\"0 0 10 10\"><rect x=\"1\" y=\"2\" width=\"3\" height=\"4\"/>\
<text x=\"1\">R&amp;D \u{2192} now</text><circle r=\"2\"/></svg>"
        );
        // Written only in part.
        assert_eq!(
            again("<svg><g><rect width=\"5\"/><path d=\"M0 0 L"),
            "<svg><g><rect width=\"5\"/></g></svg>"
        );
        assert_eq!(
            again("<svg><rect x=\"1\" x=\"2\"/></g></svg> after"),
            "<svg><rect x=\"1\"/></svg>"
        );
    }

    #[test]
    fn nothing_that_acts_or_loads_is_kept() {
        let out = again(
            "<svg onload=\"steal()\"><script>steal()</script><rect onclick='x()' width='3'/>\
<image href=\"https://spy.example/a.png\"/><a href=\"javascript:x()\"><text>go</text></a>\
<rect fill=\"url(https://spy.example/x)\"/><iframe src=\"https://spy.example\"></iframe></svg>",
        );
        for bad in ["steal", "onclick", "spy", "javascript", "iframe", "<a"] {
            assert!(!out.contains(bad), "{bad} in {out}");
        }
        assert!(out.contains("go"));
    }

    #[test]
    fn no_drawing_is_no_drawing() {
        assert!(read("just words").is_none());
        assert!(read("<svg viewBox=\"0 0 1 1\"></svg>").is_none());
        assert!(read(&format!("<svg>{}", "<g>".repeat(500))).is_none());
        assert_eq!(
            letters("a & b &amp; &#169; &nope;"),
            "a & b & \u{a9} &nope;"
        );
    }
}
