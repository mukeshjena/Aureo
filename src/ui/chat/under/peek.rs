//! What is in a file, drawn small: a page, a table, a slide.

use dioxus::prelude::*;

use super::read::Dressed;
use crate::made::Peek;
use crate::markdown::rich::still;
use crate::ui::components::file_icon::{tone, FileIcon};

#[component]
pub fn Look(name: String, peek: Peek) -> Element {
    match peek {
        Peek::Picture(src) => rsx! { img { class: "peek-picture", src: "{src}", alt: "{name}" } },
        Peek::Page(src) => rsx! { span { class: "peek peek-page", img { src: "{src}", alt: "" } } },
        Peek::Table(grids) => {
            let grid = grids.into_iter().next().unwrap_or_default();
            if !grid.dress.is_empty() {
                return rsx! { span { class: "peek peek-table peek-look", Dressed { grid } } };
            }
            let rows = grid.rows;
            let columns = rows.first().map_or(1, Vec::len);
            rsx! {
            span { class: "peek peek-table",
                span { class: "peek-rows", style: "--n: {columns}",
                    for (i, row) in rows.into_iter().enumerate() {
                        for (n, cell) in row.into_iter().enumerate() {
                            span { key: "{i}-{n}", class: if i == 0 { "peek-top" } else { "" }, "{cell}" }
                        }
                    }
                }
            }
            }
        }
        Peek::Slides(slides) => rsx! {
            span { class: "peek peek-slide", dangerous_inner_html: slides.into_iter().next().map(|s| s.html).unwrap_or_default() }
        },
        Peek::Paper(lines) => rsx! {
            span { class: "peek peek-paper", span { class: "peek-sheet",
                for (i, (head, words)) in lines.into_iter().enumerate() { span { key: "{i}", class: if head { "peek-head" } else { "" }, "{words}" } }
            } }
        },
        Peek::Code(words) | Peek::Marked(words) => {
            rsx! { span { class: "peek peek-code", "{words}" } }
        }
        Peek::Web(page) => {
            let (still, rights) = still(&page);
            rsx! { span { class: "peek peek-web", iframe { srcdoc: "{still}", "sandbox": rights, tabindex: "-1", "aria-hidden": "true", title: "" } } }
        }
        Peek::Names(names) => rsx! {
            span { class: "peek peek-names",
                for name in names { span { key: "{name}", FileIcon { name: name.clone() } "{name}" } }
            }
        },
        Peek::None => {
            let (mark, colour) = tone(&name);
            rsx! { span { class: "peek peek-none", style: "--tone: {colour}", "{mark}" } }
        }
    }
}
