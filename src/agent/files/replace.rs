//! Finding words in all files of a project, and replacing them.

use super::workspace::Workspace;

/// Files and places at most.
const FILES: usize = 3_000;
const PLACES: usize = 400;
const LARGE: u64 = 1024 * 1024;

/// One line that holds the words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub path: String,
    pub line: usize,
    pub text: String,
}

/// Where `what` begins and ends in a text.
fn places_in(text: &str, what: &str, exact: bool) -> Vec<(usize, usize)> {
    if what.is_empty() {
        return Vec::new();
    }
    if exact {
        return text
            .match_indices(what)
            .map(|(i, m)| (i, i + m.len()))
            .collect();
    }
    // Letter by letter, as some change their length when they become small.
    let want: Vec<char> = what.chars().flat_map(char::to_lowercase).collect();
    let all: Vec<(usize, char)> = text.char_indices().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < all.len() {
        let (mut at, mut k) = (0, i);
        while at < want.len() && k < all.len() {
            let low = all[k].1.to_lowercase();
            let n = low.clone().count();
            if at + n > want.len() || !low.eq(want[at..at + n].iter().copied()) {
                break;
            }
            at += n;
            k += 1;
        }
        if at == want.len() {
            out.push((all[i].0, all.get(k).map_or(text.len(), |c| c.0)));
            i = k;
        } else {
            i += 1;
        }
    }
    out
}

fn texts(ws: &Workspace) -> impl Iterator<Item = (String, String)> + '_ {
    let files = ws.files(FILES).unwrap_or_default().into_iter();
    files
        .filter(|(_, size)| *size <= LARGE)
        .filter_map(|(p, _)| {
            let text = ws.read(&p).ok()?;
            Some((p, text))
        })
}

/// The lines with the words, and how many places there are in how many files.
pub fn find(ws: &Workspace, what: &str, exact: bool) -> (Vec<Place>, usize, usize) {
    let (mut out, mut count, mut files) = (Vec::new(), 0, 0);
    for (path, text) in texts(ws) {
        let found = places_in(&text, what, exact);
        if found.is_empty() {
            continue;
        }
        files += 1;
        count += found.len();
        let mut last = 0;
        for (at, _) in found {
            let line = text[..at].matches('\n').count() + 1;
            if line != last && out.len() < PLACES {
                let shown = text.lines().nth(line - 1).unwrap_or_default().trim();
                let text = shown.chars().take(160).collect();
                out.push(Place {
                    path: path.clone(),
                    line,
                    text,
                });
            }
            last = line;
        }
    }
    (out, count, files)
}

/// Replaces the words everywhere. Gives the files as they were, for taking it back.
pub fn replace(
    ws: &Workspace,
    what: &str,
    with: &str,
    exact: bool,
) -> Result<Vec<(String, String)>, String> {
    let mut before = Vec::new();
    let all: Vec<(String, String)> = texts(ws).collect();
    for (path, text) in all {
        let found = places_in(&text, what, exact);
        if found.is_empty() {
            continue;
        }
        let (mut new, mut from) = (String::with_capacity(text.len()), 0);
        for (a, b) in found {
            new.push_str(&text[from..a]);
            new.push_str(with);
            from = b;
        }
        new.push_str(&text[from..]);
        if let Err(e) = ws.write(&path, &new) {
            // Half of it done would be worse than nothing.
            back(ws, &before);
            return Err(format!("{path}: {e}"));
        }
        before.push((path, text));
    }
    Ok(before)
}

pub fn back(ws: &Workspace, before: &[(String, String)]) {
    for (path, text) in before {
        let _ = ws.write(path, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_replaced_in_all_files_and_back() {
        let dir = std::env::temp_dir().join(format!("aureo-replace-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("src")).expect("dir");
        std::fs::write(dir.join("src/a.js"), "let Color = 1;\ncolor(color);\n").expect("a");
        std::fs::write(dir.join("b.txt"), "no match").expect("b");
        let ws = Workspace::Dir(dir.clone());
        let (places, count, files) = find(&ws, "color", false);
        assert_eq!((places.len(), count, files), (2, 3, 1));
        assert_eq!(
            (places[1].line, places[1].text.as_str()),
            (2, "color(color);")
        );
        assert_eq!(find(&ws, "color", true).1, 2);
        let before = replace(&ws, "color", "tint", false).expect("replace");
        let now = || std::fs::read_to_string(dir.join("src/a.js")).expect("read");
        assert_eq!(now(), "let tint = 1;\ntint(tint);\n");
        back(&ws, &before);
        assert!(now().contains("Color"));
        assert!(find(&ws, "", false).0.is_empty());
        assert_eq!(places_in("ÄÖ äö", "äö", false), [(0, 4), (5, 9)]);
        std::fs::remove_dir_all(dir).ok();
    }
}
