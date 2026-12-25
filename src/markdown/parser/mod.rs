//! Markdown parsing into a small block tree.

pub(super) mod dollars;

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// Inline content.
#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text(String),
    Code(String),
    Strong(Vec<Inline>),
    Em(Vec<Inline>),
    Strike(Vec<Inline>),
    /// Link with an http(s) target only; other schemes become plain text.
    Link {
        href: String,
        children: Vec<Inline>,
    },
    Break,
    /// LaTeX between dollar signs.
    Math {
        tex: String,
        display: bool,
    },
    /// The mark of a footnote.
    Foot(String),
}

/// One list item.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub checked: Option<bool>,
    pub blocks: Vec<Block>,
}

/// Block content.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Inline>),
    Para(Vec<Inline>),
    Code {
        lang: String,
        text: String,
    },
    List {
        ordered: bool,
        start: u64,
        items: Vec<Item>,
    },
    Quote(Vec<Block>),
    Table {
        head: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Rule,
    /// A footnote by its mark.
    Foot(String, Vec<Block>),
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH
        // The old kind also works when mark and note are read apart, as they are here.
        | Options::ENABLE_OLD_FOOTNOTES
}

/// Parses Markdown text into blocks.
pub fn parse(text: &str) -> Vec<Block> {
    let text = dollars::ready(text);
    let mut it = Parser::new_ext(&text, options()).peekable();
    blocks_until(&mut it, None)
}

fn math(tex: &str, display: bool) -> Inline {
    Inline::Math {
        tex: tex.trim().to_string(),
        display,
    }
}

type Events<'a> = std::iter::Peekable<Parser<'a>>;

fn blocks_until(it: &mut Events<'_>, end: Option<TagEnd>) -> Vec<Block> {
    let mut out = Vec::new();
    while let Some(ev) = it.next() {
        match ev {
            Event::End(t) if Some(t) == end => break,
            Event::Start(tag) => {
                if let Some(b) = block_from(tag, it) {
                    out.push(b);
                }
            }
            Event::Rule => out.push(Block::Rule),
            Event::Text(t) => out.push(Block::Para(vec![Inline::Text(t.to_string())])),
            Event::Code(c) => out.push(Block::Para(vec![Inline::Code(c.to_string())])),
            Event::InlineMath(t) => out.push(Block::Para(vec![math(&t, false)])),
            Event::DisplayMath(t) => out.push(Block::Para(vec![math(&t, true)])),
            _ => {}
        }
    }
    out
}

fn block_from(tag: Tag<'_>, it: &mut Events<'_>) -> Option<Block> {
    Some(match tag {
        Tag::Paragraph => Block::Para(inlines_until(it, TagEnd::Paragraph)),
        Tag::Heading { level, .. } => {
            Block::Heading(level_num(level), inlines_until(it, TagEnd::Heading(level)))
        }
        Tag::FootnoteDefinition(mark) => {
            let note = blocks_until(it, Some(TagEnd::FootnoteDefinition));
            Block::Foot(mark.to_string(), note)
        }
        // A piece of a page: a drawing in it is drawn, of the rest the words are kept.
        Tag::HtmlBlock => {
            let mut text = String::new();
            for ev in it.by_ref() {
                match ev {
                    Event::Html(t) | Event::Text(t) => text.push_str(&t),
                    Event::End(TagEnd::HtmlBlock) => break,
                    _ => {}
                }
            }
            let words = without_tags(&text);
            if words.is_empty() {
                return None;
            }
            Block::Para(vec![Inline::Text(words)])
        }
        Tag::BlockQuote(_) => Block::Quote(blocks_until(it, Some(TagEnd::BlockQuote(None)))),
        Tag::CodeBlock(kind) => {
            let lang = match kind {
                CodeBlockKind::Fenced(l) => l.split_whitespace().next().unwrap_or("").to_string(),
                CodeBlockKind::Indented => String::new(),
            };
            let mut text = String::new();
            for ev in it.by_ref() {
                match ev {
                    Event::Text(t) => text.push_str(&t),
                    Event::End(TagEnd::CodeBlock) => break,
                    _ => {}
                }
            }
            Block::Code { lang, text }
        }
        Tag::List(start) => {
            let ordered = start.is_some();
            let items = items_until(it, ordered);
            if let (Some(n), [Item { blocks, .. }]) = (start, items.as_slice()) {
                // "391." is an answer that is a number, not a list without words. "1." may still
                // become one while it is written.
                if blocks.is_empty() && n != 1 {
                    return Some(Block::Para(vec![Inline::Text(format!("{n}."))]));
                }
            }
            Block::List {
                ordered,
                start: start.unwrap_or(1),
                items,
            }
        }
        Tag::Table(_) => table(it),
        _ => return None,
    })
}

