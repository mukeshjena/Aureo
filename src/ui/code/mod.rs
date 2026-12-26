//! The Code section: projects, and the agent working inside the open one.

mod access;
pub mod compose;
pub mod desk;
pub mod explorer;
mod jobs;
mod moves;
pub mod projects;
pub mod session;
pub mod sheets;
mod side;

use dioxus::prelude::*;

use crate::state::session::Nav;
use crate::state::Ctx;
use crate::storage::repos::code;
use crate::ui::layout::shell::PhoneView;

#[component]
pub fn CodePage(ctx: Ctx, view: Signal<PhoneView>, page: Nav) -> Element {
    // Raised when another conversation was opened.
    let _ = (page.version)();
    let open = (page.project)().and_then(|id| code::get(&ctx.db, &ctx.owner_id, &id));
    match open {
        Some(p) => {
            // A key only makes a component anew when it is one of a list.
            rsx! {
                for id in [p.id.clone()] { access::AskFiles { key: "{id}", root: p.root.clone() } }
                for talk in [p.session] {
                    session::Session { key: "{p.id}-{talk}", ctx: ctx.clone(), view, page, id: p.id.clone(), talk }
                }
            }
        }
        None => rsx! {
            access::AskFiles {}
            projects::Projects { ctx: ctx.clone(), view, page }
        },
    }
}
