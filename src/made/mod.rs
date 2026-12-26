//! Files made for the person: a document, a picture, a table. A reply shows each as a card, from
//! which it can be opened, sent on or kept in Downloads.

pub mod change;
mod kinds;
pub mod peek;
mod place;
mod tag;
pub mod template;
pub mod words;
pub use peek::zip::Zip;

use std::path::{Path, PathBuf};

use base64::Engine;

use crate::agent::workspace::Workspace;
use crate::config::{strings, work_strings as text};
use crate::state::Ctx;
use crate::storage::repos::code::{self, KEY_WORKSPACE};
use crate::storage::repos::settings;

pub use kinds::size;
pub use peek::Peek;
pub use place::{carried, fresh, inside, look, rescue, Seen};
pub use tag::{block, choose, path_of, take, written, CLOSE, OPEN};

/// What a card shows of a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub name: String,
    /// Nothing when the file is no longer there.
    pub size: Option<u64>,
    /// What is in it, as far as it can be shown.
    pub peek: Peek,
    /// How much is in it: "3 pages".
    pub much: Option<String>,
}

/// Reads what a card needs. Slow for large files, so never on the screen's own thread.
pub fn card(root: &Path, path: &str) -> Card {
    let name = path.rsplit('/').next().unwrap_or(path).to_string();
    let file = place::locate(root, path);
    let size = file
        .as_ref()
        .and_then(|f| f.metadata().ok())
        .map(|m| m.len());
    let (peek, much) = match (&file, kinds::of(&name), size) {
        (Some(file), Some(kind), Some(size)) => peek::of(file, kind, size),
        _ => Default::default(),
    };
    Card {
        name,
        size,
        peek,
        much,
    }
}

impl Card {
    /// How many pages there are, from the word on it.
    pub fn pages(&self) -> usize {
        let much = self.much.as_deref().unwrap_or_default();
        much.split(' ')
            .next()
            .and_then(|n| n.parse().ok())
            .unwrap_or_default()
    }
}

/// One page of a PDF, for reading it in the app.
pub fn page(root: &Path, path: &str, number: usize) -> Option<String> {
    const WIDE: u32 = 1440;
    let file = place::locate(root, path)?;
    crate::platform::pdf_page(&file, number, WIDE).map(|(page, _)| page)
}

/// The file for reading it in the app, and whether something of it was left out.
pub fn whole(root: &Path, path: &str) -> Option<(Peek, bool)> {
    let file = place::locate(root, path)?;
    let size = file.metadata().ok()?.len();
    peek::whole(&file, kinds::of(path)?, size)
}

/// Works out the Excel files a command just made. The model is told the results and what is wrong
/// with the output of the command: it mends the file before anybody gets it, and need not write a
/// check of its own.
pub async fn formulas(root: Option<PathBuf>, files: &[String]) -> String {
    let sheets = files.iter().filter(|f| f.to_lowercase().ends_with(".xlsx"));
    let sheets: Vec<String> = sheets.cloned().collect();
    let Some(root) = root.filter(|_| !sheets.is_empty()) else {
        return String::new();
    };
    let look = tokio::task::spawn_blocking(move || {
        let told = sheets.iter().filter_map(|path| {
            let report = peek::formulas(&place::locate(&root, path)?)?;
            Some(told(path, &report))
        });
        told.collect::<String>()
    });
    look.await.unwrap_or_default()
}

fn told(path: &str, report: &peek::Report) -> String {
    let list = |lines: &[String], most: usize| lines[..lines.len().min(most)].join("\n- ");
    let (all, wrong, unsure) = (report.formulas, report.wrong.len(), report.unsure.len());
    let mut out = format!("\nThe app worked out the {all} formulas in {path}. ");
    out.push_str(&match (wrong, unsure) {
        (0, 0) => "All of them work, so no other check is needed.".to_string(),
        (0, _) => format!(
            "None is broken; {unsure} use functions it does not know:\n- {}",
            list(&report.unsure, 4)
        ),
        _ => format!(
            "{wrong} are broken. Correct them before you hand it over:\n- {}",
            list(&report.wrong, 8)
        ),
    });
    if !report.results.is_empty() {
        out.push_str("\nResults:\n- ");
        out.push_str(&list(&report.results, 12));
    }
    out
}

/// What can be done with a file from its card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Open,
    /// The share sheet, or the folder where there is no such sheet.
    Share,
    /// A copy in the person's Downloads.
    Save,
}

