//! A plain folder list, for phones where the app may read the whole storage.

use std::path::PathBuf;

use dioxus::prelude::*;

use crate::agent::workspace::Workspace;
use crate::config::code_strings as text;
use crate::ui::components::icon::{Glyph, Icon};

/// Sub-folders that can be opened as a project, by name.
fn folders(dir: &std::path::Path) -> Vec<String> {
    Workspace::Dir(dir.to_path_buf())
        .list("")
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.dir && !e.name.starts_with('.'))
        .map(|e| e.name)
        .collect()
}

/// A plain folder list for picking a project. The storage root itself cannot be picked.
#[component]
pub fn Browser(
    root: PathBuf,
    mut at: Signal<Option<PathBuf>>,
    on_pick: EventHandler<PathBuf>,
) -> Element {
    let Some(here) = at() else {
        return rsx! {};
    };
    let at_root = here == root;
    let shown = here.strip_prefix(&root).map_or_else(
        |_| here.display().to_string(),
        |p| format!("{}/{}", text::PHONE_STORAGE, p.display()),
    );
    let names = folders(&here);
    let up = here.parent().map(PathBuf::from);
    let picked = here.clone();
    rsx! {
        div { class: "section-title", "{shown.trim_end_matches('/')}" }
        div { class: "card-list",
            if !at_root {
                button { class: "item code-project", onclick: move |_| at.set(up.clone()),
                    Icon { glyph: Glyph::Back }
                    span { class: "mname", "{text::FOLDER_UP}" }
                }
            }
            for n in names.iter().cloned() {
                {
                    let next = here.join(&n);
                    rsx! {
                        button { key: "{n}", class: "item code-project", onclick: move |_| at.set(Some(next.clone())),
                            Icon { glyph: Glyph::Folder }
                            span { class: "mname", "{n}" }
                            Icon { glyph: Glyph::Chevron }
                        }
                    }
                }
            }
        }
        if names.is_empty() { p { class: "muted", "{text::FOLDER_EMPTY}" } }
        button { class: "primary wide", disabled: at_root, onclick: move |_| { at.set(None); on_pick.call(picked.clone()); }, "{text::FOLDER_USE}" }
        button { class: "outline", onclick: move |_| at.set(None), "{text::FOLDER_CANCEL}" }
    }
}
