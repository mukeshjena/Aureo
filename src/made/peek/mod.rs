//! A look into a file for its card: the picture, the first page, the first rows; and the same with
//! far more room for reading it. Everything here may be cut short, and a file that cannot be read
//! simply shows no look.

mod office;
mod page;
mod sheet;
mod slide;
mod table;
pub mod zip;

use std::io::Read;
use std::path::Path;

use base64::Engine;

use super::kinds::Kind;
pub use sheet::Report;
pub use slide::Slide;
pub use table::{counts, Grid};

/// Larger pictures are not shown in the card, only opened.
const PICTURE_BYTES: u64 = 6 * 1024 * 1024;
/// Larger documents are not unpacked for a look.
const PACKED_BYTES: u64 = 24 * 1024 * 1024;

/// How much of a file is shown.
#[derive(Debug)]
pub struct Room {
    rows: usize,
    columns: usize,
    cell: usize,
    lines: usize,
    /// Letters in a line.
    wide: usize,
    /// Slides, and sheets of a table.
    pages: usize,
    names: usize,
    /// How much is read of a text file, and of a web page, which is shown whole or not at all.
    text: u64,
    web: u64,
    /// For reading, not only for a glance.
    reading: bool,
}

const CARD: Room = Room {
    rows: 12,
    columns: 10,
    cell: 70,
    lines: 16,
    wide: 200,
    pages: 1,
    names: 6,
    text: 24 * 1024,
    web: 400 * 1024,
    reading: false,
};

const WHOLE: Room = Room {
    rows: 400,
    columns: 26,
    cell: 400,
    lines: 2_000,
    wide: 20_000,
    pages: 60,
    names: 600,
    text: 160 * 1024,
    web: 3 * 1024 * 1024,
    reading: true,
};

impl Room {
    fn cell(&self, text: &str) -> String {
        text.trim().chars().take(self.cell).collect()
    }
}

/// How wide the first page of a PDF is drawn.
const PAGE_WIDTH: u32 = 900;

/// A line of a document, and whether it is a heading.
pub type Line = (bool, String);

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Peek {
    #[default]
    None,
    /// The picture itself, as a `data:` address.
    Picture(String),
    /// The first page of a PDF, drawn.
    Page(String),
    /// Its sheets; a card has the first one.
    Table(Vec<Grid>),
    /// Its slides, drawn; a card has the first one.
    Slides(Vec<Slide>),
    Paper(Vec<Line>),
    Code(String),
    /// Markdown as it was written, for reading.
    Marked(String),
    /// A web page, to be shown without any rights.
    Web(String),
    /// Names in an archive.
    Names(Vec<String>),
}

/// The look, and a word on how much there is ("3 pages").
pub fn of(file: &Path, kind: &Kind, size: u64) -> (Peek, Option<String>) {
    look(file, kind, size, &CARD).unwrap_or_default()
}

/// What the formulas of an Excel file come to, and what is wrong with them.
pub fn formulas(file: &Path) -> Option<Report> {
    let small = file.metadata().is_ok_and(|m| m.len() <= PACKED_BYTES);
    let zip = small.then(|| zip::Zip::open(file)).flatten()?;
    Some(sheet::report(&zip)).filter(|r| r.formulas > 0)
}

/// The file for a model: only the words count, and far more of them.
pub fn for_words(file: &Path, kind: &Kind, size: u64) -> Option<Peek> {
    const ALL: Room = Room {
        rows: 3_000,
        columns: 60,
        lines: 12_000,
        pages: 200,
        ..WHOLE
    };
    look(file, kind, size, &ALL).map(|(peek, _)| peek)
}

/// The file for reading it, and whether something of it was left out.
pub fn whole(file: &Path, kind: &Kind, size: u64) -> Option<(Peek, bool)> {
    let (peek, _) = look(file, kind, size, &WHOLE)?;
    let cut = match &peek {
        Peek::Table(grids) => {
            grids.iter().any(|g| g.cut) || matches!(kind.ending, "csv" | "tsv") && size > WHOLE.text
        }
        Peek::Paper(lines) => lines.len() >= WHOLE.lines,
        Peek::Slides(slides) => slides.len() >= WHOLE.pages,
        Peek::Names(names) => names.len() >= WHOLE.names,
        Peek::Code(_) | Peek::Marked(_) => size > WHOLE.text,
        _ => false,
    };
    Some((peek, cut))
}

fn count(n: usize, one: &str, many: &str) -> Option<String> {
    (n > 0).then(|| format!("{n} {}", if n == 1 { one } else { many }))
}

