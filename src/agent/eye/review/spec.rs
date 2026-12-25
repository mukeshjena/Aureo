//! What a rebuilt page still lacks: the measured parts of the original, held against the code.

use std::collections::HashSet;

use crate::agent::workspace::Workspace;

/// Where the app's module puts what it measured.
pub const SPEC: &str = "original/spec.md";
/// Letters of the parts handed over at once, and of one of them.
const ROOM: usize = 14_000;
const ONE: usize = 9_000;
/// Parts handed over at once.
const MOST: usize = 4;
/// Files read, and the endings of those that hold words of a page.
const FILES: usize = 60;
const CODE: [&str; 10] = [
    ".css", ".html", ".htm", ".js", ".mjs", ".jsx", ".ts", ".tsx", ".vue", ".json",
];
/// The longest tag that is taken out of a script, where a "<" may also mean less than.
const TAG: usize = 160;

/// A piece of the original with its words and pictures.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub name: String,
    lines: String,
    words: Vec<String>,
    pictures: Vec<String>,
}

/// A part that is missing, or only begun, and the words of it that are not there.
#[derive(Debug, Clone, PartialEq)]
pub struct Gap {
    pub part: Part,
    lacks: Vec<String>,
}

/// The words in quotes of a line such as `- h2: "Hello" -> /x  [font-size 17px]`.
fn quoted(line: &str) -> Option<&str> {
    let (_, rest) = line.strip_prefix("- ")?.split_once(": ")?;
    let rest = rest.strip_prefix('"')?;
    let ends = ["\" ->", "\"  [", "\" (", "\"  {"];
    let end = ends.iter().filter_map(|e| rest.find(e)).min();
    end.or_else(|| rest.rfind('"')).map(|e| &rest[..e])
}

/// The file names without folder and ending of the pictures in a line.
fn pictures(line: &str) -> Vec<String> {
    let names = line.split("pictures/").skip(1);
    let bare = |s: &str| {
        let end = s.find([' ', ',', ')', '"']).unwrap_or(s.len());
        let name = &s[..end];
        name.rsplit_once('.').map_or(name, |(n, _)| n).to_string()
    };
    names.map(bare).filter(|n| !n.is_empty()).collect()
}

/// The parts of the measured page, from top to bottom. One that is only a box belongs to the
/// part it stands around.
pub fn parts(spec: &str) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    let mut now: Option<Part> = None;
    for line in spec.lines() {
        if let Some(name) = line
            .strip_prefix("## ")
            .or_else(|| line.strip_prefix("### "))
        {
            let around = match now.take() {
                // A single line is a heading for readers that speak, or the title of what follows.
                Some(p) if p.words.len() < 2 && p.pictures.is_empty() => p.lines,
                Some(p) => {
                    out.push(p);
                    String::new()
                }
                None => String::new(),
            };
            now = (name.trim() != "Whole page").then(|| Part {
                name: name.trim().to_string(),
                lines: format!("{around}{line}\n"),
                ..Part::default()
            });
            continue;
        }
        let Some(p) = now.as_mut().filter(|_| !line.trim().is_empty()) else {
            continue;
        };
        p.lines.push_str(line);
        p.lines.push('\n');
        // What a form holds hidden and the drawings are nothing to read.
        if !line.starts_with("- field") {
            p.words.extend(quoted(line).map(str::to_string));
        }
        if line.starts_with("- picture") {
            p.pictures.extend(pictures(line));
        }
    }
    out.extend(now.filter(|p| !p.words.is_empty() || !p.pictures.is_empty()));
    out
}

/// Small letters and digits only, without tags and signs written as names.
fn flat(text: &str, longest: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let tail = &rest[c.len_utf8()..];
        let skipped = match c {
            '<' if tail.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') => {
                tail.find('>').filter(|e| *e < longest).map(|e| e + 1)
            }
            '&' => tail.find(';').filter(|e| (1..9).contains(e)).map(|e| e + 1),
            '\\' if tail.starts_with('u') && tail.is_char_boundary(5.min(tail.len())) => {
                Some(5.min(tail.len()))
            }
            _ => None,
        };
        match skipped {
            Some(n) => rest = &tail[n..],
            None => {
                if c.is_alphanumeric() {
                    out.extend(c.to_lowercase());
                }
                rest = tail;
            }
        }
    }
    out
}

