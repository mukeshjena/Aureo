//! One file of the project over the conversation: reading it, and changing it by hand.

use dioxus::prelude::*;

use crate::agent::jobs::{self, files};
use crate::agent::pages::previewable;
use crate::agent::workspace::Workspace;
use crate::config::{code_strings as text, work_strings as words};
use crate::markdown::code_block::{copy_to_clipboard, CodeBlock};
use crate::markdown::highlight::highlight;
use crate::markdown::Markdown;
use crate::ui::code::desk::Desk;
use crate::ui::components::feedback::skeleton::{Shape, Skeleton};
use crate::ui::components::file_icon::FileIcon;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::Popup;

/// Characters of a file that are drawn; copying takes all of it.
const DRAWN: usize = 120_000;
/// Largest file that can be changed here.
const EDITED: usize = 400_000;
/// Longest text that is coloured while it is changed.
const PAINTED: usize = 60_000;
/// Keeps the colours under the letters.
const FOLLOW: &str = "var t=document.querySelector('.cover-edit'),p=document.querySelector('.cover-under');if(t&&p){p.scrollTop=t.scrollTop;p.scrollLeft=t.scrollLeft}";
/// How often the output of a running command is read again.
const GROWS: std::time::Duration = std::time::Duration::from_millis(1200);

