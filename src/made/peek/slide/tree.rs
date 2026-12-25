//! An XML file as a tree, for files in which it matters what stands inside what.

use super::super::office::{plain, tags, value};

/// Deeper than any real file goes; what is below is left out.
const DEEP: usize = 120;

#[derive(Debug, Default)]
pub struct Node {
    tag: String,
    pub text: String,
    pub kids: Vec<Node>,
}

impl Node {
    /// The whole file; its outermost tag is the only kid.
    pub fn read(xml: &str) -> Self {
        let mut open = vec![Self::default()];
        let mut skipped = 0;
        for (tag, words) in tags(xml) {
            if tag.starts_with(['?', '!']) {
                continue;
            }
            if tag.starts_with('/') {
                if skipped > 0 {
                    skipped -= 1;
                } else if open.len() > 1 {
                    close(&mut open);
                }
                continue;
            }
            let alone = tag.ends_with('/');
            if open.len() > DEEP {
                skipped += usize::from(!alone);
                continue;
            }
            open.push(Self {
                tag: tag.trim_end_matches('/').to_string(),
                text: if alone { String::new() } else { plain(words) },
                kids: Vec::new(),
            });
            if alone {
                close(&mut open);
            }
        }
        while open.len() > 1 {
            close(&mut open);
        }
        open.pop().unwrap_or_default()
    }

    /// Its name without the set it is from.
    pub fn name(&self) -> &str {
        let word = self.tag.split_whitespace().next().unwrap_or_default();
        word.rsplit(':').next().unwrap_or(word)
    }

    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.kids.iter().filter(move |k| k.name() == name)
    }

    /// The first one at the end of a path of names, such as "spPr/xfrm/off".
    pub fn get(&self, path: &str) -> Option<&Self> {
        let mut now = self;
        for name in path.split('/') {
            now = now.kids.iter().find(|k| k.name() == name)?;
        }
        Some(now)
    }

    /// The first one of that name anywhere inside.
    pub fn deep(&self, name: &str) -> Option<&Self> {
        self.kids.iter().find_map(|k| {
            if k.name() == name {
                Some(k)
            } else {
                k.deep(name)
            }
        })
    }

    pub fn at(&self, name: &str) -> Option<&str> {
        value(&self.tag, name)
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        self.at(name)?.parse().ok().filter(|n: &f64| n.is_finite())
    }

    pub fn is_on(&self, name: &str) -> Option<bool> {
        self.at(name).map(|v| v == "1" || v == "true")
    }
}

fn close(open: &mut Vec<Node>) {
    if let (Some(done), Some(parent)) = (open.pop(), open.last_mut()) {
        parent.kids.push(done);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_stand_inside_each_other() {
        let xml = "<?xml version=\"1.0\"?><p:a n=\"1\"><b/><c:b x=\"2\">T &amp; u</c:b><d><e v=\"1\"/></d></p:a>";
        let tree = Node::read(xml);
        let a = tree.get("a").expect("a");
        assert_eq!(a.number("n"), Some(1.0));
        assert_eq!(a.all("b").count(), 2);
        assert_eq!(a.kids[1].text, "T & u");
        assert_eq!(a.get("d/e").and_then(|e| e.is_on("v")), Some(true));
        assert!(tree.deep("e").is_some() && tree.deep("z").is_none());
        // Broken and endless files do no harm.
        let _ = Node::read("</a><b><c></b></b></b><d");
        let deep = Node::read(&("<a>".repeat(100_000) + &"</a>".repeat(100_000) + "<z/>"));
        assert!(deep.get("z").is_some());
    }
}