fn key(text: &str) -> String {
    flat(text, usize::MAX).chars().take(60).collect()
}

/// Whether nearly all words of a longer text are there one by one: several elements read as one
/// text when they were measured.
fn scattered(text: &str, page: &str) -> bool {
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words: Vec<String> = words.filter(|w| w.len() > 3).map(key).collect();
    let there = words.iter().filter(|w| page.contains(w.as_str())).count();
    words.len() > 3 && there * 4 >= words.len() * 3
}

/// The parts of which too much is not in the page. `page` is its code as [`flat`] text, `raw` as it is.
fn lacking(parts: &[Part], page: &str, raw: &str) -> Vec<Gap> {
    let mut out = Vec::new();
    for p in parts {
        let mut seen = HashSet::new();
        // Words such as "Buy" and "Item 3" stand everywhere and prove nothing.
        let letters = |k: &str| k.chars().filter(|c| c.is_alphabetic()).count();
        let told: Vec<(&String, String)> = p.words.iter().map(|w| (w, key(w))).collect();
        let told: Vec<_> = told
            .into_iter()
            .filter(|(_, k)| letters(k) > 4 && seen.insert(k.clone()))
            .collect();
        let lacks: Vec<String> = told
            .iter()
            .filter(|(w, k)| !page.contains(k.as_str()) && !scattered(w, page))
            .map(|(w, _)| (*w).clone())
            .collect();
        let few = lacks.len() * 5 > told.len() * 2;
        let bare = !p.pictures.is_empty() && !p.pictures.iter().any(|n| raw.contains(n.as_str()));
        if few || bare {
            out.push(Gap {
                part: p.clone(),
                lacks,
            });
        }
    }
    out
}

/// The code of the page, without what was loaded from the original.
fn own(ws: &Workspace) -> Vec<String> {
    let holds = |p: &str| !p.starts_with("original") && CODE.iter().any(|e| p.ends_with(e));
    let files = ws.files(1000).unwrap_or_default().into_iter();
    files
        .map(|(p, _)| p)
        .filter(|p| holds(p))
        .take(FILES)
        .collect()
}

fn is_page(path: &str) -> bool {
    path.ends_with(".html") || path.ends_with(".htm")
}

/// Whether there is a page at all.
pub fn is_begun(ws: &Workspace) -> bool {
    own(ws).iter().any(|p| is_page(p))
}

/// What the page in this folder lacks, and how many parts the original has. `None` when no
/// original was measured.
pub fn gaps(ws: &Workspace) -> Option<(Vec<Gap>, usize)> {
    let parts = parts(&ws.read(SPEC).ok()?);
    let (mut page, mut raw) = (String::new(), String::new());
    for path in &own(ws) {
        let text = ws.read(path).unwrap_or_default();
        raw.push_str(&text);
        if path.ends_with(".css") {
            continue;
        }
        let markup = is_page(path);
        page.push_str(&flat(&text, if markup { usize::MAX } else { TAG }));
        page.push(' ');
    }
    (!parts.is_empty()).then(|| (lacking(&parts, &page, &raw), parts.len()))
}

/// The address the spec was made from.
pub fn address(ws: &Workspace) -> Option<String> {
    let spec = ws.read(SPEC).ok()?;
    let line = spec.lines().take(4).find(|l| l.starts_with("http"))?;
    Some(line.trim().to_string())
}