fn look(file: &Path, kind: &Kind, size: u64, room: &Room) -> Option<(Peek, Option<String>)> {
    if kind.picture {
        let bytes = (size <= PICTURE_BYTES)
            .then(|| std::fs::read(file).ok())
            .flatten()?;
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        return Some((
            Peek::Picture(format!("data:{};base64,{data}", kind.mime)),
            None,
        ));
    }
    let packed = || {
        (size <= PACKED_BYTES)
            .then(|| zip::Zip::open(file))
            .flatten()
    };
    let text = || text_upto(file, room.text);
    let some = |lines: Vec<Line>| (!lines.is_empty()).then_some(lines);
    Some(match kind.ending {
        "pdf" => {
            let (page, pages) = crate::platform::pdf_page(file, 0, PAGE_WIDTH)?;
            (Peek::Page(page), count(pages, "page", "pages"))
        }
        "csv" => (Peek::Table(vec![table::rows(&text()?, None, room)?]), None),
        "tsv" => (
            Peek::Table(vec![table::rows(&text()?, Some('\t'), room)?]),
            None,
        ),
        "xlsx" => {
            let zip = packed()?;
            let (grids, sheets) = sheet::sheets(&zip, room)?;
            let charts = count(sheet::charts(&zip), "chart", "charts");
            let much = count(sheets, "sheet", "sheets").into_iter().chain(charts);
            (
                Peek::Table(grids),
                Some(much.collect::<Vec<_>>().join(" \u{b7} ")),
            )
        }
        "docx" => (Peek::Paper(some(office::paper(&packed()?, room)?)?), None),
        "pptx" => {
            let (read, slides) = slide::slides(&packed()?, room)?;
            (Peek::Slides(read), count(slides, "slide", "slides"))
        }
        "zip" => {
            let names = packed()?.names();
            let all = names.len();
            let first = names.into_iter().take(room.names).collect();
            (Peek::Names(first), count(all, "file", "files"))
        }
        "html" => {
            let page = (size <= room.web)
                .then(|| std::fs::read(file).ok())
                .flatten()?;
            let page = String::from_utf8_lossy(&page);
            let made = page::drawn(file, &page);
            let shown = made.unwrap_or_else(|| page::alone(file, &page, room));
            (Peek::Web(shown), None)
        }
        "md" if room.reading => (Peek::Marked(text()?), None),
        "md" => (Peek::Paper(some(markdown(&text()?))?), None),
        _ if kind.text && room.reading => (Peek::Code(text()?), None),
        _ if kind.text => (Peek::Code(first_lines(&text()?)), None),
        _ => return None,
    })
}

/// The beginning of a text file.
fn text_upto(file: &Path, most: u64) -> Option<String> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(file).ok()?;
    file.take(most).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\u{feff}').trim_end();
    (!text.is_empty()).then(|| text.to_string())
}

fn cut(line: &str) -> String {
    line.chars().take(CARD.wide).collect()
}

fn first_lines(text: &str) -> String {
    let lines: Vec<String> = text.lines().take(CARD.lines).map(cut).collect();
    lines.join("\n")
}

/// The words of Markdown without its marks; enough for a small picture of it.
fn markdown(text: &str) -> Vec<Line> {
    let lines = text.lines().map(str::trim);
    let lines = lines.filter(|l| !l.is_empty() && !l.starts_with("```") && *l != "---");
    let read = lines.take(CARD.lines).map(|l| {
        let words = l.trim_start_matches(['#', '>', ' ']);
        (l.starts_with('#'), cut(&words.replace(['*', '`'], "")))
    });
    read.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made::kinds;

    fn peek(name: &str, text: &str) -> Peek {
        let file = std::env::temp_dir().join(format!("{}-{name}", uuid::Uuid::new_v4()));
        std::fs::write(&file, text).expect("file");
        let kind = kinds::of(name).expect("kind");
        let out = of(&file, kind, text.len() as u64).0;
        let _ = std::fs::remove_file(file);
        out
    }

    #[test]
    fn a_page_brings_its_own_styles_only() {
        let dir = std::env::temp_dir().join(format!("aureo-peek-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("css")).expect("folder");
        std::fs::write(dir.join("css/a.css"), "b{color:red}").expect("file");
        let html = "<link rel=\"icon\" href=\"css/a.css\"><link rel=\"stylesheet\" href=\"css/a.css?v=2\"><link href='https://x.y/f.css' rel='stylesheet'><link rel=\"stylesheet\" href=\"../b.css\"><b>x</b>";
        let got = page::alone(&dir.join("index.html"), html, &CARD);
        assert_eq!(got.matches("<style>b{color:red}</style>").count(), 1);
        assert_eq!(got.matches("<link").count(), 3);
        assert!(got.ends_with("<b>x</b>"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_look_fits_the_kind_of_file() {
        assert_eq!(
            peek("a.md", "# Hello\n\nSome **bold** words\n"),
            Peek::Paper(vec![
                (true, "Hello".into()),
                (false, "Some bold words".into())
            ])
        );
        assert_eq!(
            peek("a.csv", "\u{feff}a;b\n1;2"),
            Peek::Table(vec![Grid {
                rows: vec![vec!["a".into(), "b".into()], vec!["1".into(), "2".into()]],
                ..Grid::default()
            }])
        );
        assert_eq!(
            peek("a.json", "{\n  \"a\": 1\n}"),
            Peek::Code("{\n  \"a\": 1\n}".into())
        );
        assert!(matches!(peek("a.html", "<b>x</b>"), Peek::Web(w) if w == "<b>x</b>"));
    }

    #[test]
    fn a_file_is_read_whole_and_says_what_is_missing() {
        let read = |name: &str, text: &str| {
            let file = std::env::temp_dir().join(format!("{}-{name}", uuid::Uuid::new_v4()));
            std::fs::write(&file, text).expect("file");
            let out = whole(&file, kinds::of(name).expect("kind"), text.len() as u64);
            let _ = std::fs::remove_file(file);
            out.expect("whole")
        };
        assert_eq!(
            read("a.md", "# Hello\n\n**b**"),
            (Peek::Marked("# Hello\n\n**b**".into()), false)
        );
        let long = "word\n".repeat(100);
        assert!(matches!(read("a.txt", &long), (Peek::Code(t), false) if t.lines().count() == 100));
        assert!(read("a.txt", &long.repeat(400)).1);
        let (table, cut) = read("a.csv", &"1,2\n".repeat(500));
        assert!(cut && matches!(table, Peek::Table(g) if g[0].rows.len() == WHOLE.rows));
    }

    #[test]
    fn a_broken_file_shows_no_look() {
        for name in ["a.xlsx", "a.docx", "a.pptx", "a.zip"] {
            assert_eq!(peek(name, "not a zip at all, only words"), Peek::None);
        }
        assert_eq!(peek("a.csv", ""), Peek::None);
    }
}
