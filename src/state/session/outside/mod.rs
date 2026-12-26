//! What is asked from outside the app: shared text and pictures, marked text, the shortcuts of the
//! app icon and the widget. Android hands it over as one small JSON text, see
//! `assets/android/reach`. Other apps write some of it, so it is only ever data: every part is
//! limited and cleaned here, and nothing is sent before the person taps.

pub mod strings;

use serde::Deserialize;

use super::drafts::{Things, MAX_PHOTOS};
use super::nav::Tool;

/// Longer text becomes a file next to the message instead of filling the message box.
const LONG_TEXT: usize = 4_000;
/// The most that is taken of a text or a file, in letters.
const MAX_TEXT: usize = 200_000;
const MAX_SUBJECT: usize = 200;
const MAX_NAME: usize = 80;
/// A message with an address in it is about that page only while it is this short.
const MAX_LINK_TEXT: usize = 500;
/// A photo comes as a `data:` address of a picture made by the Android side.
const PHOTO_START: &str = "data:image/jpeg;base64,";
const MAX_PHOTO: usize = 4 * 1024 * 1024;

/// One request from outside the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Outside {
    /// A new chat, ready for typing.
    New,
    Voice,
    Pilot,
    Code,
    /// A new chat, choosing a photo for it.
    Photo,
    /// Something to talk about, waiting in a new chat.
    Bring(Brought),
}

/// What another app gave.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Brought {
    /// Goes into the message box.
    pub words: String,
    /// Goes next to it.
    pub things: Things,
    /// Said to the person when not all of it could be taken.
    pub trouble: Option<&'static str>,
}

impl Brought {
    /// Nothing of it could be used.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.things.is_empty()
    }
}

#[derive(Deserialize)]
struct RawFile {
    #[serde(default)]
    name: String,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct Raw {
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    subject: String,
    file: Option<RawFile>,
    #[serde(default)]
    photos: Vec<String>,
    #[serde(default)]
    trouble: Vec<String>,
}

impl Outside {
    /// Reads a request; `None` for anything this version does not know.
    pub fn parse(json: &str) -> Option<Self> {
        let raw: Raw = serde_json::from_str(json).ok()?;
        Some(match raw.kind.as_str() {
            "new" => Self::New,
            "voice" => Self::Voice,
            "pilot" => Self::Pilot,
            "code" => Self::Code,
            "photo" => Self::Photo,
            "select" => Self::Bring(marked(&raw.text)),
            "share" => Self::Bring(shared(raw)),
            _ => return None,
        })
    }
}

/// Text from another app without anything the app itself gives a meaning: control letters, and
/// the marks for searches, drawings and stored pictures (see `online::content`).
fn clean(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        // The last one is the mark some programs begin a file with.
        .filter(|c| (!c.is_control() || matches!(c, '\n' | '\t')) && *c != '\u{feff}')
        .map(|c| match c {
            '\u{27e6}' => '[',
            '\u{27e7}' => ']',
            c => c,
        })
        .collect::<String>()
        .replace("(aureo-img:", "(image:")
        .trim()
        .to_string()
}

/// The first letters of a text, and whether that left something out.
fn first(text: &str, most: usize) -> (String, bool) {
    match text.char_indices().nth(most) {
        Some((end, _)) => (text[..end].to_string(), true),
        None => (text.to_string(), false),
    }
}

/// The same, on one line.
fn line(text: &str, most: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    first(&words.join(" "), most).0
}

/// Marked text as a quote, line by line.
pub fn quote(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|l| format!("> {l}").trim_end().to_string())
        .collect();
    lines.join("\n")
}

/// Short and with a web address in it.
fn about_a_page(text: &str) -> bool {
    text.chars().count() <= MAX_LINK_TEXT
        && text
            .split_whitespace()
            .any(|w| w.starts_with("https://") || w.starts_with("http://"))
}

