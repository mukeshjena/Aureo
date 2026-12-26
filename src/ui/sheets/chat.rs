//! Options for one chat, and its instructions editor.

use dioxus::prelude::*;

use super::{action, SheetFrame, SideFrame};
use crate::config::{care_strings as text, strings, work_strings as words};
use crate::domain::Chat;
use crate::learn::words::readable;
use crate::markdown::code_block::share_or_copy;
use crate::services::backup::chat_export::{render, ChatFormat};
use crate::state::session::{Nav, Sheet};
use crate::state::{versions, Ctx};
use crate::storage::repos::{chats, marks};
use crate::ui::chat_actions::runs::Runs;
use crate::ui::chat_panels::instructions::ChatInstructions;
use crate::ui::components::icon::Glyph;

fn find(ctx: &Ctx, id: &str) -> Option<Chat> {
    chats::list(&ctx.db, &ctx.owner_id)
        .ok()?
        .into_iter()
        .find(|c| c.id == id)
}

/// Renders whichever chat sheet is open, over both the sidebar and the chat.
#[component]
pub fn ChatSheets(
    ctx: Ctx,
    page: Nav,
    current: Signal<Option<String>>,
    mut reload: Signal<u32>,
) -> Element {
    let (id, editing) = match (page.sheet)() {
        Some(Sheet::ChatMenu) => (current(), false),
        Some(Sheet::Chat(id)) => (Some(id), false),
        Some(Sheet::Instructions(id)) => (Some(id), true),
        Some(Sheet::Folder(id)) => {
            return rsx! { super::folder::FolderSheet { key: "{id}", ctx, page, chat: id, reload } }
        }
        _ => (None, false),
    };
    let Some(chat) = id.and_then(|id| find(&ctx, &id)) else {
        return rsx! {};
    };
    if editing {
        return rsx! {
            SheetFrame { page, title: strings::CHAT_INSTRUCTIONS.to_string(), form: true,
                ChatInstructions { key: "{chat.id}", ctx: ctx.clone(), chat: chat.clone(), on_saved: move |_| reload += 1 }
            }
        };
    }
    rsx! { ChatOptions { key: "{chat.id}", ctx, page, chat, current, reload } }
}

#[component]
fn ChatOptions(
    ctx: Ctx,
    mut page: Nav,
    chat: Chat,
    mut current: Signal<Option<String>>,
    mut reload: Signal<u32>,
) -> Element {
    let runs = use_context::<Runs>();
    let mut title = use_signal(|| chat.title.clone());
    let mut sure = use_signal(|| false);
    let (id, pinned) = (chat.id.clone(), chat.pinned);
    let (c_name, c_pin, c_copy, c_arch, c_del) =
        (ctx.clone(), ctx.clone(), ctx.clone(), ctx.clone(), ctx);
    let (id_name, id_pin, id_ins, id_arch, id_del) =
        (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
    let (exported, printed) = (chat.clone(), chat.clone());
    let (c_pdf, id_dir) = (c_copy.clone(), id.clone());
    let here = current.read().as_deref() == Some(id.as_str());
    // Leaving an open chat returns to an empty one.
    let mut leave = move |gone: &str| {
        if current.peek().as_deref() == Some(gone) {
            current.set(None);
        }
    };
    rsx! {
        SideFrame { page, title: strings::CHAT_OPTIONS.to_string(),
            div { class: "rename-row",
                input { value: "{title}", "aria-label": strings::RENAME, oninput: move |e| title.set(e.value()) }
                button { class: "solid", disabled: title.read().trim().is_empty() || *title.read() == chat.title,
                    onclick: move |_| {
                        let t = title.read().trim().to_string();
                        let _ = chats::rename(&c_name.db, &c_name.owner_id, &id_name, &t);
                        reload += 1;
                        page.sheet.set(None);
                    },
                    "{strings::SAVE}" }
            }
            div { class: "side-block",
            {action(Glyph::Pin, if pinned { strings::UNPIN } else { strings::PIN }, move |_| {
                let _ = chats::set_pinned(&c_pin.db, &c_pin.owner_id, &id_pin, !pinned);
                reload += 1;
                page.sheet.set(None);
            })}
            if here {
                {action(Glyph::Search, strings::FIND_IN_CHAT, move |_| {
                    page.sheet.set(None);
                    page.finding.set(true);
                })}
            }
            {action(Glyph::Sliders, strings::CHAT_INSTRUCTIONS, move |_| page.sheet.set(Some(Sheet::Instructions(id_ins.clone()))))}
            {action(Glyph::Folder, text::FOLDER, move |_| page.sheet.set(Some(Sheet::Folder(id_dir.clone()))))}
            {action(Glyph::File, text::AS_PDF, move |_| {
                let ticked = marks::of_chat(&c_pdf.db, &c_pdf.owner_id, &printed.id);
                let path = readable(versions::load(&c_pdf, &printed.id).1, &ticked.unwrap_or_default());
                let html = crate::services::backup::paper::page(&printed, &path);
                if !crate::platform::print(&printed.title, &html) { crate::ui::toast(text::NO_PRINT); }
                page.sheet.set(None);
            })}
            {action(Glyph::Share, strings::SHARE_CHAT, move |_| {
                let ticked = marks::of_chat(&c_copy.db, &c_copy.owner_id, &exported.id);
                let path = versions::load(&c_copy, &exported.id).1;
                let path = readable(path, &ticked.unwrap_or_default());
                share_or_copy(&render(&exported, &path, ChatFormat::Markdown));
                page.sheet.set(None);
            })}
            if here {
                {action(Glyph::Usage, words::CONTEXT, move |_| page.sheet.set(Some(Sheet::ChatContext)))}
            }
            }
            div { class: "side-block",
            {action(Glyph::Archive, strings::ARCHIVE, move |_| {
                let _ = chats::set_archived(&c_arch.db, &c_arch.owner_id, &id_arch, true);
                leave(&id_arch);
                reload += 1;
                crate::ui::toast(strings::ARCHIVED_DONE);
                page.sheet.set(None);
            })}
            button { class: "sheet-row danger-row",
                onclick: move |_| {
                    if !sure() {
                        sure.set(true);
                        return;
                    }
                    runs.discard(&id_del);
                    let _ = chats::delete(&c_del.db, &c_del.owner_id, &id_del);
                    leave(&id_del);
                    reload += 1;
                    page.sheet.set(None);
                },
                crate::ui::components::icon::Icon { glyph: Glyph::Trash }
                span { if sure() { "{strings::DELETE_CONFIRM}" } else { "{strings::DELETE_CHAT}" } }
            }
            }
        }
    }
}
