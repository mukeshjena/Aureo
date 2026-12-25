//! Quiet shapes of what is on its way, so that nothing jumps when it arrives.

use dioxus::prelude::*;

use crate::config::strings;

/// What the shapes stand for.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// Rows with a mark and two lines.
    #[default]
    List,
    /// A question and its answer.
    Talk,
    /// Lines of a file.
    Code,
    Picture,
}

/// Widths that repeat, in percent, so that lines look like text.
const WIDE: [u8; 7] = [72, 48, 86, 34, 64, 92, 55];

fn wide(i: u8) -> u8 {
    WIDE[usize::from(i) % WIDE.len()]
}

/// `rows` shapes. They fade in after a moment: what loads at once shows none.
#[component]
pub fn Skeleton(rows: u8, #[props(default)] shape: Shape) -> Element {
    let class = match shape {
        Shape::List => "skel",
        Shape::Talk => "skel skel-talk",
        Shape::Code => "skel skel-code",
        Shape::Picture => "skel skel-picture",
    };
    rsx! {
        div { class, role: "status", "aria-label": strings::CHECKING,
            match shape {
                Shape::List => rsx! {
                    for i in 0..rows {
                        div { key: "{i}", class: "skel-row",
                            i { class: "skel-tile" }
                            span { class: "skel-lines", i { style: "width: {wide(i)}%" } i { class: "low", style: "width: {wide(i + 3)}%" } }
                        }
                    }
                },
                Shape::Talk => rsx! {
                    for i in 0..rows {
                        div { key: "{i}", class: "skel-lines",
                            i { class: "said" }
                            for n in 0..3 { i { key: "{n}", style: "width: {wide(i + n + 2)}%" } }
                        }
                    }
                },
                Shape::Code => rsx! { for i in 0..rows { i { key: "{i}", style: "width: {wide(i)}%; margin-left: {(i % 3) * 14}px" } } },
                Shape::Picture => rsx! { i {} },
            }
        }
    }
}
