//! Changing the words of a Word, Excel or PowerPoint file by hand, without another program. Only
//! the words that were changed are written; everything else in the file stays as it is.

use std::io::Write as _;
use std::path::Path;

use super::Zip;

/// Largest file that is changed here, and the largest part in it.
const LARGE: u64 = 30 * 1024 * 1024;
/// Texts offered.
const MOST: usize = 1_500;

/// One text of the file: a paragraph, or what stands in a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The part of the file it is in, and its number in there.
    pub part: String,
    pub at: usize,
    pub text: String,
}

/// How the words are marked: the tag of a text, and the end of what belongs together.
fn tags(ending: &str) -> Option<(&'static str, &'static str)> {
    Some(match ending {
        "docx" => ("w:t", "</w:p>"),
        "pptx" => ("a:t", "</a:p>"),
        "xlsx" => ("t", "</si>"),
        _ => return None,
    })
}

fn is_part(ending: &str, name: &str) -> bool {
    match ending {
        "docx" => {
            let own = name.strip_prefix("word/").unwrap_or_default();
            own == "document.xml"
                || ((own.starts_with("header") || own.starts_with("footer"))
                    && own.ends_with(".xml"))
        }
        "pptx" => name.starts_with("ppt/slides/slide") && name.ends_with(".xml"),
        _ => name == "xl/sharedStrings.xml",
    }
}

fn unescaped(t: &str) -> String {
    t.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn escaped(t: &str) -> String {
    // Signs XML does not know at all would make the file unreadable.
    let clean: String = t
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect();
    clean
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Where the words of a part stand: for each group the ranges of its texts, tags left out.
fn groups(xml: &str, tag: &str, end: &str) -> Vec<Vec<std::ops::Range<usize>>> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let (mut out, mut now, mut at) = (Vec::new(), Vec::new(), 0);
    loop {
        let rest = &xml[at..];
        let text = rest.find(&open);
        let stop = rest.find(end);
        match (text, stop) {
            (Some(t), s) if s.is_none_or(|s| t < s) => {
                let after = at + t + open.len();
                let next = xml[after..].chars().next();
                let Some(head) = xml[after..].find('>') else {
                    break;
                };
                let from = after + head + 1;
                // "<w:tab/>" begins like "<w:t", and "<w:t/>" holds nothing.
                if !matches!(next, Some('>' | ' ')) || xml[..from].ends_with("/>") {
                    at = from;
                    continue;
                }
                let Some(len) = xml[from..].find(&close) else {
                    break;
                };
                now.push(from..from + len);
                at = from + len + close.len();
            }
            (_, Some(s)) => {
                out.push(std::mem::take(&mut now));
                at += s + end.len();
            }
            _ => break,
        }
    }
    out.push(now);
    out
}

fn ending(file: &Path) -> String {
    let end = file.extension().and_then(|e| e.to_str());
    end.unwrap_or_default().to_lowercase()
}

/// Whether the words of this file can be changed here.
pub fn can(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, e)| tags(&e.to_lowercase()).is_some())
}

