//! Clear chats or erase everything on this device.

use dioxus::prelude::*;

use crate::config::strings;
use crate::markdown::code_block::copy_to_clipboard;
use crate::state::session::{Nav, ProfileStore};
use crate::state::Ctx;
use crate::storage::extras::export;
use crate::storage::repos::{chats, memory, profiles, settings};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::inline_confirm::InlineConfirm;
use crate::ui::components::page_header::PageHeader;
use crate::ui::settings::account::backup_rows::BackupRows;

/// Data controls page.
#[component]
pub fn DataControlsPage(
    ctx: Ctx,
    mut page: Nav,
    mut profile: ProfileStore,
    mut current: Signal<Option<String>>,
    mut reload: Signal<u32>,
) -> Element {
    let mut cleared = use_signal(|| false);
    let mut copied = use_signal(|| false);
    rsx! {
        main { class: "main",
            PageHeader { title: strings::DATA_CONTROLS.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column",
                div { class: "card-list",
                    BackupRows { ctx: ctx.clone(), reload }
                    super::backup_care::BackupCare { ctx: ctx.clone() }
                    super::space::SpaceRow {}
                    button { class: "item data-row link",
                        onclick: { let ctx = ctx.clone(); move |_| { if let Ok(md) = export::markdown(&ctx.db, &ctx.owner_id) { copy_to_clipboard(&md); copied.set(true); } } },
                        span { class: "grow",
                            span { class: "action-text", "{strings::EXPORT_ALL}" }
                            span { class: "muted", if copied() { "{strings::COPIED}" } else { "{strings::EXPORT_HINT}" } }
                        }
                        Icon { glyph: Glyph::Copy }
                    }
                    div { class: "item data-row",
                        span { class: "grow",
                            span { class: "danger-text", "{strings::CLEAR_HISTORY}" }
                            span { class: "muted", if cleared() { "{strings::SAVED}" } else { "{strings::CLEAR_HISTORY_HINT}" } }
                        }
                        InlineConfirm { label: strings::CLEAR_HISTORY.to_string(), on_confirm: {
                            let ctx = ctx.clone();
                            move |()| { let _ = chats::delete_all(&ctx.db, &ctx.owner_id);
                                if let Ok(dir) = ctx.platform.data_dir() {
                                    crate::online::content::delete_all_pictures(&dir);
                                } current.set(None); reload += 1; cleared.set(true); }
                        } }
                    }
                    div { class: "item data-row",
                        span { class: "grow",
                            span { class: "danger-text", "{strings::RESET_APP}" }
                            span { class: "muted", "{strings::RESET_APP_HINT}" }
                        }
                        InlineConfirm { label: strings::RESET_APP.to_string(), on_confirm: {
                            let ctx = ctx.clone();
                            move |()| {
                                let _ = chats::delete_all(&ctx.db, &ctx.owner_id);
                                if let Ok(dir) = ctx.platform.data_dir() {
                                    crate::online::content::delete_all_pictures(&dir);
                                }
                                let _ = memory::clear(&ctx.db, &ctx.owner_id);
                                let _ = crate::storage::repos::reviews::clear(&ctx.db, &ctx.owner_id);
                                let _ = crate::storage::repos::library::clear(&ctx.db, &ctx.owner_id);
                                crate::git::hub::lab::keep(&ctx, "");
                                crate::agent::jobs::forget_of(None);
                                let _ = crate::storage::repos::code::delete_all(&ctx.db, &ctx.owner_id);
                                let _ = crate::storage::repos::pilot::clear(&ctx.db, &ctx.owner_id);
                                for p in profiles::list(&ctx.db, &ctx.owner_id).unwrap_or_default() {
                                    let _ = ctx.platform.secret_delete(&p.secret_name);
                                    let _ = profiles::delete(&ctx.db, &ctx.owner_id, &p.id);
                                }
                                for s in crate::mcp::all(&ctx) {
                                    crate::mcp::remove(&ctx, &s.id);
                                }
                                let _ = settings::clear(&ctx.db, &ctx.owner_id);
                                current.set(None);
                                page.set(crate::state::session::Page::Chat);
                                profile.save(&ctx, "", Some(None));
                            }
                        } }
                    }
                }
                p { class: "muted small pad", "{strings::STORAGE_NOTE}" }
            } }
        }
    }
}