fn items_until(it: &mut Events<'_>, ordered: bool) -> Vec<Item> {
    let mut items = Vec::new();
    while let Some(ev) = it.next() {
        match ev {
            Event::End(TagEnd::List(_)) => break,
            Event::Start(Tag::Item) => {
                let mut checked = None;
                if let Some(Event::TaskListMarker(c)) = it.peek() {
                    checked = Some(*c);
                    it.next();
                }
                let blocks = item_blocks(it);
                items.push(Item { checked, blocks });
            }
            _ => {}
        }
    }
    let _ = ordered;
    items
}

/// Tight list items hold bare inline events; collect them into a paragraph.
fn item_blocks(it: &mut Events<'_>) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut loose: Vec<Inline> = Vec::new();
    while let Some(ev) = it.next() {
        match ev {
            Event::End(TagEnd::Item) => break,
            Event::Start(tag) if is_inline(&tag) => loose.push(inline_from(tag, it)),
            Event::Start(tag) => {
                flush(&mut loose, &mut blocks);
                if let Some(b) = block_from(tag, it) {
                    blocks.push(b);
                }
            }
            Event::Text(t) => loose.push(Inline::Text(t.to_string())),
            Event::Code(c) => loose.push(Inline::Code(c.to_string())),
            Event::InlineMath(t) => loose.push(math(&t, false)),
            Event::DisplayMath(t) => loose.push(math(&t, true)),
            Event::SoftBreak | Event::HardBreak => loose.push(Inline::Break),
            Event::InlineHtml(t) if is_break(&t) => loose.push(Inline::Break),
            Event::FootnoteReference(t) => loose.push(Inline::Foot(t.to_string())),
            _ => {}
        }
    }
    flush(&mut loose, &mut blocks);
    blocks
}

fn flush(loose: &mut Vec<Inline>, blocks: &mut Vec<Block>) {
    if !loose.is_empty() {
        blocks.push(Block::Para(std::mem::take(loose)));
    }
}

fn table(it: &mut Events<'_>) -> Block {
    let (mut head, mut rows) = (Vec::new(), Vec::new());
    let mut in_head = false;
    let mut row: Vec<Vec<Inline>> = Vec::new();
    while let Some(ev) = it.next() {
        match ev {
            Event::End(TagEnd::Table) => break,
            Event::Start(Tag::TableHead) => in_head = true,
            Event::End(TagEnd::TableHead) => {
                in_head = false;
                head = std::mem::take(&mut row);
            }
            Event::Start(Tag::TableCell) => row.push(inlines_until(it, TagEnd::TableCell)),
            Event::End(TagEnd::TableRow) if !in_head => rows.push(std::mem::take(&mut row)),
            _ => {}
        }
    }
    Block::Table { head, rows }
}

/// `<br>`, which models use for a new line inside of a cell.
fn is_break(html: &str) -> bool {
    html.trim_matches(['<', '>', '/', ' '])
        .eq_ignore_ascii_case("br")
}

/// The words of a piece of a page.
fn without_tags(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some((before, tag)) = rest.split_once('<') {
        out.push_str(before);
        out.push(' ');
        rest = match tag.strip_prefix("!--") {
            Some(note) => note.split_once("-->").map_or("", |(_, r)| r),
            None => tag.split_once('>').map_or("", |(_, r)| r),
        };
    }
    out.push_str(rest);
    let words = crate::markdown::rich::svg::letters::letters(&out);
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_inline(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. }
    )
}

fn inlines_until(it: &mut Events<'_>, end: TagEnd) -> Vec<Inline> {
    let mut out = Vec::new();
    while let Some(ev) = it.next() {
        match ev {
            Event::End(t) if t == end => break,
            Event::Start(tag) if is_inline(&tag) => out.push(inline_from(tag, it)),
            Event::Text(t) => out.push(Inline::Text(t.to_string())),
            Event::Code(c) => out.push(Inline::Code(c.to_string())),
            Event::InlineMath(t) => out.push(math(&t, false)),
            Event::DisplayMath(t) => out.push(math(&t, true)),
            Event::SoftBreak | Event::HardBreak => out.push(Inline::Break),
            Event::InlineHtml(t) if is_break(&t) => out.push(Inline::Break),
            Event::FootnoteReference(t) => out.push(Inline::Foot(t.to_string())),
            _ => {}
        }
    }
    out
}

fn inline_from(tag: Tag<'_>, it: &mut Events<'_>) -> Inline {
    match tag {
        Tag::Emphasis => Inline::Em(inlines_until(it, TagEnd::Emphasis)),
        Tag::Strong => Inline::Strong(inlines_until(it, TagEnd::Strong)),
        Tag::Strikethrough => Inline::Strike(inlines_until(it, TagEnd::Strikethrough)),
        Tag::Link { dest_url, .. } => {
            let children = inlines_until(it, TagEnd::Link);
            if is_web_url(&dest_url) {
                Inline::Link {
                    href: dest_url.to_string(),
                    children,
                }
            } else {
                Inline::Strong(children)
            }
        }
        _ => Inline::Text(String::new()),
    }
}

