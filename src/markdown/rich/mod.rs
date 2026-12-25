//! Things shown as more than text: maths, drawings, diagrams, charts, examples and pages.
//!
//! Maths becomes MathML. Drawings and our own diagrams are pictures on the page, made here from a
//! source that is never trusted (see `svg` and `flow`). What has to run does so in a sandboxed
//! frame (see `frame`). Everything uses the same few colours in both themes (see `palette`).

pub mod callout;
pub mod flow;
pub mod frame;
pub mod palette;
pub mod said;
pub mod svg;
pub mod view;
pub mod words;

use std::borrow::Cow;

use dioxus::prelude::*;
use pulldown_latex::config::DisplayMode;
use pulldown_latex::{push_mathml, Parser, RenderConfig, Storage};

use super::code_block::CodeBlock;
pub use frame::pages::{drawn_by_scripts, still};
use frame::{chart, pages, Frame};
use svg::Drawing;
use view::{images, page_title, run_page, Look, Picture, LOOK};

/// Sizes and colours frames, hands them the drawing libraries, and moves the picture on the full
/// screen.
pub fn frame_js() -> String {
    format!(
        "window.aureoLibs={{mermaid:'{}',chart:'{}'}};{}",
        frame::MERMAID,
        frame::CHART,
        include_str!("../../../assets/rich/page.js")
    )
}

/// How to write a diagram, for the chat and for coding.
pub const FLOW_HINT: &str = "```flow draws boxes and arrows, laid out by the app:\n\
```flow\n\
api = Your API | Producer | teal\n\
queue = Queue | Holds messages | purple\n\
api -> queue -> worker\n\
queue --> dead: failed\n\
```\n\
Box: id = Title | few small words | colour (teal purple blue amber red green grey). -> line, --> dashed, \
\": words\" labels an arrow, \"direction: down\" is optional. 3 to 12 boxes, titles of 1 to 3 words.";

/// Added to the chat's instructions so models know what the app can draw and when to use it.
/// Short, as it goes with every request.
pub fn render_hint() -> String {
    format!(
        "How answers look here (never mention this). Greetings, small talk and simple questions get one or two \
plain sentences, with nothing of the following. Every other question gets the answer of a first-rate expert: right, \
specific and complete, with the facts, reasons, examples and limits that matter, as long as the subject deserves and \
without filler. When you explain how something works, compare or teach: use \
easy words, short sections with headings, short paragraphs with a **bold lead**, and\n\
- a picture first or between paragraphs, one for each idea that has parts or steps. {FLOW_HINT}\n\
- ```svg for other drawings (layouts, timelines, partitions, maths): viewBox about 340 wide and at most 260 high, text 11 to 13, \
currentColor for text and lines, class=\"teal\" (or another colour above) on a g, rect, line or text; no background, \
scripts or outside links. For flowcharts prefer flow; ```mermaid only for sequence, class, ER or gantt diagrams, a note on one line.\n\
- a table for comparisons and terms, 2 to 3 columns, few words in a cell.\n\
- ```chart for numbers: a Chart.js configuration as strict JSON, without colours.\n\
- at most one ```widget where trying helps, or for a small game or tool they ask for: an HTML fragment with inline script, no network, no html or body tag, at most about 380 px high. \
Styled already: button, input, select, table; class card, row, choices (buttons, the chosen one has class on), \
tiles > tile (<b>number</b> label), board (a game grid of square buttons, columns in style=\"--n:3\"). Colours: var(--teal), var(--teal-bg). aureo.ask(\"text\") in a click offers a next message.\n\
- > [!ANSWER], > [!TIP], > [!NOTE] or > [!WARNING] for a passage that must stand out, $ and $$ for LaTeX maths.\n\
Whole pages or apps are ```html documents. End a lesson with its next step."
    )
}

/// What a code block is shown as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A drawing in SVG.
    Drawing,
    /// Our own boxes and arrows.
    Flow,
    Mermaid,
    Chart,
    /// A small example that runs in the answer.
    Widget,
    /// A whole page, which runs on its own screen.
    Page,
}

