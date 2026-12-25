//! Deleting a session with a short time to change one's mind.

use std::time::Duration;

use dioxus::prelude::*;

use crate::agent::{jobs, run};
use crate::config::code_strings as text;
use crate::state::session::{drafts, Nav};
use crate::state::Ctx;
use crate::storage::repos::code::{self, Place};
use crate::storage::repos::settings;

/// How long "Undo" is offered.
const GRACE: Duration = Duration::from_millis(4500);

/// The session that can be brought back now, and whether it was the open one.
static LAST: GlobalSignal<Option<(Place, bool)>> = Signal::global(|| None);
/// Raised when one was brought back: its row is drawn anew, the old one fell to dust.
pub static BACK: GlobalSignal<u32> = Signal::global(|| 0);

/// Takes a session away; `false` when that was not possible. The one that was open gives way
/// to the newest of the others.
pub fn delete(ctx: &Ctx, at: &Place) -> bool {
    let (db, me) = (&ctx.db, &ctx.owner_id);
    if run::is_working(at) {
        crate::ui::toast(text::STOP_FIRST);
        return false;
    }
    let open = code::get(db, me, &at.project).is_some_and(|p| p.session == at.session);
    if let Err(e) = code::set_aside(db, me, at) {
        crate::ui::toast(&e.to_string());
        return false;
    }
    if open {
        let left = code::talks(db, me, &at.project).unwrap_or_default();
        let next = left.first().map(|t| t.session);
        if let Some(next) = next.or_else(|| code::fresh(db, &at.project).ok()) {
            let _ = code::open(db, me, &at.project, next);
        }
    }
    *LAST.write() = Some((at.clone(), open));
    let (ctx, at) = (ctx.clone(), at.clone());
    dioxus::core::spawn_forever(async move {
        tokio::time::sleep(GRACE).await;
        if LAST.peek().as_ref().is_some_and(|(last, _)| *last == at) {
            *LAST.write() = None;
        }
        end(&ctx, &at);
    });
    true
}

/// Its time is over; nothing happens to one that was brought back.
fn end(ctx: &Ctx, at: &Place) {
    let (db, me) = (&ctx.db, &ctx.owner_id);
    if !code::drop_aside(db, me, Some(at)).unwrap_or_default() {
        return;
    }
    run::forget(at);
    // What it left running goes with it.
    jobs::forget(at);
    // Its number may be given out again.
    drafts::set(&at.key(), "");
    let _ = settings::set(db, me, &format!("code.hint.{}", at.key()), "");
}

/// "Session deleted", with the way back.
#[component]
pub fn SessionUndo(ctx: Ctx, page: Nav) -> Element {
    let Some((at, open)) = LAST() else {
        return rsx! {};
    };
    let mut nav = page;
    rsx! {
        // One of a list, so the next one comes in anew.
        for at in [at] {
            div { key: "{at.key()}", class: "undo-bar", role: "status",
                span { "{text::SESSION_DELETED}" }
                button { onclick: { let ctx = ctx.clone(); move |_| {
                        *LAST.write() = None;
                        let (db, me) = (&ctx.db, &ctx.owner_id);
                        if let Err(e) = code::bring_back(db, me, &at) {
                            crate::ui::toast(&e.to_string());
                            return;
                        }
                        if open {
                            let _ = code::open(db, me, &at.project, at.session);
                        }
                        *BACK.write() += 1;
                        nav.version += 1;
                    } }, "{text::UNDO}" }
            }
        }
    }
}
