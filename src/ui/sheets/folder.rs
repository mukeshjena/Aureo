//! Moving a chat into a folder.

use dioxus::prelude::*;

use super::SheetFrame;
use crate::config::{care_strings as text, strings};
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::storage::repos::folders;
use crate::ui::components::icon::{Glyph, Icon};

#[component]
pub fn FolderSheet(ctx: Ctx, page: Nav, chat: String, reload: Signal<u32>) -> Element {
    let mut page = page;
    let mut reload = reload;
    let mut name = use_signal(String::new);
    let all = folders::of_all(&ctx.db, &ctx.owner_id).unwrap_or_default();
    let now = all.get(&chat).cloned();
    let put = use_callback(move |to: String| {
        let _ = folders::put(&ctx.db, &ctx.owner_id, &chat, &to);
        reload += 1;
        page.sheet.set(None);
    });
    rsx! {
        SheetFrame { page, title: text::FOLDER.to_string(), form: true,
            div { class: "drop-list",
                for f in folders::names(&all) {
                    button { key: "{f}", class: "drop-row", "aria-pressed": now.as_ref() == Some(&f), onclick: { let f = f.clone(); move |_| put.call(f.clone()) },
                        Icon { glyph: Glyph::Folder } span { class: "drop-name", "{f}" } if now.as_ref() == Some(&f) { Icon { glyph: Glyph::Check } }
                    }
                }
                if now.is_some() {
                    button { class: "drop-row", onclick: move |_| put.call(String::new()), Icon { glyph: Glyph::Close } span { class: "drop-name", "{text::FOLDER_OUT}" } }
                }
            }
            div { class: "rename-row",
                input { value: "{name}", placeholder: text::FOLDER_NEW, "aria-label": text::FOLDER_NEW, oninput: move |e| name.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter && !name.peek().trim().is_empty() { put.call(name.peek().clone()); } }
                button { class: "solid", disabled: name.read().trim().is_empty(), onclick: move |_| put.call(name.peek().clone()), "{strings::SAVE}" }
            }
        }
    }
}