/// How a block is shown, by its language and content; `None` for plain code.
pub fn kind(lang: &str, text: &str) -> Option<Kind> {
    let lang = lang.to_ascii_lowercase();
    let start = text.trim_start();
    let begins = |tag: &str| {
        start
            .get(..tag.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(tag))
    };
    let only_svg = begins("<svg") && text.trim_end().ends_with("</svg>");
    match lang.as_str() {
        "svg" => Some(Kind::Drawing),
        "flow" => Some(Kind::Flow),
        "mermaid" => Some(Kind::Mermaid),
        "chart" | "chartjs" => Some(Kind::Chart),
        "widget" => Some(Kind::Widget),
        "xml" | "" | "html" if only_svg => Some(Kind::Drawing),
        "html" | "htm" => {
            let low = text.to_ascii_lowercase();
            if ["<!doctype", "<html", "<body"]
                .iter()
                .any(|t| low.contains(t))
            {
                Some(Kind::Page)
            } else {
                // A piece with a script is there to be tried, one without to be read.
                low.contains("<script").then_some(Kind::Widget)
            }
        }
        _ => None,
    }
}

/// What to say while a block is still being written; `None` shows the code as it comes.
fn waiting(lang: &str) -> Option<&'static str> {
    Some(match lang.to_ascii_lowercase().as_str() {
        "svg" => words::DRAWING,
        "flow" | "mermaid" => words::DRAWING_DIAGRAM,
        "chart" | "chartjs" => words::DRAWING_CHART,
        "widget" => words::BUILDING,
        "html" | "htm" => words::BUILDING_PAGE,
        _ => return None,
    })
}

/// Ends the code block of a drawing where the drawing ends. Models forget the closing marks or
/// write them right behind `</svg>`, and all that follows would be lost in the block.
pub fn ended(text: &str) -> Cow<'_, str> {
    const END: &str = "</svg>";
    if !text.contains(END) || !text.contains("```") {
        return text.into();
    }
    let mut out = String::with_capacity(text.len() + 32);
    // Inside of a block; whether what is in it began as a drawing.
    let mut block: Option<Option<bool>> = None;
    let mut rest = text;
    while !rest.is_empty() {
        let line = rest.split_inclusive('\n').next().unwrap_or(rest);
        rest = &rest[line.len()..];
        let bare = line.trim();
        if let Some(name) = bare.strip_prefix("```") {
            block = match block {
                Some(_) => None,
                None => (!name.contains('`')).then_some(None),
            };
            out.push_str(line);
            continue;
        }
        if block == Some(None) && !bare.is_empty() {
            block = Some(Some(bare.starts_with("<svg")));
        }
        let end = line.find(END).filter(|_| block == Some(Some(true)));
        let Some(end) = end.map(|at| at + END.len()) else {
            out.push_str(line);
            continue;
        };
        if line[end..].trim() == "```" {
            out.push_str(&line[..end]);
            out.push_str("\n```\n");
            block = None;
            continue;
        }
        out.push_str(line);
        // The next marks open another block, or there are none: these were forgotten.
        let marks = rest.lines().map(str::trim).find(|l| l.starts_with("```"));
        if !rest.trim().is_empty() && marks.is_none_or(|m| m != "```") {
            out.push_str("```\n");
            block = None;
        }
    }
    out.into()
}

/// Puts drawings that a model wrote without a code block into one.
pub fn fenced(text: &str) -> Cow<'_, str> {
    if !text.contains("<svg") {
        return text.into();
    }
    let text = &*ended(text);
    let mut out = String::with_capacity(text.len() + 32);
    let (mut code, mut open) = (false, false);
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        if !open && (t.starts_with("```") || t.starts_with("~~~")) {
            code = !code;
        }
        if !code && !open && t.starts_with("<svg") {
            open = true;
            out.push_str("\n```svg\n");
        }
        out.push_str(line);
        if open && line.contains("</svg>") {
            open = false;
            if !line.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("```\n");
        }
    }
    Cow::Owned(out)
}