/// Only http and https links are ever rendered as links.
pub fn is_web_url(url: &str) -> bool {
    let l = url.to_ascii_lowercase();
    l.starts_with("https://") || l.starts_with("http://")
}

fn level_num(l: HeadingLevel) -> u8 {
    match l {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Splits text into stable chunks (closed at a blank line outside a code fence) and an open tail.
pub fn split_stable(text: &str) -> (Vec<&str>, &str) {
    let mut chunks = Vec::new();
    let (mut start, mut in_fence, mut pos) = (0usize, false, 0usize);
    let mut prev_blank = false;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
        }
        pos += line.len();
        let blank = t.is_empty();
        if blank && !prev_blank && !in_fence && pos > start && !text[start..pos].trim().is_empty() {
            chunks.push(&text[start..pos]);
            start = pos;
        }
        prev_blank = blank;
    }
    (chunks, &text[start..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_lists_and_tasks() {
        let b = parse("- a\n  - b\n- [x] done\n- [ ] todo\n");
        let Block::List { items, .. } = &b[0] else {
            panic!("list")
        };
        assert_eq!(items.len(), 3);
        assert!(items[0]
            .blocks
            .iter()
            .any(|x| matches!(x, Block::List { .. })));
        assert_eq!(items[1].checked, Some(true));
        assert_eq!(items[2].checked, Some(false));
    }

    #[test]
    fn a_number_as_the_answer_is_no_list() {
        assert!(matches!(&parse("391.")[0], Block::Para(_)));
        assert!(matches!(&parse("1.")[0], Block::List { .. }));
        assert!(matches!(&parse("3. three")[0], Block::List { .. }));
    }

    #[test]
    fn parses_table_and_code() {
        let b = parse("| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn x() {}\n```\n");
        assert!(matches!(&b[0], Block::Table { head, rows } if head.len() == 2 && rows.len() == 1));
        assert!(matches!(&b[1], Block::Code { lang, .. } if lang == "rust"));
    }

    #[test]
    fn unfinished_fence_still_parses() {
        let b = parse("text\n\n```py\nprint(1)");
        assert!(matches!(b.last(), Some(Block::Code { .. })));
    }

    #[test]
    fn non_web_links_are_not_links() {
        let b = parse("[x](javascript:alert(1)) [y](https://a.b)");
        let Block::Para(p) = &b[0] else {
            panic!("para")
        };
        assert!(!p
            .iter()
            .any(|i| matches!(i, Inline::Link { href, .. } if href.starts_with("javascript"))));
        assert!(p.iter().any(|i| matches!(i, Inline::Link { .. })));
    }

    #[test]
    fn footnotes_and_breaks_are_read() {
        let b = parse("Fast[^1] and safe.");
        assert!(matches!(&b[0], Block::Para(p) if p.contains(&Inline::Foot("1".into()))));
        let b = parse("[^1]: Measured in 2024.");
        assert!(matches!(&b[0], Block::Foot(m, n) if m == "1" && n.len() == 1));
        let b = parse("| a |\n|---|\n| x<br>y |\n");
        let Block::Table { rows, .. } = &b[0] else {
            panic!("table")
        };
        assert_eq!(rows[0][0][1], Inline::Break);
    }

    #[test]
    fn words_in_page_markup_are_kept() {
        let b = parse("<details><summary>More</summary>\nHidden &amp; found\n</details>\n");
        assert_eq!(
            b[0],
            Block::Para(vec![Inline::Text("More Hidden & found".into())])
        );
        assert!(parse("<!-- note -->").is_empty());
    }

    #[test]
    fn split_keeps_fences_whole() {
        let (chunks, tail) = split_stable("a\n\n```\nx\n\ny\n```\n\nlast");
        assert_eq!(chunks.len(), 2);
        assert!(chunks[1].contains("y"));
        assert_eq!(tail, "last");
    }

    #[test]
    fn math_is_recognised_but_prices_and_code_are_not() {
        let has = |t: &str| format!("{:?}", parse(t)).contains("Math");
        assert!(has("Area is $\\pi r^2$."));
        assert!(has("$$x = 1$$"));
        assert!(has("So \\( a+b \\) holds."));
        assert!(!has("It costs $5 and $10 today."));
        assert!(!has(
            "A total of $3,600.00, adds 18% ($648.00), comes to $4,248.00."
        ));
        assert!(!has("- **$20/month** or US$5 (not $7)"));
        assert!(!has(
            "| Plan | Price |\n|---|---|\n| A | $20 |\n| B | $25 to 30$ a month |"
        ));
        assert!(has("Since $2x + 3 = 7$ and $5 \\text{ apples}$ cost $4."));
        assert!(!has("`\\(x\\)`"));
        assert!(!has("```\n$$a$$\n```"));
    }
}