/// Does it. The answer is a line for the person, empty when they see it themselves. The path is
/// checked again here, as it was written by a model.
pub fn act(root: &Path, path: &str, deed: Deed) -> Result<&'static str, String> {
    let found = place::locate(root, path).ok_or_else(|| text::FILE_GONE.to_string())?;
    run(&found, deed)
}

fn run(file: &Path, deed: Deed) -> Result<&'static str, String> {
    let kind = file.to_str().and_then(kinds::of);
    let mime = kind.ok_or_else(|| text::FILE_GONE.to_string())?.mime;
    match deed {
        Deed::Open => crate::platform::open_file(file, mime).map(|()| ""),
        Deed::Share => crate::platform::share_file(file, mime).map(|()| ""),
        Deed::Save => crate::platform::keep_file(file, mime).map(|()| text::FILE_IN_DOWNLOADS),
    }
}

/// The same for a picture that is kept inside the app, by its `data:` address.
pub fn act_on_picture(dir: &Path, data: &str, deed: Deed) -> Result<&'static str, String> {
    let fail = || text::FILE_FAILED.to_string();
    if deed == Deed::Save {
        let kept = crate::platform::save_image(data);
        return kept.then_some(strings::PICTURE_SAVED).ok_or_else(fail);
    }
    let (head, body) = data.split_once(";base64,").ok_or_else(fail)?;
    let ending = match head {
        "data:image/png" => "png",
        "data:image/webp" => "webp",
        "data:image/gif" => "gif",
        _ => "jpg",
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(body)
        .map_err(|_| fail())?;
    let dir = dir.join("lent");
    std::fs::create_dir_all(&dir).map_err(|_| fail())?;
    let file = dir.join(format!("picture.{ending}"));
    std::fs::write(&file, bytes).map_err(|_| fail())?;
    run(&file, deed)
}

/// The file a card stands for, when it is one of the folder's own.
pub fn located(root: &Path, path: &str) -> Option<PathBuf> {
    place::locate(root, path)
}

/// The folder chats work in, once there is one.
pub fn chat_root(ctx: &Ctx) -> Option<PathBuf> {
    let id = settings::get(&ctx.db, &ctx.owner_id, KEY_WORKSPACE)
        .ok()
        .flatten()?;
    folder(&code::get(&ctx.db, &ctx.owner_id, &id)?.root)
}

/// The folder of a project, when it is an ordinary one. Files in a folder that Android only lends
/// through its picker have no path to open.
pub fn folder(root: &str) -> Option<PathBuf> {
    match Workspace::open(root) {
        Workspace::Dir(dir) => Some(dir),
        Workspace::Tree { .. } => None,
    }
}

/// Whether a new file of this name is likely what was asked for, not a step on the way.
pub fn wanted(path: &str) -> bool {
    kinds::of(path).is_some_and(|k| k.wanted)
}

/// Tells the model which files a command made, so it can name them without looking.
pub fn news(files: &[String]) -> String {
    const NAMED: usize = 12;
    if files.is_empty() {
        return String::new();
    }
    let more = files.len().saturating_sub(NAMED);
    let named = files[..files.len().min(NAMED)].join(", ");
    match more {
        0 => format!("New or changed files: {named}"),
        n => format!("New or changed files: {named} and {n} more"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_shows_pictures_and_knows_when_a_file_is_gone() {
        let dir = std::env::temp_dir().join(format!("aureo-card-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("a")).expect("dir");
        std::fs::write(dir.join("a/x.png"), [1, 2, 3]).expect("file");
        let c = card(&dir, "a/x.png");
        assert_eq!((c.name.as_str(), c.size), ("x.png", Some(3)));
        assert_eq!(c.peek, Peek::Picture("data:image/png;base64,AQID".into()));
        std::fs::remove_file(dir.join("a/x.png")).expect("remove");
        assert_eq!(card(&dir, "a/x.png").size, None);
        assert_eq!(
            act(&dir, "a/x.png", Deed::Open),
            Err(text::FILE_GONE.into())
        );
        assert_eq!(
            act(&dir, "../x.png", Deed::Save),
            Err(text::FILE_GONE.into())
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_command_tells_what_it_made() {
        let files: Vec<String> = (0..14).map(|n| format!("{n}.png")).collect();
        assert_eq!(news(&files[..2]), "New or changed files: 0.png, 1.png");
        assert!(news(&files).ends_with("11.png and 2 more"));
        assert_eq!(news(&[]), "");
    }
}
