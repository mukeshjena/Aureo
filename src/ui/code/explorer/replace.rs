//! Finding words in all files of the project and replacing them.

use dioxus::prelude::*;

use crate::agent::replace::{self, Place};
use crate::agent::workspace::Workspace;
use crate::config::care_strings as text;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::Popup;

#[component]
pub fn Replace(
    root: String,
    on_open: EventHandler<String>,
    on_done: EventHandler<()>,
    on_close: EventHandler<()>,
) -> Element {
    let mut what = use_signal(String::new);
    let mut with = use_signal(String::new);
    let mut exact = use_signal(|| true);
    let mut sure = use_signal(|| false);
    let mut before = use_signal(Vec::<(String, String)>::new);
    let mut turn = use_signal(|| 0u32);
    let (r_find, r_do, r_back) = (root.clone(), root.clone(), root);
    let found = use_resource(move || {
        let (ws, words, same, _) = (Workspace::open(&r_find), what(), exact(), turn());
        async move {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            let look = move || replace::find(&ws, &words, same);
            tokio::task::spawn_blocking(look).await.unwrap_or_default()
        }
    });
    let (places, count, files) = found().unwrap_or_default();
    rsx! {
        Popup { title: text::FIND_ALL.to_string(), wide: true, on_close,
            div { class: "form replace-form",
                input { r#type: "search", autocapitalize: "off", autocomplete: "off", spellcheck: "false", "aria-label": text::FIND, placeholder: text::FIND, value: "{what}", oninput: move |e| { what.set(e.value()); sure.set(false); } }
                input { autocapitalize: "off", autocomplete: "off", spellcheck: "false", "aria-label": text::REPLACE_WITH, placeholder: text::REPLACE_WITH, value: "{with}", oninput: move |e| with.set(e.value()) }
                label { class: "replace-exact", input { r#type: "checkbox", checked: exact(), onchange: move |e| { exact.set(e.checked()); sure.set(false); } } "{text::SAME_LETTERS}" }
                div { class: "form-acts",
                    if !before.read().is_empty() {
                        button { class: "outline", onclick: move |_| {
                            replace::back(&Workspace::open(&r_back), &before.take());
                            turn += 1;
                            on_done.call(());
                        }, Icon { glyph: Glyph::RotateLeft } "{text::TAKE_BACK}" }
                    }
                    button { class: if sure() { "danger" } else { "solid" }, disabled: count == 0, onclick: move |_| {
                        if !sure() { sure.set(true); return; }
                        sure.set(false);
                        match replace::replace(&Workspace::open(&r_do), &what.peek(), &with.peek(), *exact.peek()) {
                            Ok(b) => { before.set(b); turn += 1; on_done.call(()); }
                            Err(e) => crate::ui::toast(&e),
                        }
                    }, if sure() { "{text::REPLACE_SURE} {count}?" } else { "{text::REPLACE_ALL}" } }
                }
            }
            if count > 0 { p { class: "muted pad-in", "{count} {text::PLACES_IN} {files} {text::FILES_WORD}" } }
            div { class: "replace-list",
                for Place { path, line, text } in places {
                    button { key: "{path}{line}", class: "replace-row", onclick: { let path = path.clone(); move |_| on_open.call(path.clone()) },
                        small { "{path}:{line}" } code { "{text}" } }
                }
            }
        }
    }
}