fn cut(text: &str, most: usize) -> &str {
    let mut end = text.len().min(most);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Hands the model the next missing parts with all that was measured of them.
pub fn ask(gaps: &[Gap], all: usize) -> String {
    let mut out = format!(
        "The page is not complete: {} of the {all} parts of the original are missing or only begun. \
Build the following ones now, each in full, at its place in the order of the original, with exactly \
these words, links, pictures and measurements. Keep what is there already. Change the files in this \
reply; do not describe the parts and do not call the page finished. The app then hands you the next ones.",
        gaps.len()
    );
    let start = out.len();
    for g in gaps.iter().take(MOST) {
        let body = cut(&g.part.lines, ONE);
        if out.len() > start && out.len() - start + body.len() > ROOM {
            break;
        }
        out.push_str(&format!("\n\n{}", body.trim_end()));
        if !g.lacks.is_empty() && g.lacks.len() < g.part.words.len() {
            let named: Vec<String> = g
                .lacks
                .iter()
                .take(12)
                .map(|w| format!("\"{w}\""))
                .collect();
            out.push_str(&format!("\nNot there yet: {}", named.join(", ")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC_TEXT: &str = "# Shop\nhttps://shop.example\n\n## Whole page\nbody: x\n- h1: \"Shop\"  [font-size 17px]\n\n## nav.bar #bar\n   box: height 44px\n- li: \"Support\" -> /support (drawing drawn/01.svg)\n- li: \"Entertainment\" -> /tv\n\n### div.tile\n   box: min-height 580px\n\n### div.content\n   box: display flex\n- h2: \"Gifts they\u{2019}ll love\"  [font-size 56px]\n- a: \"Buy\" -> /buy  [font-size 17px]\n- picture: pictures/hero_large.jpg 6016x1384 (phone pictures/hero_small.jpg 1468x1000)  alt \"\"\n\n## footer.foot\n- li: \"Privacy Policy\" -> /privacy\n- li: \"Terms of Use\" -> /terms\n";

    #[test]
    fn a_box_belongs_to_the_part_inside_it() {
        let all = parts(SPEC_TEXT);
        let names: Vec<&str> = all.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["nav.bar #bar", "div.content", "footer.foot"]);
        assert!(all[1].lines.contains("min-height 580px"));
        assert!(scattered(
            "Stream now ComedyTwo sisters return",
            "comedytwosistersreturn streamnow"
        ));
        assert_eq!(all[1].words, ["Gifts they\u{2019}ll love", "Buy"]);
        assert_eq!(all[1].pictures, ["hero_large", "hero_small"]);
    }

    #[test]
    fn missing_parts_are_found_however_the_words_are_written() {
        let all = parts(SPEC_TEXT);
        let find = |html: &str| -> Vec<String> {
            let gaps = lacking(&all, &flat(html, usize::MAX), html);
            gaps.into_iter().map(|g| g.part.name).collect()
        };
        assert_eq!(find("<p>Nothing</p>").len(), 3);
        let half = "<a>Support</a><a>Entertainment</a><h2>Gifts they&rsquo;ll <br>love</h2><img src=\"assets/hero_large.jpg\">";
        assert_eq!(find(half), ["footer.foot"]);
        assert_eq!(find(&half.replace("hero_large", "x")).len(), 2);
        let script = flat("t:'Gifts they\\u2019ll love',a:i<n&&b", TAG);
        assert!(script.contains("giftstheylllove"));
        let gaps = lacking(&all, &flat(half, usize::MAX), half);
        assert!(
            ask(&gaps, 3).contains("1 of the 3 parts") && ask(&gaps, 3).contains("Terms of Use")
        );
    }

    /// Prints what a real rebuilt site lacks: `COPY_DIR` is its folder.
    #[test]
    #[ignore = "needs files"]
    fn real_folder() {
        let dir = std::env::var("COPY_DIR").expect("COPY_DIR");
        let (gaps, all) = gaps(&Workspace::Dir(dir.into())).expect("spec");
        for g in &gaps {
            let total = g.part.words.len();
            println!(
                "- {} lacks {} of {total}: {:?}",
                g.part.name,
                g.lacks.len(),
                g.lacks
            );
        }
        println!("{} of {all}\n{}", gaps.len(), ask(&gaps, all));
    }
}
