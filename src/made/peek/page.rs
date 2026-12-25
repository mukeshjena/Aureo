//! A web page as its card shows it: alone, without the folder it lies in.

use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD, Engine};

use super::{text_upto, Room};
use crate::agent::files::{preview, workspace::Workspace};
use crate::markdown::rich::drawn_by_scripts;

/// Pictures larger than this, or after the first few, are only hinted at.
const PICTURE_BYTES: u64 = 400 * 1024;
const PICTURES: usize = 4;
/// The same when the page is read.
const READ_PICTURE_BYTES: u64 = 4 * 1024 * 1024;
const READ_PICTURES: usize = 40;

/// Quiet shapes where a picture belongs that the card cannot show.
const SHAPES: &str = "data:image/svg+xml,%3Csvg xmlns=%27http://www.w3.org/2000/svg%27 width=%27800%27 height=%27600%27 \
viewBox=%270 0 4 3%27 preserveAspectRatio=%27xMidYMid slice%27%3E%3Cpath fill=%27%23888%27 fill-opacity=%27.22%27 d=%27M0 0h4v3H0z%27/%3E\
%3Cg fill=%27%23888%27 fill-opacity=%27.4%27%3E%3Ccircle cx=%271.5%27 cy=%27.5%27 r=%27.5%27/%3E%3Cpath d=%27M0 1a1 1 0 0 1 1 1H0zM2 1h1a1 1 0 0 1-1 1z\
M3 0a1 1 0 0 0 1 1V0zM1 2h1v.5a.5.5 0 0 1-1 0z%27/%3E%3Ccircle cx=%273.5%27 cy=%272.5%27 r=%27.5%27/%3E%3C/g%3E%3C/svg%3E";

/// A page that is empty without its scripts, with all of them in it, also those they load.
pub fn drawn(file: &Path, page: &str) -> Option<String> {
    if !drawn_by_scripts(page) {
        return None;
    }
    let folder = Workspace::Dir(file.parent()?.to_path_buf());
    preview::build(&folder, file.file_name()?.to_str()?, "{}").ok()
}

/// The page with its own style sheets and pictures in it, and for reading with its scripts too.
pub fn alone(file: &Path, page: &str, room: &Room) -> String {
    let (most, pictures) = match room.reading {
        true => (READ_PICTURE_BYTES, READ_PICTURES),
        false => (PICTURE_BYTES, PICTURES),
    };
    let styled = tags(page, "<link", |tag| {
        let own = attr(tag, "href").filter(|_| tag.contains("stylesheet"));
        let css = text_upto(&beside(file, own?)?, room.web)?;
        Some(format!(
            "<style>{}</style>",
            css.replace("</style", "<\\/style")
        ))
    });
    let run = |tag: &str| {
        // As an address of its own it still waits for the page where it is told to.
        let src = attr(tag, "src")?;
        let js = STANDARD.encode(text_upto(&beside(file, src)?, room.web)?);
        Some(tag.replacen(src, &format!("data:text/javascript;base64,{js}"), 1))
    };
    let styled = match room.reading {
        true => tags(&styled, "<script", run),
        false => styled,
    };
    let mut left = pictures;
    tags(&styled, "<img", |tag| {
        let src = attr(tag, "src")?;
        if src.starts_with("data:") {
            return None;
        }
        if room.reading && src.starts_with("https://") {
            return None;
        }
        let own = beside(file, src).filter(|_| left > 0);
        let data = own.and_then(|f| picture(f, most));
        left -= usize::from(data.is_some());
        let new = data.unwrap_or_else(|| SHAPES.to_string());
        // Another size of the picture would be asked for instead.
        let tag = tag.replacen(src, &new, 1).replace("srcset=", "data-set=");
        Some(tag)
    })
}

