//! The eyes of a model: pictures of pages, documents and drawings for one that can see, and what
//! is on them in words for all.

mod app;
pub mod marks;
mod office;
mod page;
pub mod review;
pub mod sight;

use std::path::Path;

use base64::Engine;

use review::compare::Places;

use super::{pages, preview, workspace::Workspace};

/// Pages of a document in one look, and how wide one is drawn.
const PAPERS: usize = 8;
const PAPER_WIDE: u32 = 1000;
/// Heaviest picture file that is shown as it is.
const HEAVY: usize = 4_000_000;

/// How much is on a page.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Amount {
    pub words: u64,
    /// Photos and videos, and everything drawn besides.
    pub photos: u64,
    pub pictures: u64,
    pub parts: u64,
    pub wrong: usize,
}

/// What one look showed.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    /// `data:` addresses.
    pub pictures: Vec<String>,
    pub facts: String,
    /// Of web pages.
    pub amount: Option<Amount>,
    /// Where the words are, on a computer and on a phone.
    pub places: Vec<Places>,
    /// Faults that were measured, a line for each.
    pub faults: Vec<String>,
}

/// The kinds of files that are looked at and not read.
pub fn is_seen(path: &str) -> bool {
    let ending = path.rsplit('.').next().unwrap_or_default().to_lowercase();
    is_office(path)
        || matches!(
            ending.as_str(),
            "pdf" | "png" | "jpg" | "jpeg" | "webp" | "gif"
        )
}

/// Files that become a PDF before they can be seen.
pub fn is_office(path: &str) -> bool {
    let ending = path.rsplit('.').next().unwrap_or_default().to_lowercase();
    matches!(
        ending.as_str(),
        "pptx" | "ppt" | "docx" | "doc" | "xlsx" | "xls" | "odt" | "odp" | "ods" | "rtf"
    )
}

pub fn is_address(target: &str) -> bool {
    target.starts_with("https://") || target.starts_with("http://")
}

/// Whether an address is one of a server on this device.
pub fn is_own(address: &str) -> bool {
    let host = address.split("://").nth(1).unwrap_or_default();
    ["localhost", "127.0.0.1", "0.0.0.0", "[::1]"]
        .iter()
        .any(|h| host.starts_with(h))
}

/// The pages asked for: "3", "2-5" or "1,4,6-8".
fn chosen(pages: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for part in pages.split([',', ' ']).filter(|p| !p.is_empty()) {
        let (from, to) = part.split_once('-').unwrap_or((part, part));
        let (Ok(from), Ok(to)) = (from.trim().parse::<usize>(), to.trim().parse::<usize>()) else {
            continue;
        };
        out.extend((from.max(1)..=to.min(from.saturating_add(PAPERS))).take(PAPERS));
    }
    out.dedup();
    out.truncate(PAPERS);
    out
}

/// The pages of a PDF.
pub fn papers(file: &Path, pages: &str) -> Result<Seen, String> {
    let draw = |n: usize| crate::platform::pdf_page(file, n - 1, PAPER_WIDE);
    let asked = chosen(pages);
    let first = asked.first().copied().unwrap_or(1);
    let (picture, all) = draw(first).ok_or("the pages of this file cannot be drawn here")?;
    let rest: Vec<usize> = if asked.is_empty() {
        (2..=all.min(PAPERS)).collect()
    } else {
        asked
            .iter()
            .skip(1)
            .copied()
            .filter(|n| *n <= all)
            .collect()
    };
    let shown: Vec<String> = std::iter::once(first)
        .chain(rest.iter().copied())
        .map(|n| n.to_string())
        .collect();
    let mut out = Seen {
        pictures: vec![picture],
        facts: format!("{all} pages in all. Shown: {}.", shown.join(", ")),
        ..Seen::default()
    };
    if all > shown.len() && asked.is_empty() {
        out.facts.push_str(&format!(
            " See the others with pages=\"{}-{all}\".",
            PAPERS + 1
        ));
    }
    out.pictures
        .extend(rest.into_iter().filter_map(|n| Some(draw(n)?.0)));
    Ok(out)
}

