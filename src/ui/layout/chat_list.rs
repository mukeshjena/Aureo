//! Chat list: pinned first, then by day, with rename, pin and delete. Long lists are drawn a
//! part at a time, the next one when scrolling comes near the end.

mod groups;
pub mod leaving;
mod row;
mod words;

use dioxus::prelude::*;

use super::shell::PhoneView;
use crate::config::strings;
use crate::state::session::{Nav, Page};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::{chats, settings};
use crate::ui::chat_actions::KEY_TEMP_CHAT;
use groups::{offset, sections};
use leaving::Leaving;
use row::ChatRow;

/// Chats drawn at first, and added each time.
const PART: usize = 30;

/// The list area of the sidebar.
#[component]
pub fn ChatList(
    ctx: Ctx,
    view: Signal<PhoneView>,
    current: Signal<Option<String>>,
    reload: Signal<u32>,
    mut page: Nav,
) -> Element {
    let renaming = use_signal(|| None::<String>);
    let mut shown = use_signal(|| PART);
    let leaving = use_context::<Leaving>();
    let reader = ctx.clone();
    let list = use_memo(move || {
        let _ = reload();
        let (db, me) = (&reader.db, &reader.owner_id);
        let hidden = chats::archived(db, me).unwrap_or_default();
        let away = leaving::waiting(db, me);
        let temp = settings::get(db, me, KEY_TEMP_CHAT).ok().flatten();
        let mut all = chats::list(db, me).unwrap_or_default();
        all.retain(|c| {
            !hidden.contains(&c.id) && !away.contains(&c.id) && Some(&c.id) != temp.as_ref()
        });
        all
    });
    // The drawer always opens at the top.
    use_effect(move || {
        if view() == PhoneView::List {
            shown.set(PART);
            document::eval("window.aureoSide && window.aureoSide.top()");
        }
    });
    // Whether there is enough to scroll may have changed.
    use_effect(move || {
        let _ = (list.read().len(), shown());
        document::eval("window.aureoSide && window.aureoSide.look()");
    });
    let open = use_callback(move |id: String| {
        current.set(Some(id));
        page.set(Page::Chat);
        view.set(PhoneView::Chat);
    });
    let now = now_secs();
    let (parts, more) = sections(list(), shown(), now, offset(&ctx, now));
    let here = current().filter(|_| page.get() == Page::Chat);
    let back = (leaving.back)();
    rsx! {
        div { class: "list",
            if parts.is_empty() { div { class: "empty-list muted", "{strings::NO_CHATS}" } }
            for (label, rows) in parts {
                h2 { key: "{label}", class: "group-label", "{label}" }
                for c in rows {
                    ChatRow { key: "{c.id}-{back}", ctx: ctx.clone(), page, active: here.as_ref() == Some(&c.id), chat: c, reload, renaming, on_open: move |id| open.call(id) }
                }
            }
            // Pressed by itself when scrolling comes near.
            if more { button { class: "chats-more", onclick: move |_| shown += PART, "{strings::SHOW_MORE}" } }
        }
    }
}