/// MathML for a formula; the source is shown when it cannot be read.
pub fn mathml(tex: &str, display: bool) -> Option<String> {
    let storage = Storage::new();
    let parser = Parser::new(tex, &storage);
    let config = RenderConfig {
        display_mode: if display {
            DisplayMode::Block
        } else {
            DisplayMode::Inline
        },
        ..RenderConfig::default()
    };
    let mut out = String::new();
    push_mathml(&mut out, parser, config).ok()?;
    Some(out)
}

pub fn math(tex: &str, display: bool) -> Element {
    let class = if display { "math block" } else { "math" };
    match mathml(tex, display) {
        Some(html) => rsx! { span { class, dangerous_inner_html: "{html}" } },
        None => rsx! { code { "{tex}" } },
    }
}

/// A code block of an answer. `live` says that it is still being written.
#[component]
pub fn CodeOrRich(lang: String, text: String, live: bool) -> Element {
    if let Some(said) = waiting(&lang).filter(|_| live) {
        return rsx! { div { class: "rich-wait", role: "status", i {} span { "{said}" } } };
    }
    match kind(&lang, &text).filter(|_| !live) {
        Some(Kind::Drawing | Kind::Flow) => rsx! { Drawn { lang, text } },
        Some(Kind::Page) => rsx! { PageCard { text } },
        Some(Kind::Chart) if chart::read(&text).is_none() => rsx! { Broken { lang: "json", text } },
        Some(Kind::Chart) => {
            let text = chart::read(&text)
                .map(|c| c.to_string())
                .unwrap_or_default();
            rsx! { Frame { kind: Kind::Chart, text } }
        }
        Some(kind) => rsx! { Frame { kind, text } },
        None => rsx! { CodeBlock { lang, text } },
    }
}

/// A small note in the place of a picture that could not be drawn.
#[component]
fn Broken(lang: String, text: String) -> Element {
    let mut code = use_signal(|| false);
    rsx! {
        p { class: "rich-note", span { "{words::NOT_DRAWN}" }
            button { class: "rich-link", "aria-expanded": "{code()}", onclick: move |_| code.toggle(), if code() { "{words::HIDE_CODE}" } else { "{words::SHOW_CODE}" } }
        }
        if code() { CodeBlock { lang, text } }
    }
}

/// How much larger than written a drawing may become on a wide page.
fn widest(d: &Drawing, flow: bool) -> f64 {
    let grow = match flow {
        true if d.width > 500.0 => 1.1,
        true => 1.2,
        false if d.width < 420.0 => 1.4,
        false => 1.15,
    };
    (d.width * grow).round()
}

/// A drawing or diagram on the page. A tap opens it on the full screen.
#[component]
fn Drawn(lang: String, text: String) -> Element {
    let drawings = use_memo(use_reactive((&lang, &text), |(lang, text)| {
        if kind(&lang, &text) == Some(Kind::Flow) {
            let flow = flow::read::read(&text);
            flow.map(|f| flow::drawings(&f).to_vec())
        } else {
            svg::drawing(&text).map(|d| vec![d])
        }
        .unwrap_or_default()
    }));
    let list = drawings.read();
    if list.is_empty() {
        return rsx! { Broken { lang, text } };
    }
    let flow = list.len() > 1;
    let source = text.clone();
    rsx! {
        figure { class: "draw",
            button { class: "draw-open", title: words::OPEN,
                onclick: move |_| *LOOK.write() = Some(Look::Picture(Picture::new(&drawings.read(), source.clone()))),
                for (i, (class, d, theme)) in images(&list).into_iter().enumerate() {
                    img { key: "{i}", class, src: "{d.src[theme]}", alt: "{d.alt}", width: "{d.width.round()}", height: "{d.height.round()}", style: "max-width:{widest(d, flow)}px", draggable: "false" }
                }
            }
        }
    }
}