/// A picture file as it is.
fn picture(ws: &Workspace, path: &str) -> Result<Seen, String> {
    let Workspace::Dir(dir) = ws else {
        return Err("pictures can be looked at only in a folder of this device".into());
    };
    let bytes = std::fs::read(dir.join(path)).map_err(|e| e.to_string())?;
    if bytes.len() > HEAVY {
        return Err("this picture is too large; make a smaller copy and look at that".into());
    }
    let kind = match &bytes {
        b if b.starts_with(b"\x89PNG") => "png",
        b if b.starts_with(b"\xff\xd8") => "jpeg",
        b if b.starts_with(b"GIF8") => "gif",
        b if b.starts_with(b"RIFF") => "webp",
        _ => return Err("this is no picture".into()),
    };
    let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(Seen {
        pictures: vec![format!("data:image/{kind};base64,{data}")],
        facts: format!("{path}, {} KB", bytes.len() / 1024),
        ..Seen::default()
    })
}

/// The target by its path in the folder; models often write the whole path of a file.
fn named(ws: &Workspace, target: &str) -> String {
    let target = target.trim().trim_start_matches("./");
    match ws {
        Workspace::Dir(dir) if target.starts_with(['/', '~', '"', '\'']) => {
            crate::made::inside(dir, target)
        }
        _ => None,
    }
    .unwrap_or_else(|| target.to_string())
}

/// Looks at a file of the folder or at an address.
pub async fn see(
    ws: &Workspace,
    project: &str,
    target: &str,
    pages: &str,
    tell: impl Fn(String),
) -> Result<Seen, String> {
    let target = &named(ws, target);
    if !is_address(target) && !ws.has_file(target) {
        return Err(format!("there is no file {target}"));
    }
    if target.to_lowercase().ends_with(".apk") {
        let Workspace::Dir(dir) = ws else {
            return Err("apps can be tried only from a folder of this device".into());
        };
        return app::look(&dir.join(target), tell).await;
    }
    if is_office(target) {
        let Workspace::Dir(dir) = ws else {
            return Err("documents can be looked at only in a folder of this device".into());
        };
        return office::look(dir, project, target, pages, tell).await;
    }
    let (ws, target, pages) = (ws.clone(), target.to_string(), pages.to_string());
    let look = tokio::task::spawn_blocking(move || look(&ws, &target, &pages));
    look.await
        .unwrap_or_else(|_| Err("it could not be looked at".into()))
}

/// The same for what needs no program of the terminal. It takes a while and blocks.
fn look(ws: &Workspace, target: &str, pages: &str) -> Result<Seen, String> {
    if is_address(target) {
        return page::both(&page::From::Address(target), true);
    }
    if pages::previewable(target) && !target.ends_with(".svg") && pages::is_built(ws, target) {
        return Err(
            "this page is built by the project's own tools: start its server in the background, \
then look at its address with <aureo:look url=\"http://localhost:PORT\"/>"
                .into(),
        );
    }
    if pages::previewable(target) {
        let html = preview::build(ws, target, "{}")?;
        return page::both(&page::From::Html(&html), false);
    }
    if target.to_lowercase().ends_with(".pdf") {
        let Workspace::Dir(dir) = ws else {
            return Err("documents can be looked at only in a folder of this device".into());
        };
        return papers(&dir.join(target), pages);
    }
    picture(ws, target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_chosen_by_number() {
        assert_eq!(chosen("3"), [3]);
        assert_eq!(chosen("2-4, 7"), [2, 3, 4, 7]);
        assert_eq!(chosen("1-99").len(), PAPERS);
        assert!(chosen("").is_empty() && chosen("all").is_empty());
    }

    #[test]
    fn a_whole_path_means_the_file_in_the_folder() {
        let dir = std::env::temp_dir().join(format!("aureo-eye-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.pdf"), "x").unwrap();
        let ws = Workspace::Dir(dir.clone());
        assert_eq!(named(&ws, "./a.pdf"), "a.pdf");
        assert_eq!(named(&ws, "https://a.b/c"), "https://a.b/c");
        assert_eq!(named(&ws, "/etc/none.pdf"), "/etc/none.pdf");
        #[cfg(unix)]
        assert_eq!(named(&ws, dir.join("a.pdf").to_str().unwrap()), "a.pdf");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_is_seen_and_what_is_read() {
        assert!(is_seen("a/deck.PPTX") && is_seen("x.pdf") && is_seen("p.png"));
        assert!(!is_seen("index.html") && !is_seen("a.csv") && !is_seen("logo.svg"));
        assert!(is_office("cv.docx") && !is_office("cv.pdf"));
        assert!(is_address("https://a.b") && !is_address("a/b.html"));
    }
}
