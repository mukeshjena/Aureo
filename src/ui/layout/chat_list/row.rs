//! One chat of the sidebar. A swipe to the left shows pin, rename and delete.

use dioxus::prelude::*;

use super::leaving::Leaving;
use crate::config::strings;
use crate::domain::Chat;
use crate::state::session::{Nav, Sheet};
use crate::state::Ctx;
use crate::storage::repos::chats;
use crate::ui::chat_actions::runs::Runs;
use crate::ui::components::icon::{Glyph, Icon};

#[component]
pub fn ChatRow(
    ctx: Ctx,
    page: Nav,
    chat: Chat,
    active: bool,
    reload: Signal<u32>,
    /// The chat whose name is being changed.
    renaming: Signal<Option<String>>,
    on_open: EventHandler<String>,
) -> Element {
    let mut page = page;
    let runs = use_context::<Runs>();
    let leaving = use_context::<Leaving>();
    let mut draft = use_signal(String::new);
    // A reply that is being written changes many times a second; the row only cares whether.
    let watched = chat.id.clone();
    let busy = use_memo(move || runs.is_running(&watched));
    let id = chat.id.clone();
    let save = use_callback({
        let (ctx, id) = (ctx.clone(), chat.id.clone());
        move |()| {
            let title = draft.peek().trim().to_string();
            if !title.is_empty() {
                let _ = chats::rename(&ctx.db, &ctx.owner_id, &id, &title);
                reload += 1;
            }
            renaming.set(None);
        }
    });
    let (title, pinned) = (chat.title.clone(), chat.pinned);
    let (id_open, id_menu, id_pin, id_name, id_gone) =
        (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
    let (c_pin, c_gone) = (ctx.clone(), ctx);
    let naming = renaming.read().as_deref() == Some(id.as_str());
    rsx! {
        div { id: "chat-{id}", class: if active { "swipe active" } else { "swipe" },
            if naming {
                div { class: "row editing",
                    input { class: "rename", "aria-label": strings::RENAME, value: "{draft}", autofocus: true,
                        onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                        oninput: move |e| draft.set(e.value()),
                        onkeydown: move |e| match e.key() {
                            Key::Enter if !e.is_composing() => save.call(()),
                            Key::Escape => { e.prevent_default(); e.stop_propagation(); renaming.set(None); }
                            _ => {}
                        } }
                }
            } else {
                button { class: "row", dir: "auto", title: "{title}", "aria-current": if active { Some("page") } else { None },
                    onclick: move |_| on_open.call(id_open.clone()),
                    oncontextmenu: move |e| { e.prevent_default(); page.sheet.set(Some(Sheet::Chat(id_menu.clone()))); },
                    if pinned { span { class: "pin", Icon { glyph: Glyph::Pin } } }
                    if chat.origin_chat_id.is_some() { span { class: "pin fork", title: strings::FORK_MARK, "aria-label": strings::FORK_MARK, Icon { glyph: Glyph::Fork } } }
                    "{title}"
                    if busy() { span { class: "busy-dot", role: "status", "aria-label": strings::THINKING } }
                }
            }
            div { class: "swipe-actions",
                if naming {
                    button { class: "act ok", "aria-label": strings::SAVE, onclick: move |_| save.call(()), Icon { glyph: Glyph::Check } }
                    button { class: "act", "aria-label": strings::CANCEL, onclick: move |_| renaming.set(None), Icon { glyph: Glyph::Close } }
                } else {
                    button { class: if pinned { "act on" } else { "act" }, "aria-label": if pinned { strings::UNPIN } else { strings::PIN },
                        onclick: move |_| { let _ = chats::set_pinned(&c_pin.db, &c_pin.owner_id, &id_pin, !pinned); reload += 1; },
                        Icon { glyph: Glyph::Pin } }
                    button { class: "act", "aria-label": strings::RENAME,
                        onclick: move |_| { draft.set(title.clone()); renaming.set(Some(id_name.clone())); },
                        Icon { glyph: Glyph::Edit } }
                    button { class: "act danger", "aria-label": strings::DELETE_CHAT,
                        onclick: move |_| {
                            leaving.begin(&c_gone, &id_gone);
                            crate::ui::dust(&format!("#chat-{id_gone}"), move || reload += 1);
                        },
                        Icon { glyph: Glyph::Trash } }
                }
            }
        }
    }
}
