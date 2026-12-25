//! Going back to one message of a conversation, or on from it in a new one.

use dioxus::prelude::*;

use crate::agent::undo::turn_at;
use crate::config::work_strings as text;
use crate::state::Ctx;
use crate::storage::repos::code;
use crate::ui::code::desk::Desk;
use crate::ui::code::session::entry::Ask;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::SheetFrame;

#[component]
pub fn PointSheet(ctx: Ctx, desk: Desk, at: i64, on_ask: EventHandler<Ask>) -> Element {
    let mut page = desk.page;
    let (db, me) = (&ctx.db, &ctx.owner_id);
    let here = desk.place();
    let all = code::entries(db, me, &here).unwrap_or_default();
    let turn = turn_at(&all, at);
    let words = all
        .into_iter()
        .find(|e| e.id == at)
        .map(|e| e.content)
        .unwrap_or_default();
    let touched = code::before(db, me, &here, turn).unwrap_or_default().len();
    let choices = [
        (
            Glyph::RotateLeft,
            text::REWIND_ALL,
            text::REWIND_ALL_HINT,
            Ask::Rewind(at, true),
            touched > 0,
        ),
        (
            Glyph::RotateLeft,
            if touched > 0 {
                text::REWIND_TALK
            } else {
                text::REWIND
            },
            if touched > 0 {
                text::REWIND_TALK_HINT
            } else {
                text::REWIND_ALL_HINT
            },
            Ask::Rewind(at, false),
            true,
        ),
        (
            Glyph::Fork,
            text::FORK,
            text::FORK_HINT,
            Ask::Fork(at, words),
            true,
        ),
    ];
    rsx! {
        SheetFrame { page, label: text::REWIND.to_string(), form: true,
            for (glyph, label, hint, ask, shown) in choices {
                if shown {
                    button { key: "{label}", class: "menu-row", onclick: move |_| { page.sheet.set(None); on_ask.call(ask.clone()); },
                        Icon { glyph }
                        span { class: "grow", strong { "{label}" } small { "{hint}" } }
                    }
                }
            }
        }
    }
}
