//! The files a reply made: each shows what is in it, with what can be done laid over it.

use std::path::PathBuf;

use dioxus::prelude::*;

use super::peek::Look;
use super::viewer::{show, Acts, Shown, Source};
use crate::config::work_strings as text;
use crate::made::{self, Card, Deed, Peek};
use crate::state::Ctx;
use crate::ui::components::file_icon::FileIcon;

/// Lets a reply find the folder its files are in.
#[derive(Clone)]
pub struct ChatFolder(pub Ctx);

/// The folder of the coding project on screen, when its files can be opened.
#[derive(Clone)]
pub struct WorkFolder(pub Option<PathBuf>);

/// The files a coding request made.
#[component]
pub fn WorkFiles(files: Vec<String>) -> Element {
    let root = use_hook(|| try_consume_context::<WorkFolder>().and_then(|w| w.0));
    match root {
        Some(root) => rsx! { FileCards { root, files } },
        None => rsx! {},
    }
}

/// The files of a reply in a chat.
#[component]
pub fn ChatFiles(files: Vec<String>) -> Element {
    let root = use_hook(|| try_consume_context::<ChatFolder>().and_then(|c| made::chat_root(&c.0)));
    match root {
        Some(root) => rsx! { FileCards { root, files } },
        None => rsx! {},
    }
}

/// Files by their paths in `root`. More than two stand in two columns.
#[component]
pub fn FileCards(root: PathBuf, files: Vec<String>) -> Element {
    let class = if files.len() > 2 {
        "file-cards many"
    } else {
        "file-cards"
    };
    rsx! {
        div { class,
            for path in files { FileCard { key: "{path}", root: root.clone(), path } }
        }
    }
}

/// "PDF · 3 pages · 120 KB"
fn line(card: &Card) -> String {
    let Some(bytes) = card.size else {
        return text::FILE_GONE.to_string();
    };
    let kind = card.name.rsplit('.').next().unwrap_or_default();
    let parts = [
        Some(kind.to_uppercase()),
        card.much.clone(),
        Some(made::size(bytes)),
    ];
    parts
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

#[component]
fn FileCard(root: PathBuf, path: String) -> Element {
    // Read beside the screen: a large file would hold up scrolling.
    let read = use_resource({
        let (root, path) = (root.clone(), path.clone());
        move || {
            let (root, path) = (root.clone(), path.clone());
            async move {
                let card = tokio::task::spawn_blocking(move || made::card(&root, &path));
                card.await.ok()
            }
        }
    });
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let Some(card) = read().flatten() else {
        return rsx! { section { class: "file-card waits", "aria-label": "{name}" } };
    };
    let about = line(&card);
    if card.size.is_none() {
        return rsx! {
            section { class: "file-gone", "aria-label": "{name}",
                FileIcon { name: name.clone() }
                span { class: "file-name", "{name}" } small { "{about}" }
            }
        };
    }
    let source = Source::File { root, path };
    let shown = Shown {
        name: name.clone(),
        about: about.clone(),
        source: source.clone(),
        peek: card.peek.clone(),
        pages: card.pages(),
    };
    let class = match &card.peek {
        Peek::Picture(_) => "file-card picture-card",
        Peek::Slides(_) => "file-card wide-card pale",
        Peek::Page(_) | Peek::Table(_) | Peek::Paper(_) | Peek::Names(_) => "file-card pale",
        _ => "file-card",
    };
    rsx! {
        section { class, "aria-label": "{name}",
            button { class: "file-view", "aria-label": "{text::FILE_OPEN} {name}",
                onclick: move |_| if shown.readable() { show(shown.clone()) } else { shown.source.run(Deed::Open) },
                Look { name: name.clone(), peek: card.peek }
                span { class: "file-cap", span { class: "file-name", "{name}" } small { "{about}" } }
            }
            Acts { source }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_says_what_the_file_is() {
        let mut card = Card {
            name: "cv.pdf".into(),
            size: Some(12_400),
            peek: Peek::None,
            much: Some("3 pages".into()),
        };
        assert_eq!(line(&card), "PDF \u{b7} 3 pages \u{b7} 12 KB");
        assert_eq!(card.pages(), 3);
        card.size = None;
        assert_eq!(line(&card), text::FILE_GONE);
    }
}
