//! The files of a project as lines of a tree. A folder is read when it is opened.

use std::collections::{BTreeSet, HashMap};

use crate::agent::workspace::{FileEntry, Workspace};

/// What the folders that were read hold, by their path.
pub type Folders = HashMap<String, Vec<FileEntry>>;

/// Entries of one folder shown at most.
const MOST: usize = 600;
/// Folders made by tools; they are shown in a quieter colour.
const MADE: [&str; 10] = [
    "node_modules",
    "target",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".cache",
    ".git",
];

/// One visible line.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub path: String,
    pub name: String,
    /// The folder it is in, for a line that stands alone.
    pub under: String,
    pub depth: usize,
    pub dir: bool,
    pub open: bool,
    /// Made by a tool, or hidden.
    pub quiet: bool,
}

fn join(dir: &str, name: &str) -> String {
    match dir {
        "" => name.to_string(),
        d => format!("{d}/{name}"),
    }
}

/// Reads the top folder and every open one. Open folders that are gone are left out.
pub fn load(ws: &Workspace, open: &BTreeSet<String>) -> Result<Folders, String> {
    let mut all = Folders::new();
    all.insert(String::new(), ws.list("")?);
    for dir in open {
        // A folder in a closed one is not on screen.
        let visible = dir
            .match_indices('/')
            .all(|(i, _)| open.contains(&dir[..i]));
        if visible {
            if let Ok(list) = ws.list(dir) {
                all.insert(dir.clone(), list);
            }
        }
    }
    Ok(all)
}

/// The lines on screen, folders first.
pub fn shown(all: &Folders, open: &BTreeSet<String>) -> Vec<Line> {
    let mut out = Vec::new();
    level(all, open, "", 0, false, &mut out);
    out
}

fn level(
    all: &Folders,
    open: &BTreeSet<String>,
    dir: &str,
    depth: usize,
    quiet: bool,
    out: &mut Vec<Line>,
) {
    let Some(list) = all.get(dir) else { return };
    for e in list.iter().filter(|e| e.name != ".git").take(MOST) {
        let path = join(dir, &e.name);
        let is_open = e.dir && open.contains(&path);
        let quiet = quiet || (e.dir && MADE.contains(&e.name.as_str()));
        out.push(Line {
            path: path.clone(),
            name: e.name.clone(),
            under: String::new(),
            depth,
            dir: e.dir,
            open: is_open,
            quiet,
        });
        if is_open {
            level(all, open, &path, depth + 1, quiet, out);
        }
    }
}

/// Files whose path holds `typed`; names that begin with it come first.
pub fn found(files: &[(String, u64)], typed: &str, most: usize) -> Vec<Line> {
    let mut hits: Vec<Line> = files
        .iter()
        .filter(|(p, _)| p.to_lowercase().contains(typed))
        .map(|(p, _)| {
            let (dir, name) = p.rsplit_once('/').unwrap_or(("", p));
            Line {
                path: p.clone(),
                name: name.to_string(),
                under: dir.to_string(),
                depth: 0,
                dir: false,
                open: false,
                quiet: false,
            }
        })
        .collect();
    hits.sort_by_key(|l| {
        let name = l.name.to_lowercase();
        (
            !name.starts_with(typed),
            !name.contains(typed),
            l.path.len(),
        )
    });
    hits.truncate(most);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_folders_show_what_is_in_them() {
        let e = |name: &str, dir| FileEntry {
            name: name.into(),
            dir,
            size: 1,
        };
        let all: Folders = [
            (
                String::new(),
                vec![e(".git", true), e("src", true), e("a.md", false)],
            ),
            (
                "src".into(),
                vec![e("node_modules", true), e("b.rs", false)],
            ),
        ]
        .into();
        let names = |open: &BTreeSet<String>| -> Vec<String> {
            let list = shown(&all, open).into_iter();
            list.map(|l| format!("{}{}", " ".repeat(l.depth), l.name))
                .collect()
        };
        assert_eq!(names(&BTreeSet::new()), ["src", "a.md"]);
        let open: BTreeSet<String> = ["src".to_string()].into();
        assert_eq!(names(&open), ["src", " node_modules", " b.rs", "a.md"]);
        assert!(shown(&all, &open)[1].quiet && !shown(&all, &open)[2].quiet);
    }

    #[test]
    fn a_search_puts_names_before_folders() {
        let files: Vec<(String, u64)> = ["app/x.js", "src/app.js", "src/myapp.js"]
            .iter()
            .map(|p| ((*p).to_string(), 1))
            .collect();
        let hits = found(&files, "app", 9);
        let paths: Vec<&str> = hits.iter().map(|h| h.path.as_str()).collect();
        assert_eq!(paths, ["src/app.js", "src/myapp.js", "app/x.js"]);
        assert_eq!(hits[0].under, "src");
    }
}
