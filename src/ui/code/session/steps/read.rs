//! A file that was read: its name leads to it, with the part that was read beside the name and
//! the folder below.

use dioxus::prelude::*;

use super::StepRow;
use crate::ui::code::desk::Desk;

#[component]
pub fn ReadStep(row: StepRow, path: String, desk: Desk) -> Element {
    rsx! {
        div { class: "step ok",
            button { class: "step-line read-line", title: "{path}", onclick: move |_| desk.open_file(path.clone()),
                span { class: "step-tool", "{row.tool}" }
                span { class: "read-what",
                    span { class: "read-name", "{row.title}" }
                    if !row.part.is_empty() { span { class: "read-part", " {row.part}" } }
                    if !row.folder.is_empty() { small { class: "read-folder", "{row.folder}" } }
                }
            }
        }
    }
}
