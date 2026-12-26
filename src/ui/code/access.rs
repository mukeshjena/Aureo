//! Asks for the phone's files when Swift is opened, because without them Android refuses to save
//! what Swift writes in Documents.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dioxus::prelude::*;

use crate::config::care_strings as text;
use crate::terminal::machine::{in_shared, sees_files};
use crate::ui::sheets::Popup;

/// "Not now" holds until the app starts again.
static LATER: AtomicBool = AtomicBool::new(false);

/// `root` is the folder of the open project. One in the phone's storage cannot be worked on
/// without the permission, so there the question comes each time.
#[component]
pub fn AskFiles(root: Option<String>) -> Element {
    let stuck = root.as_deref().is_some_and(in_shared);
    let mut open = use_signal(|| !sees_files() && (stuck || !LATER.load(Ordering::Relaxed)));
    use_future(move || async move {
        // The person comes back from Android's settings.
        while *open.peek() {
            tokio::time::sleep(Duration::from_millis(800)).await;
            if sees_files() {
                open.set(false);
                crate::ui::toast(text::FILES_GIVEN);
            }
        }
    });
    if !open() {
        return rsx! {};
    }
    let mut close = move |()| {
        LATER.store(true, Ordering::Relaxed);
        open.set(false);
    };
    rsx! {
        Popup { title: text::FILES_TITLE.to_string(), wide: true, on_close: close,
            div { class: "form ask-files",
                p { if stuck { "{text::FILES_STUCK}" } else { "{text::FILES_WHY}" } }
                p { class: "muted", "{text::FILES_HOW}" }
                div { class: "form-acts",
                    button { class: "outline", onclick: move |_| close(()), "{text::FILES_LATER}" }
                    button { class: "solid", onclick: move |_| { crate::platform::files_access(); }, "{text::FILES_ALLOW}" }
                }
            }
        }
    }
}
