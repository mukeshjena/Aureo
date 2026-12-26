//! What the person sent: a card for the file, and the words in their bubble.

use dioxus::prelude::*;

use crate::config::strings;
use crate::markdown::rich::view::{size, Look, LOOK};
use crate::ui::components::file_icon::FileIcon;
use crate::ui::components::forms::folded::Folded;

/// A file sent with a message.
#[derive(Debug, Clone, PartialEq)]
struct Sent {
    name: String,
    body: String,
}

/// The words of a message and the file the message box put behind them.
fn split(text: &str) -> (String, Option<Sent>) {
    let mark = format!("[{}: ", strings::ATTACHED_FILE);
    let from = if text.starts_with(&mark) {
        Some(0)
    } else {
        text.rfind(&format!("\n\n{mark}")).map(|i| i + 2)
    };
    let file = from.and_then(|at| {
        let (name, rest) = text[at + mark.len()..].split_once("]\n```\n")?;
        let body = rest.strip_suffix("```")?;
        let body = body.strip_suffix('\n').unwrap_or(body);
        (!name.contains('\n')).then(|| Sent {
            name: name.to_string(),
            body: body.to_string(),
        })
    });
    match (file, from) {
        (Some(f), Some(at)) => (text[..at].trim_end().to_string(), Some(f)),
        _ => (text.to_string(), None),
    }
}

/// The same with every file, in the order they were attached.
fn split_all(text: &str) -> (String, Vec<Sent>) {
    let (mut words, mut files) = (text.to_string(), Vec::new());
    loop {
        let (rest, file) = split(&words);
        let Some(file) = file else { break };
        files.insert(0, file);
        words = rest;
    }
    (words, files)
}

/// A file name without its ending and without the number of a second download.
fn title(name: &str) -> &str {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = match name.rsplit_once('.') {
        Some((stem, end)) if !stem.is_empty() && end.len() <= 5 => stem,
        _ => name,
    };
    let bare = stem.trim_end();
    if let Some((before, number)) = bare.strip_suffix(')').and_then(|s| s.rsplit_once('(')) {
        let counted = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
        if counted && !before.trim().is_empty() {
            return before.trim_end();
        }
    }
    bare
}

/// "PDF · 2 pages", or the size when pages are not known.
fn about(file: &Sent) -> String {
    let end = file.name.rsplit_once('.').map_or("", |(_, e)| e);
    let kind = if end.is_empty() || end.len() > 5 {
        strings::FILE_WORD.to_string()
    } else {
        end.to_uppercase()
    };
    // Text taken from a document has a form feed between its pages.
    let much = match file.body.trim_end_matches('\u{c}').matches('\u{c}').count() {
        0 => size(file.body.len()),
        n => format!("{} {}", n + 1, strings::PAGES_WORD),
    };
    format!("{kind} \u{b7} {much}")
}

/// Letters of a file that its small picture shows.
const PICTURED: usize = 700;

#[component]
fn FileCard(file: Sent) -> Element {
    let start: String = file.body.trim_start().chars().take(PICTURED).collect();
    let readable = !start.is_empty() && !start.contains('\u{fffd}');
    let (name, about) = (title(&file.name).to_string(), about(&file));
    let full = file.name.clone();
    rsx! {
        button { class: "sent-file", title: "{full}", "aria-label": "{full}, {about}",
            onclick: move |_| *LOOK.write() = Some(Look::File(file.name.clone(), file.body.clone())),
            if readable {
                span { class: "sent-page", "aria-hidden": "true", span { "{start}" } }
            } else {
                span { class: "sent-type", FileIcon { name: full.clone() } }
            }
            span { class: "sent-name", strong { "{name}" } small { "{about}" } }
        }
    }
}

/// The words of a message in their bubble, under the card of the file sent with them.
#[component]
pub fn SentWords(text: String, on_menu: EventHandler<()>) -> Element {
    let (words, files) = split_all(&text);
    rsx! {
        for (i, file) in files.into_iter().enumerate() { FileCard { key: "{i}", file } }
        if !words.is_empty() {
            div { class: "bubble", oncontextmenu: move |e| { e.prevent_default(); on_menu.call(()); }, Folded { text: words } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_taken_out_of_the_words() {
        let sent =
            "Read this\n\n[Attached file: Resume(1).pdf]\n```\nPage one\n```js\nx\n```\nend\n```";
        let (words, file) = split(sent);
        let file = file.expect("file");
        assert_eq!(
            (words.as_str(), file.name.as_str()),
            ("Read this", "Resume(1).pdf")
        );
        assert_eq!(file.body, "Page one\n```js\nx\n```\nend");
        let (words, file) = split("[Attached file: a.txt]\n```\n\n```");
        assert!(words.is_empty() && file.is_some());
        assert_eq!(split("[Attached file: a.txt] is what I sent").1, None);
        assert_eq!(split("just words").0, "just words");
        let two =
            "Both\n\n[Attached file: a.txt]\n```\nA\n```\n\n[Attached file: b.txt]\n```\nB\n```";
        let (words, files) = split_all(two);
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!((words.as_str(), names), ("Both", vec!["a.txt", "b.txt"]));
    }

    #[test]
    fn names_are_shown_without_clutter() {
        assert_eq!(title("Resume(1).pdf"), "Resume");
        assert_eq!(title("docs/plan (12).md"), "plan");
        assert_eq!(title("f(x).txt"), "f(x)");
        assert_eq!(title(".env"), ".env");
        assert_eq!(title("(1).txt"), "(1)");
    }

    #[test]
    fn cards_say_what_a_file_is() {
        let of = |name: &str, body: &str| {
            about(&Sent {
                name: name.into(),
                body: body.into(),
            })
        };
        assert_eq!(of("a.pdf", "one\u{c}two\u{c}"), "PDF \u{b7} 2 pages");
        assert_eq!(of("a.md", "hello"), "MD \u{b7} 5 B");
        assert_eq!(of("notes", "hello"), "File \u{b7} 5 B");
    }
}