/// The number in "slide12.xml", so that the second slide comes before the tenth.
fn number(name: &str) -> u32 {
    let digits: String = name.chars().filter(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(0)
}

/// Every text of the file, in order.
pub fn pieces(file: &Path) -> Option<Vec<Piece>> {
    let ending = ending(file);
    let (tag, end) = tags(&ending)?;
    if file.metadata().ok()?.len() > LARGE {
        return None;
    }
    let zip = Zip::open(file)?;
    let mut parts: Vec<String> = zip
        .names()
        .into_iter()
        .filter(|n| is_part(&ending, n))
        .collect();
    parts.sort_by_key(|n| (n != "word/document.xml", number(n)));
    let mut out = Vec::new();
    for part in parts {
        let xml = String::from_utf8(zip.whole(&part, LARGE)?).ok()?;
        for (at, ranges) in groups(&xml, tag, end).into_iter().enumerate() {
            let text: String = ranges.iter().map(|r| unescaped(&xml[r.clone()])).collect();
            if !text.trim().is_empty() && out.len() < MOST {
                out.push(Piece {
                    part: part.clone(),
                    at,
                    text,
                });
            }
        }
    }
    Some(out)
}

/// The part with some of its texts changed. A text keeps the look of its first letters.
fn renewed(xml: &str, tag: &str, end: &str, changes: &[&Piece]) -> String {
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for (at, ranges) in groups(xml, tag, end).into_iter().enumerate() {
        let Some(c) = changes.iter().find(|c| c.at == at) else {
            continue;
        };
        for (i, r) in ranges.into_iter().enumerate() {
            edits.push((
                r,
                if i == 0 {
                    escaped(&c.text)
                } else {
                    String::new()
                },
            ));
        }
    }
    let (mut out, mut from) = (String::with_capacity(xml.len()), 0);
    for (r, text) in edits {
        let mut before = xml[from..r.start].to_string();
        // Spaces at the ends count only with this.
        let bare = format!("<{tag}>");
        if text.trim() != text && before.ends_with(&bare) {
            before.truncate(before.len() - bare.len());
            before.push_str(&format!("<{tag} xml:space=\"preserve\">"));
        }
        out.push_str(&before);
        out.push_str(&text);
        from = r.end;
    }
    out.push_str(&xml[from..]);
    out
}

fn crc(data: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(data);
    c.sum()
}

/// Packs files into an archive.
fn packed(files: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
    let (mut data, mut list) = (Vec::new(), Vec::new());
    for (name, body) in files {
        let mut pack =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        pack.write_all(body).ok()?;
        let small = pack.finish().ok()?;
        let at = u32::try_from(data.len()).ok()?;
        // Version, names in UTF-8, deflate, and a date that every program accepts.
        let mut both: Vec<u8> = vec![20, 0, 0, 8, 8, 0, 0, 0, 0x21, 0x58];
        both.extend(crc(body).to_le_bytes());
        both.extend(u32::try_from(small.len()).ok()?.to_le_bytes());
        both.extend(u32::try_from(body.len()).ok()?.to_le_bytes());
        both.extend(u16::try_from(name.len()).ok()?.to_le_bytes());
        both.extend([0, 0]);
        data.extend([0x50, 0x4b, 3, 4]);
        data.extend(&both);
        data.extend(name.as_bytes());
        data.extend(small);
        list.extend([0x50, 0x4b, 1, 2, 20, 0]);
        list.extend(&both);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let count = u16::try_from(files.len()).ok()?.to_le_bytes();
    let (at, size) = (
        u32::try_from(data.len()).ok()?,
        u32::try_from(list.len()).ok()?,
    );
    data.extend(list);
    data.extend([0x50, 0x4b, 5, 6, 0, 0, 0, 0]);
    data.extend(count);
    data.extend(count);
    data.extend(size.to_le_bytes());
    data.extend(at.to_le_bytes());
    data.extend([0, 0]);
    Some(data)
}

/// Writes the changed texts. The file as it was stays beside it the first time.
pub fn save(file: &Path, changes: &[Piece]) -> Result<(), &'static str> {
    const FAILED: &str = "The file could not be changed.";
    let ending = ending(file);
    let (tag, end) = tags(&ending).ok_or(FAILED)?;
    let zip = Zip::open(file).ok_or(FAILED)?;
    let mut files = Vec::new();
    for name in zip.names() {
        let mut body = zip.whole(&name, LARGE * 4).ok_or(FAILED)?;
        let mine: Vec<&Piece> = changes.iter().filter(|c| c.part == name).collect();
        if !mine.is_empty() {
            let xml = String::from_utf8(body).map_err(|_| FAILED)?;
            body = renewed(&xml, tag, end, &mine).into_bytes();
        }
        files.push((name, body));
    }
    let data = packed(&files).ok_or(FAILED)?;
    // Read again before the old one is touched.
    if Zip::read_all(data.clone()).is_none_or(|z| z.names().len() != files.len()) {
        return Err(FAILED);
    }
    let name = file.file_name().and_then(|n| n.to_str()).ok_or(FAILED)?;
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let before = file.with_file_name(format!("{stem} (before).{ending}"));
    if !before.exists() {
        std::fs::copy(file, before).map_err(|_| FAILED)?;
    }
    let part = file.with_file_name(format!(".{name}.part"));
    std::fs::write(&part, data).map_err(|_| FAILED)?;
    std::fs::rename(part, file).map_err(|_| FAILED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made::peek::zip::pack;

    #[test]
    fn a_changed_paragraph_keeps_the_rest_of_the_file() {
        let xml = "<w:document><w:p><w:r><w:t>Dear </w:t></w:r><w:r><w:tab/><w:t xml:space=\"preserve\">Ann &amp; Bo</w:t></w:r></w:p><w:p><w:r><w:t/></w:r></w:p><w:p><w:r><w:t>Bye</w:t></w:r></w:p></w:document>";
        let dir = std::env::temp_dir().join(format!("aureo-change-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("Letter.docx");
        std::fs::write(
            &file,
            pack(&[("word/document.xml", xml), ("word/styles.xml", "<s/>")]),
        )
        .expect("file");
        let all = pieces(&file).expect("pieces");
        let texts: Vec<&str> = all.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(texts, ["Dear Ann & Bo", "Bye"]);
        let new = Piece {
            text: "Dear <Cy> ".into(),
            ..all[0].clone()
        };
        save(&file, &[new]).expect("save");
        let again = pieces(&file).expect("again");
        assert_eq!(
            (again[0].text.as_str(), again[1].text.as_str()),
            ("Dear <Cy> ", "Bye")
        );
        let zip = Zip::open(&file).expect("zip");
        assert_eq!(zip.read("word/styles.xml").as_deref(), Some("<s/>"));
        let xml = zip.read("word/document.xml").expect("xml");
        assert!(
            xml.contains("<w:tab/>")
                && xml.contains("xml:space=\"preserve\">Dear &lt;Cy&gt; </w:t>")
        );
        assert_eq!(
            pieces(&dir.join("Letter (before).docx")).expect("old")[0].text,
            "Dear Ann & Bo"
        );
        assert!(can("a.PPTX") && !can("a.pdf"));
        std::fs::remove_dir_all(dir).ok();
    }
}