#[component]
pub fn FilePane(root: String, path: String, desk: Desk) -> Element {
    let mut nav = desk.page;
    let mut source = use_signal(|| false);
    // The text being changed; `None` while reading.
    let mut edit = use_signal(|| None::<String>);
    let mut turn = use_signal(|| 0u32);
    // The colours lie under the text. While somebody types the plain letters show, so nothing
    // lags behind the finger; the colours come back in the next pause.
    let mut last = use_signal(|| 0u32);
    let mut painted = use_signal(|| None::<String>);
    let mut calm_text = use_signal(|| false);
    use_resource(move || {
        let _ = last();
        calm_text.set(false);
        async move {
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            let now = edit.peek().clone().filter(|t| t.len() <= PAINTED);
            calm_text.set(now.is_some());
            painted.set(now);
            document::eval(FOLLOW);
        }
    });
    let changed = use_memo(move || desk.live.read().changed);
    // What a command printed: it can be read here, and grows while the command runs.
    let output = files::is_output(&path);
    use_future({
        let path = path.clone();
        move || {
            let path = path.clone();
            async move {
                let mut size = jobs::printed(&path);
                while size.is_some() {
                    tokio::time::sleep(GROWS).await;
                    let now = jobs::printed(&path);
                    if now != size {
                        size = now;
                        turn += 1;
                    }
                }
            }
        }
    });
    let body = use_resource({
        let (root, path) = (root.clone(), path.clone());
        move || {
            let (ws, path, _) = (Workspace::open(&root), path.clone(), (turn(), changed()));
            async move {
                let read = tokio::task::spawn_blocking(move || match output {
                    true => files::whole(&path),
                    false => ws.read(&path),
                });
                read.await.unwrap_or_else(|e| Err(e.to_string()))
            }
        }
    });
    let kept = use_memo(move || match body.read().as_ref() {
        Some(Ok(t)) => t.clone(),
        _ => String::new(),
    });
    // Back asks before typed changes are lost.
    let dirty = use_memo(move || edit.read().as_ref().is_some_and(|t| *t != *kept.read()));
    use_effect(move || nav.unsaved.set(dirty()));
    use_drop(move || nav.unsaved.set(false));
    let first = use_hook(|| *nav.ask_close.peek());
    let mut calm = use_signal(|| first);
    let asking = (nav.ask_close)() != calm() && dirty();
    let mut close = move || {
        nav.unsaved.set(false);
        nav.cover.set(None);
    };
    let save = use_callback({
        let (root, path) = (root.clone(), path.clone());
        move |()| {
            let Some(t) = edit.peek().clone() else { return };
            match Workspace::open(&root).write(&path, &t) {
                Ok(()) => {
                    edit.set(None);
                    turn += 1;
                    let mut desk = desk;
                    desk.reload += 1;
                    crate::ui::toast(words::SAVED);
                }
                Err(e) => crate::ui::toast(&e),
            }
        }
    });
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_string();
    let lang = name.rsplit_once('.').map_or("", |(_, e)| e).to_string();
    let markdown = lang.eq_ignore_ascii_case("md");
    let mut draft = desk.draft;
    let (page, named) = (path.clone(), path.clone());
    let editing = edit.read().is_some();
    let all = body.read().clone();
    let can_edit = !output && matches!(&all, Some(Ok(t)) if t.len() <= EDITED);
    rsx! {
        div { class: "cover", role: "dialog", "aria-label": "{path}",
            header { class: "cover-head",
                button { class: "icon", "aria-label": text::CLOSE, onclick: move |_| { nav.close_top(); }, Icon { glyph: Glyph::Close } }
                FileIcon { name: name.clone() }
                span { class: "cover-title", strong { "{name}" } if name != path { small { class: "muted", "{path}" } } }
                if editing {
                    button { class: "primary cover-save", disabled: !dirty(), onclick: move |_| save.call(()), "{words::SAVE}" }
                } else {
                    if previewable(&path) { button { class: "icon", "aria-label": text::PREVIEW, title: text::PREVIEW, onclick: move |_| { nav.cover.set(None); desk.show(page.clone()); }, Icon { glyph: Glyph::Play } } }
                    if markdown { button { class: if source() { "icon on" } else { "icon" }, "aria-pressed": "{source()}", "aria-label": text::SOURCE, title: text::SOURCE, onclick: move |_| source.toggle(), Icon { glyph: Glyph::Code } } }
                    if !output {
                        button { class: "icon", "aria-label": text::MENTION, title: text::MENTION, onclick: move |_| {
                            let before = draft.peek().trim_end().to_string();
                            draft.set(if before.is_empty() { format!("@{named} ") } else { format!("{before} @{named} ") });
                            nav.cover.set(None);
                        }, b { "@" } }
                    }
                    if let Some(Ok(t)) = all.clone() {
                        button { class: "icon", "aria-label": text::COPY, title: text::COPY, onclick: move |_| { copy_to_clipboard(&t); crate::ui::copied(); }, Icon { glyph: Glyph::Copy } }
                    }
                    if can_edit { button { class: "icon", "aria-label": words::EDIT, title: words::EDIT, onclick: move |_| { edit.set(Some(kept.peek().clone())); last += 1; }, Icon { glyph: Glyph::Edit } } }
                }
            }
            if editing {
                div { class: if calm_text() { "cover-paint" } else { "cover-paint typing" },
                if let Some(t) = painted() { pre { class: "cover-under", "aria-hidden": "true", for (i, (kind, part)) in highlight(&lang, &t).into_iter().enumerate() { span { key: "{i}", class: kind.class(), "{part}" } } "\n" } }
                textarea { class: "cover-edit", onscroll: move |_| { document::eval(FOLLOW); }, "aria-label": "{path}", spellcheck: "false", autocapitalize: "off", autocomplete: "off", wrap: "off", initial_value: "{kept}",
                    oninput: move |e| { edit.set(Some(e.value())); last += 1; },
                    onkeydown: move |e| if e.key() == Key::Character("s".into()) && (e.modifiers().ctrl() || e.modifiers().meta()) { e.prevent_default(); save.call(()); } }
                }
            } else {
                div { class: "cover-body reading",
                    match all {
                        None => rsx! { Skeleton { rows: 14, shape: Shape::Code } },
                        Some(Err(e)) => rsx! { p { class: "muted center", "{e}" } },
                        Some(Ok(t)) if t.is_empty() => rsx! { p { class: "muted center", if output { "{text::JOB_QUIET}" } else { "{text::EMPTY_FILE}" } } },
                        Some(Ok(t)) if markdown && !source() => rsx! { div { class: "cover-doc", Markdown { text: t } } },
                        Some(Ok(t)) if output => {
                            // The end says how it went.
                            let part = jobs::ending(&t, DRAWN).to_string();
                            let (all, shown) = (t.lines().count(), part.lines().count());
                            let first = (all + 1).saturating_sub(shown);
                            let numbers = (first..=all).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
                            rsx! {
                                if first > 1 { p { class: "muted center", "{text::OUTPUT_CUT}" } }
                                div { class: "md reader numbered", pre { class: "nums", "aria-hidden": "true", "{numbers}" } CodeBlock { lang, text: part } }
                            }
                        }
                        Some(Ok(t)) => {
                            let part: String = t.chars().take(DRAWN).collect();
                            let cut = part.len() < t.len();
                            let numbers = (1..=part.lines().count()).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
                            rsx! {
                                div { class: "md reader numbered", pre { class: "nums", "aria-hidden": "true", "{numbers}" } CodeBlock { lang, text: part } }
                                if cut { p { class: "muted center", "{text::FILE_CUT}" } }
                            }
                        }
                    }
                }
            }
            if asking {
                Popup { label: words::UNSAVED, wide: true, on_close: move |()| calm.set(*nav.ask_close.peek()),
                    p { class: "ask-line", "{words::UNSAVED}" }
                    div { class: "two",
                        button { class: "outline", onclick: move |_| calm.set(*nav.ask_close.peek()), "{words::STAY}" }
                        button { class: "danger", onclick: move |_| close(), "{words::DROP}" }
                    }
                }
            }
        }
    }
}
