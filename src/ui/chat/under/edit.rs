//! Changing a file that was made by hand: its text, or the words of an office file one by one.

use dioxus::prelude::*;

use super::viewer::Source;
use crate::config::{care_strings as text, strings};
use crate::made::change::{self, Piece};
use crate::ui::components::feedback::skeleton::Skeleton;

/// Letters of a text that can be changed here.
const LARGE: u64 = 400_000;

/// Endings of files that are plain text.
const PLAIN: [&str; 12] = [
    "md", "txt", "csv", "tsv", "html", "htm", "svg", "json", "tex", "css", "xml", "ics",
];

pub fn can(name: &str) -> bool {
    let ending = name
        .rsplit_once('.')
        .map_or(String::new(), |(_, e)| e.to_lowercase());
    change::can(name) || PLAIN.contains(&ending.as_str())
}

#[derive(Clone, PartialEq)]
enum Held {
    Text(String),
    Pieces(Vec<Piece>),
}

fn open(source: &Source) -> Option<Held> {
    let Source::File { root, path } = source else {
        return None;
    };
    let file = crate::made::located(root, path)?;
    if change::can(path) {
        return change::pieces(&file).map(Held::Pieces);
    }
    (file.metadata().ok()?.len() <= LARGE).then_some(())?;
    std::fs::read_to_string(file).ok().map(Held::Text)
}

fn save(source: &Source, now: &Held, was: &Held) -> Result<(), String> {
    let Source::File { root, path } = source else {
        return Err(text::NOT_CHANGED.into());
    };
    let file = crate::made::located(root, path).ok_or(text::NOT_CHANGED)?;
    match (now, was) {
        (Held::Text(t), _) => std::fs::write(file, t).map_err(|e| e.to_string()),
        (Held::Pieces(now), Held::Pieces(was)) => {
            let new: Vec<Piece> = now
                .iter()
                .zip(was)
                .filter(|(n, w)| n != w)
                .map(|(n, _)| n.clone())
                .collect();
            change::save(&file, &new).map_err(str::to_string)
        }
        _ => Err(text::NOT_CHANGED.into()),
    }
}

#[component]
pub fn Edit(source: Source, on_done: EventHandler<bool>) -> Element {
    let mut held = use_signal(|| None::<Held>);
    let mut was = use_signal(|| None::<Held>);
    let mut failed = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let from = source.clone();
    use_future(move || {
        let source = from.clone();
        async move {
            let got = tokio::task::spawn_blocking(move || open(&source))
                .await
                .ok()
                .flatten();
            failed.set(got.is_none());
            was.set(got.clone());
            held.set(got);
        }
    });
    let dirty = *held.read() != *was.read();
    let keep = move |_| {
        let (Some(now), Some(old)) = (held.peek().clone(), was.peek().clone()) else {
            return;
        };
        let source = source.clone();
        busy.set(true);
        spawn(async move {
            let end = tokio::task::spawn_blocking(move || save(&source, &now, &old)).await;
            busy.set(false);
            match end.unwrap_or_else(|e| Err(e.to_string())) {
                Ok(()) => {
                    crate::ui::toast(strings::SAVED);
                    on_done.call(true);
                }
                Err(e) => crate::ui::toast(&e),
            }
        });
    };
    let now = held.read().clone();
    rsx! {
        div { class: "viewer-sheet viewer-edit form", onclick: move |e| e.stop_propagation(),
            div { class: "viewer-edit-acts",
                button { class: "outline", onclick: move |_| on_done.call(false), "{strings::CANCEL}" }
                button { class: "primary", disabled: !dirty || busy(), onclick: keep, "{strings::SAVE}" }
            }
            match now {
                Some(Held::Text(t)) => rsx! {
                    textarea { class: "viewer-plain", "aria-label": text::EDIT_FILE, spellcheck: "false", autocapitalize: "off", initial_value: "{t}", oninput: move |e| held.set(Some(Held::Text(e.value()))) }
                },
                Some(Held::Pieces(all)) => rsx! {
                    p { class: "muted", "{text::EDIT_HINT}" }
                    for (i, p) in all.into_iter().enumerate() {
                        textarea { key: "{p.part}{p.at}", rows: "{(p.text.chars().count() / 42 + 1).min(8)}", "aria-label": "{text::EDIT_FILE} {i + 1}", initial_value: "{p.text}",
                            oninput: move |e| if let Some(Held::Pieces(all)) = held.write().as_mut() { all[i].text = e.value().replace('\n', " "); } }
                    }
                },
                None if failed() => rsx! { p { class: "viewer-note", "{text::NOT_CHANGED}" } },
                None => rsx! { Skeleton { rows: 8 } },
            }
        }
    }
}
