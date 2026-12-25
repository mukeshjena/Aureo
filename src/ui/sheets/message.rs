//! Actions for one message.

use dioxus::prelude::*;

use super::{action, SheetFrame};
use crate::config::{strings, work_strings as words};
use crate::domain::{Message, MessageKind};
use crate::markdown::code_block::{copy_to_clipboard, share_or_copy};
use crate::markdown::rich::said::readable;
use crate::online::content;
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::storage::repos::memory::Change;
use crate::ui::components::icon::Glyph;
use crate::ui::learn::Kept;
use crate::ui::pages::chat_support::fork;
use crate::ui::pages::memory_page::change;

#[component]
pub fn MessageSheet(
    ctx: Ctx,
    mut page: Nav,
    mut current: Signal<Option<String>>,
    mut reload: Signal<u32>,
    message: Message,
    busy: bool,
    can_regen: bool,
    on_edit: EventHandler<String>,
    on_regen: EventHandler<()>,
    /// There are messages after this one.
    can_rewind: bool,
    on_rewind: EventHandler<()>,
) -> Element {
    let said = content::ticked(&message.content, &use_context::<Kept>().now(&message.id));
    let said = match message.kind {
        MessageKind::Assistant => readable(&said),
        _ => said,
    };
    let (copy, fact) = (said.clone(), said.clone());
    let id = message.id.clone();
    let (c_keep, kept) = (ctx.clone(), said.clone());
    let shared = said;
    let (chat_id, at, c_branch) = (message.chat_id.clone(), message.id.clone(), ctx.clone());
    let editable = message.kind == MessageKind::User && !busy;
    rsx! {
        SheetFrame { page, label: strings::MESSAGE_ACTIONS.to_string(),
            {action(Glyph::Copy, strings::COPY, move |_| {
                copy_to_clipboard(&copy);
                crate::ui::copied();
                page.sheet.set(None);
            })}
            if editable {
                {action(Glyph::Edit, words::REWIND_EDIT, move |_| {
                    page.sheet.set(None);
                    on_edit.call(id.clone());
                })}
            }
            if can_regen {
                {action(Glyph::Rotate, strings::REGENERATE, move |_| {
                    page.sheet.set(None);
                    on_regen.call(());
                })}
            }
            {action(Glyph::Share, strings::SHARE, move |_| {
                share_or_copy(&shared);
                page.sheet.set(None);
            })}
            if message.kind == MessageKind::User {
                {action(Glyph::Archive, strings::PROMPT_KEEP, move |_| {
                    super::prompts::keep(&c_keep, &kept);
                    crate::ui::toast(strings::PROMPT_KEPT);
                    page.sheet.set(None);
                })}
            }
            {action(Glyph::Fork, strings::BRANCH, move |_| {
                if let Some(new) = fork(&c_branch, &chat_id, &at) {
                    reload += 1;
                    current.set(Some(new));
                }
                page.sheet.set(None);
            })}
            if message.kind == MessageKind::Assistant && can_rewind {
                {action(Glyph::RotateLeft, words::REWIND, move |_| {
                    page.sheet.set(None);
                    on_rewind.call(());
                })}
            }
            {action(Glyph::Memory, strings::REMEMBER_THIS, move |_| {
                if change(&ctx, Change::Add(fact.clone())) {
                    crate::ui::toast(strings::REMEMBERED);
                }
                page.sheet.set(None);
            })}
        }
    }
}
