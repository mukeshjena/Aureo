//! Picking the model a project works with.

use dioxus::prelude::*;

use crate::config::code_strings as text;
use crate::failover::crew;
use crate::failover::notice::ARROW;
use crate::state::routes::KEY_CODE_MODEL;
use crate::state::session::Page;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{self, Kind, Place};
use crate::storage::repos::{profiles, settings};
use crate::ui::chat_panels::model_panel::ModelPanel;
use crate::ui::code::desk::{models, Desk};
use crate::ui::sheets::SheetFrame;

/// Leaves a line in the conversation where the model changed, once there is a conversation.
fn note_switch(ctx: &Ctx, at: &Place, from: Option<&str>, to: &str) {
    let all = profiles::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    let name = |id: &str| all.iter().find(|p| p.id == id).map(|p| p.name.clone());
    let Some((a, b)) = from.filter(|f| *f != to).and_then(name).zip(name(to)) else {
        return;
    };
    let entries = code::entries(&ctx.db, &ctx.owner_id, at).unwrap_or_default();
    if !entries.is_empty() {
        let line = format!("{a}{ARROW}{b}");
        let (kind, meta) = (Kind::Note, code::MODEL_NOTE);
        let _ = code::append(&ctx.db, &ctx.owner_id, at, kind, &line, meta, now_secs());
    }
}

#[component]
pub fn ModelSheet(ctx: Ctx, desk: Desk, id: String) -> Element {
    let mut page = desk.page;
    let project = code::get(&ctx.db, &ctx.owner_id, &id);
    let selected = project.and_then(|p| models(&ctx, &p).1).map(|p| p.id);
    let store = ctx.clone();
    rsx! {
        SheetFrame { page, label: text::MODEL.to_string(),
            div {
                ModelPanel { ctx, selected, version: desk.version,
                    on_pick: move |pick: String| {
                        crew::picked_anew(&[&desk.place().key()]);
                        let _ = settings::set(&store.db, &store.owner_id, KEY_CODE_MODEL, &pick);
                        if let Some(mut p) = code::get(&store.db, &store.owner_id, &id) {
                            let before = store.project_model(p.profile_id.as_ref());
                            p.profile_id = Some(pick.clone());
                            let _ = code::update(&store.db, &store.owner_id, &p);
                            note_switch(&store, &desk.place(), before.as_deref(), &pick);
                        }
                        desk.changed();
                        page.sheet.set(None);
                    },
                    on_manage: move |_| { page.sheet.set(None); page.set(Page::Providers); }
                }
            }
        }
    }
}
