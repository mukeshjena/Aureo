//! Making, renaming and deleting files of the open project.

use dioxus::prelude::*;

use crate::agent::workspace::Workspace;
use crate::config::work_strings as text;
use crate::markdown::code_block::copy_to_clipboard;
use crate::state::session::{Cover, Nav};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::{action, SheetFrame};

/// Whether something is at `path` already.
fn taken(ws: &Workspace, path: &str) -> bool {
    ws.has_file(path) || ws.list(path).is_ok()
}

/// The field in which a new file or folder gets its name.
#[component]
pub fn NewEntry(
    root: String,
    into: String,
    dir: bool,
    on_done: EventHandler<Option<String>>,
) -> Element {
    let mut name = use_signal(String::new);
    let label = if dir {
        text::FOLDER_NAME
    } else {
        text::FILE_NAME
    };
    let make = use_callback(move |()| {
        let typed = name.peek().trim().trim_matches('/').to_string();
        if typed.is_empty() {
            return on_done.call(None);
        }
        let path = match into.as_str() {
            "" => typed,
            d => format!("{d}/{typed}"),
        };
        let ws = Workspace::open(&root);
        if taken(&ws, &path) {
            return crate::ui::toast(text::EXISTS);
        }
        match if dir {
            ws.mkdir(&path)
        } else {
            ws.write(&path, "")
        } {
            Ok(()) => on_done.call(Some(path)),
            Err(e) => crate::ui::toast(&e),
        }
    });
    rsx! {
        div { class: "explorer-new",
            Icon { glyph: if dir { Glyph::Folder } else { Glyph::File } }
            input { "aria-label": label, placeholder: label, autofocus: true, autocapitalize: "off", autocomplete: "off", spellcheck: "false", value: "{name}", oninput: move |e| name.set(e.value()),
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                onkeydown: move |e| match e.key() {
                    Key::Enter => { e.prevent_default(); make.call(()); }
                    Key::Escape => { e.prevent_default(); e.stop_propagation(); on_done.call(None); }
                    _ => {}
                } }
            button { class: "icon", "aria-label": text::SAVE, onclick: move |_| make.call(()), Icon { glyph: Glyph::Check } }
            button { class: "icon", "aria-label": text::DROP, onclick: move |_| on_done.call(None), Icon { glyph: Glyph::Close } }
        }
    }
}

/// What can be done with one file or folder.
#[component]
pub fn FileMenu(
    page: Nav,
    root: String,
    path: String,
    dir: bool,
    on_new: EventHandler<bool>,
    on_done: EventHandler<()>,
) -> Element {
    let mut nav = page;
    let mut name = use_signal(|| path.clone());
    let mut sure = use_signal(|| false);
    let same = name.read().trim() == path;
    // A file that is open leaves the screen with its old name.
    let shut = {
        let old = path.clone();
        move |mut nav: Nav| {
            let gone = matches!(&*nav.cover.peek(), Some(Cover::File(p)) if *p == old || p.starts_with(&format!("{old}/")));
            if gone {
                nav.cover.set(None);
            }
            nav.sheet.set(None);
        }
    };
    let shut_too = shut.clone();
    let (r_move, r_del) = (root.clone(), root);
    let (p_move, p_copy, p_del) = (path.clone(), path.clone(), path.clone());
    rsx! {
        SheetFrame { page, label: text::FILE_OPTIONS.to_string(), form: true,
            div { class: "rename-row",
                input { "aria-label": text::RENAME, value: "{name}", autocapitalize: "off", spellcheck: "false", oninput: move |e| name.set(e.value()) }
                button { class: "solid", disabled: same || name.read().trim().is_empty(), onclick: move |_| {
                    let to = name.peek().trim().trim_matches('/').to_string();
                    let ws = Workspace::open(&r_move);
                    if taken(&ws, &to) { return crate::ui::toast(text::EXISTS); }
                    match ws.rename(&p_move, &to) {
                        Ok(()) => { shut(nav); on_done.call(()); }
                        Err(e) => crate::ui::toast(&e),
                    }
                }, "{text::SAVE}" }
            }
            if dir {
                {action(Glyph::NewFile, text::NEW_FILE, move |_| { nav.sheet.set(None); on_new.call(false); })}
                {action(Glyph::NewFolder, text::NEW_FOLDER, move |_| { nav.sheet.set(None); on_new.call(true); })}
            }
            {action(Glyph::Copy, text::COPY_PATH, move |_| { copy_to_clipboard(&p_copy); crate::ui::copied(); nav.sheet.set(None); })}
            button { class: "sheet-row danger-row", onclick: move |_| {
                    if !sure() { return sure.set(true); }
                    match Workspace::open(&r_del).delete(&p_del) {
                        Ok(()) => { shut_too(nav); on_done.call(()); }
                        Err(e) => crate::ui::toast(&e),
                    }
                },
                Icon { glyph: Glyph::Trash } span { if sure() { "{text::DELETE_SURE}" } else { "{text::DELETE}" } }
            }
        }
    }
}
