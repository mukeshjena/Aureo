//! The popups and the side panel of a coding project.

mod context;
mod model;
mod options;
mod point;
pub mod talks;

use dioxus::prelude::*;

use super::compose::Command;
use super::desk::Desk;
use super::jobs::JobsSheet;
use super::session::entry::Ask;
use crate::state::session::Sheet;
use crate::state::Ctx;

/// Whichever sheet of the project is open.
#[component]
pub fn CodeSheets(
    ctx: Ctx,
    id: String,
    desk: Desk,
    on_command: EventHandler<Command>,
    on_ask: EventHandler<Ask>,
) -> Element {
    let open = (desk.page.sheet)();
    match open {
        Some(Sheet::CodeOptions) => {
            rsx! { options::OptionsSheet { ctx, desk, id, on_command } }
        }
        Some(Sheet::CodeModel) => rsx! { model::ModelSheet { ctx, desk, id } },
        Some(Sheet::CodeTalks) => rsx! { talks::TalksSheet { ctx, desk, id } },
        Some(Sheet::CodeContext) => rsx! { context::ContextSheet { ctx, desk, id, on_command } },
        Some(Sheet::CodeJobs) => rsx! { JobsSheet { desk } },
        Some(Sheet::CodePoint(at)) => {
            rsx! { point::PointSheet { key: "{at}", ctx, desk, at, on_ask } }
        }
        _ => rsx! {},
    }
}
