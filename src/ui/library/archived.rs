//! Archived chats: open one, or move it back to the sidebar.

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::{Nav, Page};
use crate::state::Ctx;
use crate::storage::repos::chats;
use crate::ui::components::page_header::PageHeader;
use crate::ui::layout::shell::PhoneView;

#[component]
pub fn ArchivedPage(
    ctx: Ctx,
    mut page: Nav,
    mut current: Signal<Option<String>>,
    mut reload: Signal<u32>,
    mut view: Signal<PhoneView>,
) -> Element {
    let _ = reload();
    let hidden = chats::archived(&ctx.db, &ctx.owner_id).unwrap_or_default();
    let mut list = chats::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    list.retain(|c| hidden.contains(&c.id));
    rsx! {
        main { class: "main",
            PageHeader { title: strings::ARCHIVED_CHATS.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column",
                if list.is_empty() {
                    p { class: "muted center", "{strings::ARCHIVED_EMPTY}" }
                } else {
                    div { class: "card-list",
                        for c in list {
                            {
                                let (open, back) = (c.id.clone(), c.id.clone());
                                let ctx = ctx.clone();
                                rsx! {
                                    div { key: "{c.id}", class: "item",
                                        button { class: "grow archived-title", onclick: move |_| {
                                            current.set(Some(open.clone()));
                                            page.set(Page::Chat);
                                            view.set(PhoneView::Chat);
                                        }, "{c.title}" }
                                        button { class: "outline", onclick: move |_| {
                                            let _ = chats::set_archived(&ctx.db, &ctx.owner_id, &back, false);
                                            reload += 1;
                                        }, "{strings::UNARCHIVE}" }
                                    }
                                }
                            }
                        }
                    }
                }
            } }
        }
    }
}
