//! How a model hands over a file, and how the files of a reply are kept in it.

use super::{kinds, place};
use std::path::Path;

const TAG: &str = "<aureo:file";
const END: &str = "</aureo:file>";
/// The mark around the files of a chat's reply, in the style of the other marks.
pub const OPEN: &str = "\u{27e6}made\u{27e7}";
pub const CLOSE: &str = "\u{27e6}/made\u{27e7}";
/// Cards under one reply.
const MOST: usize = 8;
/// Pages and texts are often only on the way to something else. A few of them are the result.
const FEW: usize = 3;

/// The path in a tag, or between it and its end.
pub fn path_of(tag: &str, inner: &str) -> Option<String> {
    let named = crate::agent::protocol::attribute(tag, "path")
        .or_else(|| crate::agent::protocol::attribute(tag, "name"));
    let path = named.unwrap_or_else(|| inner.trim().to_string());
    (!path.is_empty() && !path.contains('\n')).then_some(path)
}

/// Takes the tags out of a reply. One in the middle of a sentence or in code is only talk.
pub fn take(reply: &str) -> (String, Vec<String>) {
    if !reply.contains(TAG) {
        return (reply.to_string(), Vec::new());
    }
    let (mut words, mut files) = (Vec::new(), Vec::new());
    let mut code = false;
    for line in reply.lines() {
        let bare = line.trim();
        if bare.starts_with("```") {
            code = !code;
        }
        if code || !bare.starts_with(TAG) {
            if code || bare != END {
                words.push(line);
            }
            continue;
        }
        // Several may stand on one line.
        for part in bare.split(TAG).skip(1) {
            let (tag, inner) = part.split_once('>').unwrap_or((part, ""));
            let inner = inner.split(END).next().unwrap_or_default();
            files.extend(path_of(tag, inner));
        }
    }
    (words.join("\n").trim().to_string(), files)
}

/// The files a reply gets cards for: the ones the model named, else the ones its commands made.
/// A PDF made with LaTeX comes with its source.
pub fn choose(root: &Path, named: &[String], made: &[String]) -> Vec<String> {
    let mut out = picked(root, named, made);
    for i in (0..out.len()).rev() {
        let Some(name) = out[i].strip_suffix(".pdf") else {
            continue;
        };
        let source = place::inside(root, &format!("{name}.tex"));
        if let Some(source) = source.filter(|s| out.len() < MOST && !out.contains(s)) {
            out.insert(i + 1, source);
        }
    }
    out
}

fn picked(root: &Path, named: &[String], made: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let add = |paths: &[String], out: &mut Vec<String>| {
        for path in paths.iter().filter_map(|p| place::inside(root, p)) {
            if out.len() < MOST && !out.contains(&path) {
                out.push(path);
            }
        }
    };
    add(named, &mut out);
    if !out.is_empty() {
        return out;
    }
    let (wanted, other): (Vec<String>, Vec<String>) = made
        .iter()
        .cloned()
        .partition(|p| kinds::of(p).is_some_and(|k| k.wanted));
    add(&wanted, &mut out);
    if out.is_empty() && other.len() <= FEW {
        add(&other, &mut out);
    }
    out
}

/// The files as they are kept in a chat's reply.
pub fn block(files: &[String]) -> String {
    if files.is_empty() {
        return String::new();
    }
    let json = serde_json::to_string(files).unwrap_or_default();
    let json = json
        .replace('\u{27e6}', "\\u27e6")
        .replace('\u{27e7}', "\\u27e7");
    format!("\n{OPEN}{json}{CLOSE}\n")
}

/// The files as the model wrote them, so it goes on doing so.
pub fn written(files: &[String]) -> String {
    let tags = files.iter().map(|f| {
        let f = f.replace('"', "'");
        format!("{TAG} path=\"{f}\"/>")
    });
    tags.collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_taken_out_of_the_words() {
        let (words, files) = take(
            "Here is your CV.\n\n<aureo:file path=\"cv/cv.pdf\"/>\n<aureo:file path='a.png'></aureo:file>\n<aureo:file>b.csv</aureo:file>",
        );
        assert_eq!(words, "Here is your CV.");
        assert_eq!(files, ["cv/cv.pdf", "a.png", "b.csv"]);
        let two = take("<aureo:file path=\"a.pdf\"/> <aureo:file path=\"b.pdf\"/>");
        assert_eq!((two.0.as_str(), two.1.len()), ("", 2));
    }

    #[test]
    fn talk_about_the_tag_is_left_alone() {
        for text in [
            "Write `<aureo:file path=\"a.pdf\"/>` at the end.",
            "```\n<aureo:file path=\"a.pdf\"/>\n```",
        ] {
            assert_eq!(take(text), (text.to_string(), Vec::new()));
        }
    }

    #[test]
    fn named_files_come_before_found_ones() {
        let dir = std::env::temp_dir().join(format!("aureo-tag-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        for name in ["a.pdf", "page.html", "chart.png"] {
            std::fs::write(dir.join(name), "x").expect("file");
        }
        let all = |l: &[&str]| l.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        let made = all(&["a.pdf", "chart.png", "page.html"]);
        assert_eq!(choose(&dir, &all(&["a.pdf", "a.pdf"]), &made), ["a.pdf"]);
        // The page was only the way to the PDF.
        assert_eq!(choose(&dir, &[], &made), ["a.pdf", "chart.png"]);
        assert_eq!(choose(&dir, &[], &all(&["page.html"])), ["page.html"]);
        // A name that is wrong does not hide what was made.
        assert_eq!(
            choose(&dir, &all(&["b.pdf"]), &made),
            ["a.pdf", "chart.png"]
        );
        // Who gets a PDF made with LaTeX wants to change it later.
        std::fs::write(dir.join("a.tex"), "x").expect("file");
        let both = ["a.pdf", "a.tex", "chart.png"];
        assert_eq!(choose(&dir, &[], &made), both);
        assert_eq!(choose(&dir, &all(&both), &[]), both);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_model_sees_its_own_tag_again() {
        assert_eq!(
            written(&["a b.pdf".into()]),
            "<aureo:file path=\"a b.pdf\"/>"
        );
        assert_eq!(block(&[]), "");
    }
}
