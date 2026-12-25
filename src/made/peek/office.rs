//! The words of documents and slides, which are XML files in an archive.

use super::zip::Zip;
use super::{Line, Room};

/// The tags of an XML text, each with the words behind it.
pub fn tags(xml: &str) -> impl Iterator<Item = (&str, &str)> {
    xml.split('<')
        .skip(1)
        .filter_map(|part| part.split_once('>'))
}

pub fn plain(words: &str) -> String {
    let words = words
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'");
    words.replace("&amp;", "&")
}

pub fn is(tag: &str, name: &str) -> bool {
    tag.strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '/', '\n', '\r', '\t']))
}

pub fn value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[at..].split('"').next()
}

/// The paragraphs of Word and PowerPoint, which differ in the letter in front of their tags.
fn paragraphs(xml: &str, set: char, room: &Room) -> Vec<Line> {
    let [text, end, tab, stop, style] =
        ["t", "/p", "tab", "br", "pStyle"].map(|n| match n.strip_prefix('/') {
            Some(n) => format!("/{set}:{n}"),
            None => format!("{set}:{n}"),
        });
    let (mut out, mut now, mut head) = (Vec::new(), String::new(), false);
    for (tag, words) in tags(xml) {
        if is(tag, &text) {
            now.push_str(&plain(words));
        } else if is(tag, &tab) || is(tag, &stop) {
            now.push(' ');
        } else if is(tag, &style) {
            let name = value(tag, "w:val").unwrap_or_default();
            head = name.starts_with("Heading") || name.starts_with("Title");
        } else if tag == end {
            let line: String = now.trim().chars().take(room.wide).collect();
            if !line.is_empty() {
                out.push((head, line));
            }
            now.clear();
            head = false;
            if out.len() == room.lines {
                break;
            }
        }
    }
    out
}

pub fn paper(zip: &Zip, room: &Room) -> Option<Vec<Line>> {
    Some(paragraphs(&zip.read("word/document.xml")?, 'w', room))
}

/// All that is written in a file, in one line.
pub fn written(xml: &str, set: char, room: &Room) -> String {
    let lines = paragraphs(xml, set, room).into_iter();
    lines.map(|(_, line)| line).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::super::zip::pack;
    use super::super::CARD;
    use super::*;

    fn zip(files: &[(&str, &str)]) -> Zip {
        Zip::read_all(pack(files)).expect("zip")
    }

    #[test]
    fn a_document_gives_its_paragraphs() {
        let xml = "<?xml version=\"1.0\"?><w:document><w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r>\
<w:t>Plan</w:t></w:r></w:p><w:p/><w:p><w:r><w:t xml:space=\"preserve\">Tea </w:t></w:r><w:r><w:t>&amp; cake</w:t></w:r></w:p>";
        let got = paper(&zip(&[("word/document.xml", xml)]), &CARD).expect("paper");
        assert_eq!(got, [(true, "Plan".into()), (false, "Tea & cake".into())]);
    }
}