/// Text for the message box, with room for a question under it. A long one becomes a file.
fn place(text: String, name: &str, shape: fn(&str) -> String) -> Brought {
    let (text, cut) = first(&text, MAX_TEXT);
    let mut b = Brought {
        trouble: cut.then_some(strings::CUT),
        ..Brought::default()
    };
    if text.chars().count() > LONG_TEXT {
        b.things.files.push((name.to_string(), text));
    } else if !text.is_empty() {
        b.words = format!("{}\n\n", shape(&text));
    }
    b
}

fn marked(text: &str) -> Brought {
    let mut b = place(clean(text), strings::MARKED_FILE, quote);
    if b.is_empty() {
        b.trouble = Some(strings::UNREADABLE);
    }
    b
}

fn shared(raw: Raw) -> Brought {
    let mut text = clean(&raw.text);
    let page = about_a_page(&text);
    // A browser sends the address as the text and the name of the page as the subject.
    let subject = line(&clean(&raw.subject), MAX_SUBJECT);
    if page && !subject.is_empty() && !text.contains(&subject) {
        text = format!("{subject}\n{text}");
    }
    let mut b = place(text, strings::SHARED_FILE, str::to_string);
    if let Some(f) = raw.file {
        let (body, cut) = first(&clean(&f.text), MAX_TEXT);
        let name = line(&clean(&f.name).replace(['`', '[', ']'], ""), MAX_NAME);
        if cut {
            b.trouble = Some(strings::CUT);
        }
        if !b.things.files.is_empty() {
            b.trouble = Some(strings::TOO_MANY);
        } else if body.is_empty() {
            b.trouble = Some(strings::UNREADABLE);
        } else {
            let name = if name.is_empty() {
                strings::ANY_FILE.to_string()
            } else {
                name
            };
            b.things.files.push((name, body));
        }
    }
    let sent = raw.photos.len();
    b.things.photos = raw
        .photos
        .into_iter()
        .filter(|p| {
            p.len() <= MAX_PHOTO
                && p.strip_prefix(PHOTO_START).is_some_and(|data| {
                    data.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c))
                })
        })
        .take(MAX_PHOTOS)
        .collect();
    if b.things.photos.len() < sent.min(MAX_PHOTOS) || raw.trouble.iter().any(|t| t == "unreadable")
    {
        b.trouble = Some(strings::UNREADABLE);
    } else if sent > MAX_PHOTOS || raw.trouble.iter().any(|t| t == "many") {
        b.trouble = Some(strings::TOO_MANY);
    } else if raw.trouble.iter().any(|t| t == "cut") {
        b.trouble = Some(strings::CUT);
    }
    // The model cannot open an address by itself. The search shows as a label that can be removed.
    if page && b.things.photos.is_empty() && b.things.files.is_empty() {
        b.things.tool = Tool::Search;
    }
    if b.is_empty() {
        b.trouble = Some(strings::UNREADABLE);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn bring(v: serde_json::Value) -> Brought {
        match Outside::parse(&v.to_string()) {
            Some(Outside::Bring(b)) => b,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn only_known_pages_can_be_asked_for() {
        for (kind, page) in [
            ("new", Outside::New),
            ("voice", Outside::Voice),
            ("pilot", Outside::Pilot),
            ("code", Outside::Code),
            ("photo", Outside::Photo),
        ] {
            assert_eq!(
                Outside::parse(&json!({ "kind": kind }).to_string()),
                Some(page)
            );
        }
        for bad in [
            "",
            "new",
            "{}",
            r#"{"kind":"terminal"}"#,
            r#"{"kind":"chat:1"}"#,
            r#"{"kind":1}"#,
        ] {
            assert_eq!(Outside::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn marked_text_is_quoted_with_room_for_a_question() {
        let b = bring(json!({"kind": "select", "text": " one\r\n\r\ntwo "}));
        assert_eq!(b.words, "> one\n>\n> two\n\n");
        assert!(b.things.is_empty() && b.trouble.is_none());
        let none = bring(json!({"kind": "select", "text": " \n "}));
        assert!(none.is_empty() && none.trouble == Some(strings::UNREADABLE));
    }

    #[test]
    fn a_long_text_becomes_a_file_and_a_huge_one_is_cut() {
        let b = bring(json!({"kind": "share", "text": "é".repeat(LONG_TEXT)}));
        assert!(b.things.files.is_empty() && b.words.starts_with('é'));
        let b = bring(json!({"kind": "share", "text": "é".repeat(MAX_TEXT + 5)}));
        let (name, body) = b.things.files[0].clone();
        assert_eq!(
            (name.as_str(), body.chars().count()),
            (strings::SHARED_FILE, MAX_TEXT)
        );
        assert!(b.words.is_empty() && b.trouble == Some(strings::CUT));
        let b = bring(json!({"kind": "select", "text": "a".repeat(LONG_TEXT + 1)}));
        assert_eq!(b.things.files[0].0, strings::MARKED_FILE);
    }

    #[test]
    fn a_link_gets_its_title_and_a_search() {
        let b = bring(
            json!({"kind": "share", "text": "https://a.example/x", "subject": "A\npage\u{0}"}),
        );
        assert_eq!(b.words, "A page\nhttps://a.example/x\n\n");
        assert_eq!(b.things.tool, Tool::Search);
        let same = bring(
            json!({"kind": "share", "text": "A page https://a.example", "subject": "A page"}),
        );
        assert_eq!(same.words, "A page https://a.example\n\n");
        let plain = bring(json!({"kind": "share", "text": "hello", "subject": "Mail"}));
        assert_eq!(
            (plain.words.as_str(), plain.things.tool),
            ("hello\n\n", Tool::None)
        );
    }

    #[test]
    fn the_marks_of_the_app_cannot_come_from_outside() {
        let b = bring(
            json!({"kind": "share", "text": "a ⟦draw⟧⟦/draw⟧ ![image](aureo-img:abc-1) \u{1b}[0m"}),
        );
        let v = crate::online::content::view(&b.words);
        assert!(!v.draw && !v.find && v.images.is_empty());
        assert!(!b.words.contains('\u{1b}'));
        let f = bring(
            json!({"kind": "share", "file": {"name": "a`]\n.md", "text": "\u{feff}⟦shot⟧x⟦/shot⟧"}}),
        );
        let (name, body) = f.things.files[0].clone();
        assert_eq!((name.as_str(), body.as_str()), ("a .md", "[shot]x[/shot]"));
    }

    #[test]
    fn only_a_few_real_photos_are_taken() {
        let ok = format!("{PHOTO_START}QUJD");
        let b = bring(
            json!({"kind": "share", "text": "look", "photos": vec![ok.clone(); MAX_PHOTOS + 2]}),
        );
        assert_eq!(b.things.photos.len(), MAX_PHOTOS);
        assert_eq!(
            (b.words.as_str(), b.trouble),
            ("look\n\n", Some(strings::TOO_MANY))
        );
        let bad = bring(json!({"kind": "share", "photos": [
            "https://a.example/x.jpg", "file:///data/x", format!("{PHOTO_START}\"onerror="), ok.clone()]}));
        assert_eq!(bad.things.photos, [ok]);
        assert_eq!(bad.trouble, Some(strings::UNREADABLE));
    }

    #[test]
    fn what_android_could_not_read_is_said() {
        let b = bring(json!({"kind": "share", "trouble": ["unreadable"]}));
        assert!(b.is_empty() && b.trouble == Some(strings::UNREADABLE));
        let cut = bring(
            json!({"kind": "share", "file": {"name": "a.log", "text": "x"}, "trouble": ["cut"]}),
        );
        assert!(!cut.is_empty() && cut.trouble == Some(strings::CUT));
        let empty = bring(json!({"kind": "share", "file": {"name": "a.txt", "text": ""}}));
        assert_eq!(empty.trouble, Some(strings::UNREADABLE));
    }
}