/// Writes something else for the tags that begin like this, where `with` has it.
fn tags(page: &str, begin: &str, mut with: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(page.len());
    let mut rest = page;
    while let Some(at) = rest.find(begin) {
        let Some(end) = rest[at..].find('>').map(|e| at + e + 1) else {
            break;
        };
        let tag = &rest[at..end];
        out.push_str(&rest[..at]);
        match with(tag) {
            Some(new) => out.push_str(&new),
            None => out.push_str(tag),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The value of an attribute between quotes.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let from = tag.find(&format!(" {name}="))? + name.len() + 2;
    let quote = tag[from..]
        .chars()
        .next()
        .filter(|q| matches!(q, '"' | '\''))?;
    tag[from + 1..]
        .split(quote)
        .next()
        .filter(|v| !v.is_empty())
}

/// A file that lies with the page: no addresses, and nothing above its folder.
fn beside(file: &Path, name: &str) -> Option<PathBuf> {
    let name = name.split(['?', '#']).next().unwrap_or(name);
    let own = !name.contains(':') && !name.contains("..") && !name.starts_with(['/', '\\']);
    file.parent().filter(|_| own).map(|dir| dir.join(name))
}

fn picture(file: PathBuf, most: u64) -> Option<String> {
    let kind = match file.extension()?.to_str()?.to_lowercase().as_str() {
        "jpg" | "jpeg" => "jpeg",
        "png" => "png",
        "webp" => "webp",
        "gif" => "gif",
        "svg" => "svg+xml",
        _ => return None,
    };
    let size = std::fs::metadata(&file).ok()?.len();
    let bytes = std::fs::read(&file).ok().filter(|_| size <= most)?;
    Some(format!(
        "data:image/{kind};base64,{}",
        STANDARD.encode(bytes)
    ))
}

#[cfg(test)]
mod tests {
    use super::super::{CARD, WHOLE};
    use super::*;

    #[test]
    fn a_page_drawn_by_scripts_brings_them_all() {
        let dir = std::env::temp_dir().join(format!("aureo-drawn-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("folder");
        std::fs::write(dir.join("app.js"), "import {x} from './data.js';x()").expect("script");
        std::fs::write(dir.join("data.js"), "export const x=()=>{}").expect("script");
        let page =
            "<body><div id=\"app\"></div><script type=\"module\" src=\"app.js\"></script></body>";
        let file = dir.join("index.html");
        std::fs::write(&file, page).expect("page");
        let out = drawn(&file, page).expect("made");
        assert!(out.contains("aureo/app.js") && out.contains("aureo/data.js"));
        assert!(drawn_by_scripts(&out));
        assert_eq!(drawn(&file, "<body><h1>Bread</h1></body>"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_page_brings_its_styles_and_pictures() {
        let dir = std::env::temp_dir().join(format!("aureo-page-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("folder");
        std::fs::write(dir.join("a.css"), "b{color:red}").expect("css");
        std::fs::write(dir.join("p.png"), [1, 2, 3]).expect("picture");
        let page = "<link rel=\"stylesheet\" href=\"a.css\"><link rel=icon href=\"a.css\">\
<img alt=\"One\" src=\"p.png\"><img src='photos/none.jpg' alt='Two'><img src=\"https://x.org/a.png\"><img src=\"../p.png\">";
        let out = alone(&dir.join("index.html"), page, &CARD);
        std::fs::write(dir.join("a.js"), "let a = 1;").expect("script");
        let script = "<script src=\"a.js\" defer></script><img src=\"https://x.org/a.png\">";
        let read = |room| alone(&dir.join("index.html"), script, room);
        assert!(read(&CARD).starts_with("<script src=\"a.js\" defer></script><img src=\"data:"));
        assert_eq!(
            read(&WHOLE),
            "<script src=\"data:text/javascript;base64,bGV0IGEgPSAxOw==\" defer></script><img src=\"https://x.org/a.png\">"
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert!(out.starts_with("<style>b{color:red}</style><link rel=icon"));
        assert!(out.contains("<img alt=\"One\" src=\"data:image/png;base64,AQID\">"));
        // Shapes stand in for what is missing, on the web, or outside the folder.
        assert_eq!(out.matches("data:image/svg+xml").count(), 3);
        assert!(!out.contains("x.org") && !out.contains("none.jpg") && !out.contains("../"));
    }
}
