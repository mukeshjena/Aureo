//! A document, a table, slides, text or a web page for reading them in the app: many phones have
//! no other app for these.

use dioxus::prelude::*;

use super::viewer::Source;
use crate::config::work_strings as text;
use crate::made::peek::{counts, Grid, Line};
use crate::made::{self, Peek};
use crate::markdown::code_block::CodeBlock;
use crate::markdown::rich::{frame::pages, CodeOrRich};
use crate::markdown::Markdown;
use crate::ui::components::feedback::skeleton::{Shape, Skeleton};
use crate::ui::components::file_icon::FileIcon;

#[component]
pub fn Read(name: String, source: Source) -> Element {
    let file = use_resource(move || {
        let source = source.clone();
        async move {
            let Source::File { root, path } = source else {
                return None;
            };
            let read = tokio::task::spawn_blocking(move || made::whole(&root, &path));
            read.await.ok().flatten()
        }
    });
    let ending = name.rsplit_once('.').map_or("", |(_, e)| e).to_string();
    let Some(file) = file() else {
        return rsx! { div { class: "viewer-sheet", Skeleton { rows: 12, shape: Shape::Code } } };
    };
    let Some((peek, cut)) = file else {
        return rsx! { p { class: "viewer-note", "{text::FILE_NOT_SHOWN}" } };
    };
    // A page fills the screen and scrolls by itself.
    if let Peek::Web(page) = &peek {
        let page = pages::full(page);
        return rsx! { iframe { class: "viewer-web", srcdoc: "{page}", "sandbox": "allow-scripts allow-forms", title: "{name}" } };
    }
    rsx! {
        div { class: "viewer-read", onclick: move |e| e.stop_propagation(),
            match peek {
                Peek::Table(grids) => rsx! { Sheets { grids } },
                Peek::Slides(slides) => rsx! {
                    for (n, slide) in slides.into_iter().enumerate() {
                        section { key: "{n}", class: "viewer-slide", role: "img", "aria-label": "{n + 1}. {slide.words}", div { dangerous_inner_html: "{slide.html}" } }
                    }
                },
                Peek::Paper(lines) => rsx! { article { class: "viewer-sheet", {words(lines)} } },
                Peek::Marked(text) => rsx! { article { class: "viewer-sheet marked", Markdown { text } } },
                Peek::Code(text) => rsx! { div { class: "viewer-sheet md viewer-code", CodeBlock { lang: ending, text } } },
                Peek::Names(names) => rsx! {
                    ul { class: "viewer-sheet viewer-names",
                        for (n, name) in names.into_iter().enumerate() { li { key: "{n}", FileIcon { name: name.clone() } span { "{name}" } } }
                    }
                },
                _ => rsx! {},
            }
            if cut { p { class: "viewer-note", "{text::FILE_PART}" } }
        }
    }
}

fn words(lines: Vec<Line>) -> Element {
    rsx! {
        for (i, (head, words)) in lines.into_iter().enumerate() {
            if head { h3 { key: "{i}", "{words}" } } else { p { key: "{i}", "{words}" } }
        }
    }
}

/// A sheet in the colours, sizes and widths of its file.
#[component]
pub fn Dressed(grid: Grid) -> Element {
    let wide: u32 = grid.widths.iter().sum();
    rsx! {
        div { class: if grid.bare { "viewer-table dressed bare" } else { "viewer-table dressed" },
            table { style: "width:{wide}px",
                colgroup { for (n, w) in grid.widths.iter().enumerate() { col { key: "{n}", style: "width:{w}px" } } }
                tbody {
                    for (i, (row, looks)) in grid.rows.iter().zip(&grid.dress).enumerate() {
                        tr { key: "{i}",
                            for (n, (cell, look)) in row.iter().zip(looks).enumerate().filter(|(_, (_, l))| l.span > 0) {
                                td { key: "{n}", colspan: "{look.span}", class: if counts(cell) { "number" } else { "" }, style: "{look.css}", "{cell}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The sheets of a table, one at a time, with their names above.
#[component]
fn Sheets(grids: Vec<Grid>) -> Element {
    let mut at = use_signal(|| 0usize);
    let Some(grid) = grids.get(at()) else {
        return rsx! {};
    };
    rsx! {
        if grids.len() > 1 {
            div { class: "viewer-tabs", role: "tablist",
                for (n, g) in grids.iter().enumerate() {
                    button { key: "{n}", role: "tab", "aria-selected": "{n == at()}", class: if n == at() { "on" } else { "" }, onclick: move |_| at.set(n),
                        if g.name.is_empty() { "{n + 1}" } else { "{g.name}" }
                    }
                }
            }
        }
        if !grid.dress.is_empty() { Dressed { key: "sheet-{at()}", grid: grid.clone() } } else if !grid.rows.is_empty() { div { class: "viewer-table",
            table {
                for (i, row) in grid.rows.iter().enumerate() {
                    tr { key: "{i}",
                        for (n, cell) in row.iter().enumerate() {
                            if i == 0 { th { key: "{n}", class: if grid.rows.get(1).is_some_and(|r| counts(&r[n])) { "number" } else { "" }, "{cell}" } } else { td { key: "{n}", class: if counts(cell) { "number" } else { "" }, "{cell}" } }
                        }
                    }
                }
            }
        } }
        for (n, chart) in grid.charts.iter().enumerate() {
            div { key: "{at()}-{n}", class: "viewer-chart", CodeOrRich { lang: "chart", text: chart.clone(), live: false } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_known() {
        for n in ["12", "-3.5", "12.5%", "1,200", "\u{20b9} 40"] {
            assert!(counts(n), "{n}");
        }
        for w in ["", "-", "2026-12-24", "Tea", "A1"] {
            assert!(!counts(w), "{w}");
        }
    }
}
