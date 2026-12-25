//! Renders the block tree as Dioxus elements.

use std::cell::Cell;

use dioxus::prelude::*;

use super::parser::{parse, split_stable, Block, Inline, Item};
use super::rich::{self, callout, CodeOrRich};
use crate::learn::marks::task_slot;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::learn::Kept;

fn inlines(items: &[Inline]) -> Element {
    rsx! {
        for i in items {
            {inline(i)}
        }
    }
}

fn inline(i: &Inline) -> Element {
    match i {
        Inline::Text(t) => rsx! { "{t}" },
        Inline::Code(c) => rsx! { code { "{c}" } },
        Inline::Strong(c) => rsx! { strong { {inlines(c)} } },
        Inline::Em(c) => rsx! { em { {inlines(c)} } },
        Inline::Strike(c) => rsx! { s { {inlines(c)} } },
        Inline::Link { href, children } => {
            let cite = matches!(children.first(), Some(Inline::Text(t)) if t.starts_with(crate::online::content::CITE_MARK));
            rsx! { a { class: if cite { "cite" } else { "" }, href: "{href}", target: "_blank", rel: "noopener noreferrer", {inlines(children)} } }
        }
        Inline::Math { tex, display } => rich::math(tex, *display),
        Inline::Break => rsx! { br {} },
        Inline::Foot(mark) => rsx! { sup { class: "foot-mark", "{mark}" } },
    }
}

/// Where the marks of the check boxes in a text are kept.
#[derive(Clone, PartialEq)]
pub struct Ticks {
    pub kept: Kept,
    pub message: String,
    pub scope: String,
}

/// How a piece of text is drawn.
struct Draw<'a> {
    ticks: Option<&'a Ticks>,
    /// Which piece of the text this is.
    chunk: usize,
    /// Check boxes so far, to give each its number.
    boxes: Cell<usize>,
}

/// The box of a task. Without a place to keep its mark it only shows what was written.
#[component]
fn TaskBox(done: bool, slot: String, ticks: Option<Ticks>) -> Element {
    let Some(Ticks { kept, message, .. }) = ticks else {
        return rsx! { span { class: if done { "task-box on" } else { "task-box" }, role: "img", "aria-label": kept_label(done), Icon { glyph: Glyph::Check } } };
    };
    let marked = kept.get(&message, &slot);
    let on = marked.map_or(done, |v| v == "1");
    rsx! {
        button { class: if on { "task-box on" } else { "task-box" }, role: "checkbox", "aria-checked": "{on}", "aria-label": crate::ui::learn::strings::TASK,
            onclick: move |_| kept.put(&message, &slot, Some(if on { "0" } else { "1" })),
            Icon { glyph: Glyph::Check }
        }
    }
}

fn kept_label(done: bool) -> &'static str {
    if done {
        crate::ui::learn::strings::DONE
    } else {
        crate::ui::learn::strings::TODO
    }
}

/// One item of a list. A task takes its number before the tasks inside it, as in the text.
fn item(it: &Item, draw: &Draw<'_>, live: bool) -> Element {
    let Some(done) = it.checked else {
        return rsx! { li { {blocks(&it.blocks, draw, live)} } };
    };
    let n = draw.boxes.get();
    draw.boxes.set(n + 1);
    let scope = draw.ticks.map_or("", |t| t.scope.as_str());
    let slot = task_slot(scope, draw.chunk, n);
    rsx! {
        li { class: "task",
            TaskBox { done, slot, ticks: draw.ticks.cloned() }
            div { class: "task-words", {blocks(&it.blocks, draw, live)} }
        }
    }
}

/// `live` marks text that is still arriving, so diagrams are not drawn from half a source. Only
/// the last block can be the unfinished one.
fn blocks(items: &[Block], draw: &Draw<'_>, live: bool) -> Element {
    rsx! {
        for (i, b) in items.iter().enumerate() {
            {block(b, draw, live && i + 1 == items.len())}
        }
    }
}

fn block(b: &Block, draw: &Draw<'_>, live: bool) -> Element {
    match b {
        Block::Heading(l, c) => match l {
            1 => rsx! { h1 { {inlines(c)} } },
            2 => rsx! { h2 { {inlines(c)} } },
            3 => rsx! { h3 { {inlines(c)} } },
            _ => rsx! { h4 { {inlines(c)} } },
        },
        Block::Para(c) => rsx! { p { {inlines(c)} } },
        Block::Code { lang, text } => {
            rsx! { CodeOrRich { lang: lang.clone(), text: text.clone(), live } }
        }
        Block::Quote(c) => match callout::find(c) {
            Some(c) => rsx! {
                div { class: c.tone.class(), role: "note",
                    div { class: "callout-head", Icon { glyph: c.tone.glyph() } "{c.title}" }
                    {blocks(&c.body, draw, live)}
                }
            },
            None => rsx! { blockquote { {blocks(c, draw, live)} } },
        },
        Block::Foot(mark, c) => {
            rsx! { div { class: "foot", span { "{mark}" } div { {blocks(c, draw, live)} } } }
        }
        Block::Rule => rsx! { hr {} },
        Block::List {
            ordered,
            start,
            items,
        } => {
            let body = rsx! {
                for it in items {
                    {item(it, draw, live)}
                }
            };
            if *ordered {
                rsx! { ol { start: "{start}", {body} } }
            } else {
                rsx! { ul { {body} } }
            }
        }
        Block::Table { head, rows } => rsx! {
            div { class: "table-wrap", tabindex: "0",
                table {
                    thead { tr { for c in head { th { {inlines(c)} } } } }
                    tbody { for r in rows { tr { for c in r { td { {inlines(c)} } } } } }
                }
            }
        },
    }
}

/// One finished chunk; props equality lets Dioxus skip re-rendering it.
#[component]
fn Chunk(text: String, live: bool, n: usize, ticks: Option<Ticks>) -> Element {
    let draw = Draw {
        ticks: ticks.as_ref(),
        chunk: n,
        boxes: Cell::new(0),
    };
    rsx! { {blocks(&parse(&text), &draw, live)} }
}

/// A single line with code and emphasis, such as a title.
#[component]
pub fn Line(text: String) -> Element {
    match parse(&text).as_slice() {
        [Block::Para(c)] => inlines(c),
        // "1. January" is no list here.
        _ => rsx! { "{text}" },
    }
}

/// Markdown view. Finished chunks are memoised; only the open tail re-parses while streaming.
/// `writing` says that more is still coming.
#[component]
pub fn Markdown(
    text: String,
    /// Lets check boxes be ticked.
    #[props(default)]
    ticks: Option<Ticks>,
    #[props(default)] writing: bool,
) -> Element {
    let text = rich::fenced(&text);
    let (done, tail) = split_stable(&text);
    // An odd number of fences means the last code block is still being written.
    let open = writing && tail.matches("```").count() % 2 == 1;
    rsx! {
        div { class: "md",
            for (i, c) in done.iter().enumerate() {
                Chunk { key: "{i}", text: c.to_string(), live: false, n: i, ticks: ticks.clone() }
            }
            if !tail.is_empty() { Chunk { key: "{done.len()}", text: tail.to_string(), live: open, n: done.len(), ticks: ticks.clone() } }
        }
    }
}
