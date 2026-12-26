//! Room on the phone: what builds and installers left behind, and freeing it.

use dioxus::prelude::*;

use crate::config::care_strings as text;
use crate::terminal::copies;

/// Less is not worth a tap.
const WORTH: u64 = 1024 * 1024;

#[component]
pub fn SpaceRow() -> Element {
    let mut said = use_signal(|| None::<&'static str>);
    let mut size =
        use_resource(|| async { tokio::task::spawn_blocking(copies::size).await.unwrap_or(0) });
    if !cfg!(target_os = "android") {
        return rsx! {};
    }
    let now = size.read().as_ref().copied();
    let words = match now {
        None => text::SPACE_LOOK.to_string(),
        Some(n) => format!("{} {}", crate::made::size(n), text::SPACE_FREE),
    };
    rsx! {
        button { class: "item data-row link", disabled: now.is_none_or(|n| n < WORTH), onclick: move |_| {
                spawn(async move {
                    let done = tokio::task::spawn_blocking(copies::clear).await.unwrap_or(false);
                    said.set(Some(if done { text::SPACE_DONE } else { text::SPACE_BUSY }));
                    size.restart();
                });
            },
            span { class: "grow", span { class: "action-text", "{text::SPACE}" } span { class: "muted", "{words}. {text::SPACE_HINT}" } }
        }
        if let Some(s) = said() { p { class: "muted small pad", role: "status", "{s}" } }
    }
}