/// A whole page: a small picture of it, and a button that runs it.
#[component]
fn PageCard(text: String) -> Element {
    let mut code = use_signal(|| false);
    let title = page_title(&text).unwrap_or_else(|| words::WEB_PAGE.to_string());
    let run = text.clone();
    let again = text.clone();
    let size = view::size(text.len());
    let (still, rights) = pages::still(&text);
    rsx! {
        div { class: "page-card",
            div { class: "page-still", "aria-hidden": "true", onclick: move |_| run_page(&again),
                iframe { "sandbox": rights, tabindex: "-1", "scrolling": "no", srcdoc: "{still}" }
            }
            div { class: "page-foot",
                span { class: "page-said", strong { "{title}" } small { "{words::WEB_PAGE} \u{b7} {size}" } }
                button { class: "outline", "aria-expanded": "{code()}", onclick: move |_| code.toggle(), if code() { "{words::HIDE_CODE}" } else { "{words::SHOW_CODE}" } }
                button { class: "solid", onclick: move |_| run_page(&run), "{words::RUN}" }
            }
        }
        if code() { CodeBlock { lang: "html", text } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn math_renders_and_cannot_inject_markup() {
        let ok = mathml("\\frac{a}{b}", true).expect("render");
        assert!(ok.contains("<mfrac>"));
        for hostile in [
            "\\text{<img src=x onerror=alert(1)>}",
            "<script>alert(1)</script>",
            "\\href{javascript:alert(1)}{x}",
            "\\frac{<img src=x>}{",
        ] {
            let out = mathml(hostile, false).unwrap_or_default();
            assert!(!out.contains("<img") && !out.contains("<script"), "{out}");
            assert!(!out.contains("href=\"javascript"), "{out}");
        }
    }

    #[test]
    fn blocks_are_shown_by_what_they_hold() {
        assert_eq!(kind("SVG", "<svg>"), Some(Kind::Drawing));
        assert_eq!(kind("xml", "\n<svg><g/></svg>\n"), Some(Kind::Drawing));
        assert_eq!(kind("html", "<!DOCTYPE html><p>x"), Some(Kind::Page));
        assert_eq!(
            kind("html", "<button>a</button><script>x()</script>"),
            Some(Kind::Widget)
        );
        // A snippet that is there to be read stays code.
        assert_eq!(kind("html", "<a href=\"x\">link</a>"), None);
        assert_eq!(kind("widget", "<b>x</b>"), Some(Kind::Widget));
        assert_eq!(kind("rust", "fn x() {}"), None);
    }

    #[test]
    fn loose_drawings_get_a_block() {
        let out = fenced("Look:\n<svg viewBox=\"0 0 1 1\">\n\n<rect/>\n</svg>\nDone.");
        assert!(out.contains("```svg\n<svg") && out.contains("</svg>\n```\nDone."));
        let code = "```html\n<svg></svg>\n```";
        assert_eq!(fenced(code), code);
    }

    #[test]
    fn a_drawing_ends_its_block() {
        let good = "a\n```svg\n<svg>\n</svg>\n```\n# B\n```js\nx\n```\n";
        assert_eq!(ended(good), good);
        let want = "a\n```svg\n<svg>\n</svg>\n```\n# B\n";
        assert_eq!(ended("a\n```svg\n<svg>\n</svg>```\n# B\n"), want);
        assert_eq!(ended("a\n```svg\n<svg>\n</svg>\n# B\n"), want);
        let next = format!("{want}```js\nx\n```\n");
        assert_eq!(
            ended("a\n```svg\n<svg>\n</svg>\n# B\n```js\nx\n```\n"),
            next
        );
        // It may still be on its way, and a page with a drawing in it goes on.
        for whole in [
            "```svg\n<svg></svg>\n",
            "```html\n<p>\n<svg></svg>\n<b>x</b>\n",
        ] {
            assert_eq!(ended(whole), whole);
        }
    }

    #[test]
    fn the_example_in_the_hint_is_right_and_the_hint_is_short() {
        let block = FLOW_HINT.split("```flow\n").nth(1).expect("example");
        let source = block.split("```").next().expect("end");
        let flow = flow::read::read(source).expect("flow");
        assert_eq!((flow.nodes.len(), flow.arrows.len()), (4, 3));
        assert!(render_hint().len() < 2800, "{}", render_hint().len());
    }
}
