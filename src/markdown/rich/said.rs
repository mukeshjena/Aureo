//! Answers without their pictures: what is copied, shared, exported and read aloud. A diagram
//! becomes its boxes and arrows, a chart its numbers; a drawing gives its title or nothing.

use super::{callout, chart, flow, kind, svg, words, Kind};

/// Replaces every finished picture block by what `told` makes of it.
fn without_pictures(markdown: &str, told: impl Fn(Kind, &str) -> String) -> String {
    let mut out = String::with_capacity(markdown.len());
    // The open code block: its first line, language, and what is in it.
    let mut open: Option<(&str, &str, String)> = None;
    for line in markdown.split_inclusive('\n') {
        let t = line.trim();
        match &mut open {
            Some((first, lang, inner)) => {
                if t.len() < 3 || !(t.chars().all(|c| c == '`') || t.chars().all(|c| c == '~')) {
                    inner.push_str(line);
                    continue;
                }
                match kind(lang, inner) {
                    Some(k) if k != Kind::Page => {
                        let said = told(k, inner);
                        if !said.is_empty() {
                            out.push_str(said.trim_end());
                            out.push('\n');
                        }
                    }
                    _ => {
                        out.push_str(first);
                        out.push_str(inner);
                        out.push_str(line);
                    }
                }
                open = None;
            }
            None => {
                let fence = ["```", "~~~"].iter().find_map(|f| t.strip_prefix(f));
                if let Some(rest) = fence.filter(|r| !r.contains('`')) {
                    let lang = rest.split_whitespace().next().unwrap_or_default();
                    open = Some((line, lang, String::new()));
                } else if let Some(said) = callout::plain(line) {
                    out.push_str(&said);
                    out.push('\n');
                } else {
                    out.push_str(line);
                }
            }
        }
    }
    if let Some((first, _, inner)) = open {
        out.push_str(first);
        out.push_str(&inner);
    }
    out
}

/// An answer for other apps.
pub fn readable(markdown: &str) -> String {
    let named = |what: &str, title: Option<String>| title.map(|t| format!("[{what}: {t}]"));
    let out = without_pictures(markdown, |kind, source| {
        match kind {
            Kind::Flow => flow::read::read(source).map(|f| f.told()),
            Kind::Mermaid => mermaid(source).map(|f| f.told()),
            Kind::Chart => chart::table(source),
            Kind::Drawing => named(words::PICTURE, svg::title(source)),
            _ => None,
        }
        .unwrap_or_default()
    });
    // What was left out leaves no hole.
    let mut kept = String::with_capacity(out.len());
    let mut empty = 0;
    for line in out.lines() {
        empty = if line.trim().is_empty() { empty + 1 } else { 0 };
        if empty < 2 {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept.trim_end().to_string()
}

/// An answer as it is read aloud, still with its other code blocks.
pub fn spoken(markdown: &str) -> String {
    without_pictures(markdown, |kind, source| {
        match kind {
            Kind::Flow => flow::read::read(source).map(|f| f.spoken()),
            Kind::Mermaid => mermaid(source).map(|f| f.spoken()),
            _ => None,
        }
        .unwrap_or_default()
    })
}

/// A Mermaid flowchart as boxes and arrows; the other kinds have none.
fn mermaid(source: &str) -> Option<flow::read::Flow> {
    let first = source.split_whitespace().next()?;
    matches!(first, "graph" | "flowchart")
        .then(|| flow::read::read(source))
        .flatten()
        .filter(|f| !f.arrows.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = "Before.\n\n```flow\na = Shop\na -> b: order\n```\n\n```svg\n<svg viewBox=\"0 0 9 9\"><title>A map</title><rect width=\"9\" height=\"9\" stroke=\"red\"/></svg>\n```\n\n\
```widget\n<button>x</button>\n```\n\n```rust\nfn x() {}\n```\n\n> [!TIP]\n> Try it.\nAfter.";

    #[test]
    fn copies_have_words_instead_of_pictures() {
        let said = readable(ANSWER);
        assert!(said.starts_with("Before.\n\nShop \u{2192} b (order)\n\n[Picture: A map]"));
        assert!(!said.contains("<svg") && !said.contains("<button") && !said.contains("[!"));
        assert!(
            said.contains("```rust\nfn x() {}\n```") && said.contains("Tip:\n> Try it.\nAfter.")
        );
        assert!(!said.contains("\n\n\n"));
    }

    #[test]
    fn code_the_person_asked_for_is_kept() {
        let page = "```html\n<!doctype html><p>x</p>\n```\n\n```html\n<p>x</p>\n```";
        assert_eq!(readable(page), page);
        assert_eq!(
            readable("an open block\n```flow\na -> b"),
            "an open block\n```flow\na -> b"
        );
    }

    #[test]
    fn diagrams_are_read_aloud_as_sentences() {
        let said = spoken(ANSWER);
        assert!(said.contains("Shop to b, order.") && !said.contains("svg"));
        assert!(spoken("```mermaid\ngraph LR\nA[Start] --> B[End]\n```").contains("Start to End."));
        assert_eq!(spoken("```mermaid\nsequenceDiagram\nA->>B: hi\n```"), "");
    }
}
