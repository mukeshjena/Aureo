//! The words of a file that is attached to a message: documents, tables, slides and PDFs become
//! text a model reads, and the pages of a scan become pictures.

use std::path::Path;

use super::kinds;
use super::peek::{self, Peek};

/// Letters of one file that are sent along. More would push the conversation out.
const MOST: usize = 240_000;
/// Pages of a scan that are shown as pictures.
const PICTURED: usize = 8;
const WIDE: u32 = 1240;
/// Letters on a page below which it is taken for a picture.
const THIN: usize = 40;

/// What a file holds for a model.
#[derive(Debug, Default, PartialEq)]
pub struct Read {
    pub words: String,
    /// Pages as `data:` addresses, when they hold no words.
    pub pictures: Vec<String>,
}

fn table(grid: &peek::Grid) -> String {
    let mut out = match grid.name.is_empty() {
        true => String::new(),
        false => format!("## {}\n", grid.name),
    };
    for row in &grid.rows {
        let used = row.iter().rposition(|c| !c.is_empty()).map_or(0, |i| i + 1);
        let cells: Vec<String> = row[..used]
            .iter()
            .map(|c| c.replace(['\n', '|'], " "))
            .collect();
        out.push_str(&cells.join(" | "));
        out.push('\n');
    }
    if grid.cut {
        out.push_str("(more rows were left out)\n");
    }
    out
}

fn of_look(look: Peek) -> Option<String> {
    Some(match look {
        Peek::Table(grids) => grids.iter().map(table).collect::<Vec<_>>().join("\n"),
        Peek::Slides(slides) => {
            let one = |(i, s): (usize, &peek::Slide)| format!("## Slide {}\n{}", i + 1, s.words);
            let all: Vec<String> = slides.iter().enumerate().map(one).collect();
            all.join("\n\n")
        }
        Peek::Paper(lines) => {
            let line = |(head, text): &peek::Line| match head {
                true => format!("# {text}"),
                false => text.clone(),
            };
            lines.iter().map(line).collect::<Vec<_>>().join("\n")
        }
        Peek::Code(t) | Peek::Marked(t) => t,
        Peek::Names(names) => format!("Files in the archive:\n{}", names.join("\n")),
        _ => return None,
    })
}

fn shorten(text: String) -> String {
    match text.char_indices().nth(MOST) {
        Some((at, _)) => format!(
            "{}\n(the rest was left out: the file is too long)",
            &text[..at]
        ),
        None => text,
    }
}

/// Bytes that are text in some way, and no program or picture.
fn plain(file: &Path) -> Option<String> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    let most = MOST as u64 * 4;
    std::fs::File::open(file)
        .ok()?
        .take(most)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.iter().take(8_000).any(|b| *b == 0) {
        return None;
    }
    let text = String::from_utf8_lossy(&bytes);
    let odd = text
        .chars()
        .take(4_000)
        .filter(|c| *c == '\u{fffd}')
        .count();
    (odd < 40).then(|| text.trim_start_matches('\u{feff}').to_string())
}

fn pdf(file: &Path) -> Result<Read, &'static str> {
    let pages = crate::platform::pdf_words(file).unwrap_or_default();
    let words: usize = pages.iter().map(|p| p.trim().chars().count()).sum();
    if !pages.is_empty() && words >= THIN * pages.len().min(20) {
        return Ok(Read {
            // A form feed stands between pages, which the card counts.
            words: shorten(pages.join("\u{c}\n")),
            pictures: Vec::new(),
        });
    }
    let (first, count) = crate::platform::pdf_page(file, 0, WIDE)
        .ok_or("This PDF cannot be opened. Is it locked with a password?")?;
    let mut pictures = vec![first];
    for n in 1..count.min(PICTURED) {
        pictures.extend(crate::platform::pdf_page(file, n, WIDE).map(|(p, _)| p));
    }
    let more = match count > PICTURED {
        true => format!("Pages 1 to {PICTURED} of {count} are attached as pictures."),
        false => format!("Its {count} pages are attached as pictures."),
    };
    Ok(Read {
        words: more,
        pictures,
    })
}

/// Reads a file for a message, or says why it cannot be read.
pub fn read(file: &Path) -> Result<Read, &'static str> {
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let ending = name.rsplit_once('.').map_or("", |(_, e)| e).to_lowercase();
    if ending == "pdf" {
        return pdf(file);
    }
    let kind = kinds::of(name);
    let size = file.metadata().map_err(|_| "The file is gone.")?.len();
    let office = ["docx", "xlsx", "pptx", "zip", "csv", "tsv"].contains(&ending.as_str());
    if let Some(kind) = kind.filter(|_| office) {
        let look = peek::for_words(file, kind, size).and_then(of_look);
        let words = look.ok_or("This file cannot be read. It may be damaged or locked.")?;
        return Ok(Read {
            words: shorten(words),
            pictures: Vec::new(),
        });
    }
    let words = plain(file).ok_or("Aureo cannot read this kind of file.")?;
    Ok(Read {
        words: shorten(words),
        pictures: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(name: &str, bytes: &[u8]) -> Result<Read, &'static str> {
        let dir = std::env::temp_dir().join(format!("aureo-words-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join(name), bytes).expect("file");
        let out = read(&dir.join(name));
        std::fs::remove_dir_all(dir).ok();
        out
    }

    #[test]
    fn files_become_words() {
        assert_eq!(
            with("a.csv", b"a;b\n1;2").expect("table").words,
            "a | b\n1 | 2\n"
        );
        assert_eq!(
            with("main.rs", b"fn main() {}").expect("code").words,
            "fn main() {}"
        );
        assert_eq!(with("Makefile", b"all:").expect("text").words, "all:");
        assert!(with("a.bin", &[0, 1, 2]).is_err() && with("a.docx", b"no zip").is_err());
        let long = with("a.txt", "é".repeat(MOST + 5).as_bytes())
            .expect("long")
            .words;
        assert!(long.ends_with("too long)") && long.chars().count() < MOST + 60);
    }
}
