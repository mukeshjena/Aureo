//! The one folder the agent may touch. Every path is relative and checked before use.

use std::path::{Path, PathBuf};

use crate::platform;

/// Largest file the agent reads.
const MAX_FILE: u64 = 1024 * 1024;
/// Largest picture placed in a preview.
const MAX_PICTURE: u64 = 3 * 1024 * 1024;
/// Folders that are never listed or searched.
const SKIPPED: [&str; 11] = [
    ".git",
    "node_modules",
    "target",
    "build",
    "dist",
    ".gradle",
    "__pycache__",
    ".venv",
    "venv",
    ".next",
    ".cache",
];

/// One item of a folder.
#[derive(Debug, Clone, PartialEq)]
pub struct FileEntry {
    pub name: String,
    pub dir: bool,
    pub size: u64,
}

/// A granted folder: a plain directory (desktop) or an Android document tree.
#[derive(Debug, Clone)]
pub enum Workspace {
    Dir(PathBuf),
    /// Tree address and the sub-folder inside it (may be empty).
    Tree {
        uri: String,
        prefix: String,
    },
}

/// Normalises a model-given path, refusing anything that could leave the folder.
pub fn clean_path(path: &str) -> Result<String, String> {
    let p = path.trim().replace('\\', "/");
    if p.starts_with('/') || p.contains(':') {
        return Err(format!("{path}: use a path relative to the project folder"));
    }
    let mut parts = Vec::new();
    for part in p.split('/') {
        match part {
            "" | "." => {}
            ".." => return Err(format!("{path}: '..' is not allowed")),
            s if s.chars().any(char::is_control) => {
                return Err("the path has control characters".into())
            }
            s => parts.push(s),
        }
    }
    Ok(parts.join("/"))
}

/// Whether `text` fits `pattern`; without a `*` it only has to contain it.
fn matches(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return text.contains(pattern);
    }
    let last = parts.len() - 1;
    let mut rest = text;
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            match rest.strip_prefix(part) {
                Some(r) => rest = r,
                None => return false,
            }
        } else if i == last {
            return rest.ends_with(part);
        } else {
            match rest.find(part) {
                Some(at) => rest = &rest[at + part.len()..],
                None => return false,
            }
        }
    }
    true
}

fn file_path(path: &str) -> Result<String, String> {
    match clean_path(path)? {
        p if p.is_empty() => Err("a file path is needed".into()),
        p => Ok(p),
    }
}

/// Why a file could not be changed. Models try many ways around a refusal of Android, and none works.
fn refused(path: &str, e: &std::io::Error) -> String {
    let android = cfg!(target_os = "android") && matches!(e.raw_os_error(), Some(1 | 13));
    match android {
        true => format!(
            "{path}: {e}. {}",
            crate::config::care_strings::NO_FILES_ACCESS
        ),
        false => format!("{path}: {e}"),
    }
}

impl Workspace {
    /// Opens a stored root: `content://…#sub/folder` on Android, a directory path elsewhere.
    pub fn open(root: &str) -> Self {
        if root.starts_with("content://") {
            let (uri, prefix) = root.split_once('#').unwrap_or((root, ""));
            Self::Tree {
                uri: uri.to_string(),
                prefix: prefix.to_string(),
            }
        } else {
            Self::Dir(PathBuf::from(root))
        }
    }

    /// Resolves a checked path inside a directory, refusing links that lead outside.
    fn inside(root: &Path, rel: &str) -> Result<PathBuf, String> {
        let base = root.canonicalize().map_err(|_| {
            "The project folder is missing. It may have been moved, renamed or deleted.".to_string()
        })?;
        let full = base.join(rel);
        let mut probe = full.as_path();
        while !probe.exists() {
            match probe.parent() {
                Some(p) => probe = p,
                None => break,
            }
        }
        let real = probe.canonicalize().map_err(|e| e.to_string())?;
        if !real.starts_with(&base) {
            return Err(format!("{rel}: leads outside the project folder"));
        }
        Ok(full)
    }

    fn tree(&self, op: &str, rel: &str, data: &str) -> Result<String, String> {
        let Self::Tree { uri, prefix } = self else {
            return Err("not a document tree".into());
        };
        let path = match (prefix.is_empty(), rel.is_empty()) {
            (true, _) => rel.to_string(),
            (false, true) => prefix.clone(),
            (false, false) => format!("{prefix}/{rel}"),
        };
        platform::tree_fs(uri, op, &path, data)
    }

    /// Contents of a folder, folders first.
    pub fn list(&self, dir: &str) -> Result<Vec<FileEntry>, String> {
        let rel = clean_path(dir)?;
        let mut out: Vec<FileEntry> = match self {
            Self::Dir(root) => {
                let read = std::fs::read_dir(Self::inside(root, &rel)?)
                    .map_err(|e| format!("{dir}: {e}"))?;
                read.flatten()
                    .filter_map(|e| {
                        let m = e.metadata().ok()?;
                        Some(FileEntry {
                            name: e.file_name().to_string_lossy().into_owned(),
                            dir: m.is_dir(),
                            size: m.len(),
                        })
                    })
                    .collect()
            }
            Self::Tree { .. } => self
                .tree("list", &rel, "")?
                .lines()
                .filter_map(|l| {
                    let mut f = l.splitn(3, '\t');
                    let dir = f.next()? == "d";
                    let size = f.next()?.parse().unwrap_or(0);
                    Some(FileEntry {
                        name: f.next()?.to_string(),
                        dir,
                        size,
                    })
                })
                .collect(),
        };
        out.sort_by(|a, b| {
            b.dir
                .cmp(&a.dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(out)
    }

    /// Text of a file.
    pub fn read(&self, path: &str) -> Result<String, String> {
        let rel = file_path(path)?;
        let text = match self {
            Self::Dir(root) => {
                let full = Self::inside(root, &rel)?;
                let meta = std::fs::metadata(&full).map_err(|_| format!("{path}: no such file"))?;
                if meta.len() > MAX_FILE {
                    return Err(format!("{path}: larger than 1 MB"));
                }
                std::fs::read_to_string(full).map_err(|_| format!("{path}: not a text file"))?
            }
            Self::Tree { .. } => self.tree("read", &rel, "")?,
        };
        if text.contains('\0') {
            return Err(format!("{path}: not a text file"));
        }
        Ok(text)
    }

    /// Raw content of a small file, for pictures in a preview.
    pub fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        let rel = file_path(path)?;
        match self {
            Self::Dir(root) => {
                let full = Self::inside(root, &rel)?;
                let meta = std::fs::metadata(&full).map_err(|_| format!("{path}: no such file"))?;
                if meta.len() > MAX_PICTURE {
                    return Err(format!("{path}: larger than 3 MB"));
                }
                std::fs::read(full).map_err(|e| refused(path, &e))
            }
            Self::Tree { .. } => self.read(path).map(String::into_bytes),
        }
    }

    /// True when there is a file at `path`.
    pub fn has_file(&self, path: &str) -> bool {
        match self {
            Self::Dir(root) => file_path(path)
                .and_then(|rel| Self::inside(root, &rel))
                .is_ok_and(|full| full.is_file()),
            Self::Tree { .. } => self.read(path).is_ok(),
        }
    }

    /// Renames or moves a text file, never over another one.
    pub fn rename(&self, path: &str, to: &str) -> Result<(), String> {
        if self.has_file(to) {
            return Err(format!("{to}: already exists"));
        }
        match self {
            Self::Dir(root) => {
                let from = Self::inside(root, &file_path(path)?)?;
                let full = Self::inside(root, &file_path(to)?)?;
                if let Some(parent) = full.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("{to}: {e}"))?;
                }
                std::fs::rename(from, full).map_err(|e| refused(path, &e))
            }
            Self::Tree { .. } => {
                let text = self.read(path)?;
                self.write(to, &text)?;
                self.delete(path)
            }
        }
    }

    /// Creates or replaces a file, making its folders.
    pub fn write(&self, path: &str, content: &str) -> Result<(), String> {
        let rel = file_path(path)?;
        match self {
            Self::Dir(root) => {
                let full = Self::inside(root, &rel)?;
                if let Some(parent) = full.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| refused(path, &e))?;
                }
                std::fs::write(full, content).map_err(|e| refused(path, &e))
            }
            Self::Tree { .. } => self.tree("write", &rel, content).map(drop),
        }
    }

    /// The same for a file that is not text. Only folders of this device take one.
    pub fn write_bytes(&self, path: &str, body: &[u8]) -> Result<(), String> {
        let Self::Dir(root) = self else {
            return Err(format!("{path}: pictures cannot be saved in this folder"));
        };
        let full = Self::inside(root, &file_path(path)?)?;
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).map_err(|e| refused(path, &e))?;
        }
        std::fs::write(full, body).map_err(|e| refused(path, &e))
    }

    pub fn mkdir(&self, path: &str) -> Result<(), String> {
        let rel = file_path(path)?;
        match self {
            Self::Dir(root) => {
                std::fs::create_dir_all(Self::inside(root, &rel)?).map_err(|e| refused(path, &e))
            }
            Self::Tree { .. } => self.tree("mkdir", &rel, "").map(drop),
        }
    }

    /// Deletes a file or an empty folder; never a folder with content.
    pub fn delete(&self, path: &str) -> Result<(), String> {
        let rel = file_path(path)?;
        match self {
            Self::Dir(root) => {
                let full = Self::inside(root, &rel)?;
                let removed = if full.is_dir() {
                    std::fs::remove_dir(&full)
                } else {
                    std::fs::remove_file(&full)
                };
                removed.map_err(|e| refused(path, &e))
            }
            Self::Tree { .. } => self.tree("delete", &rel, "").map(drop),
        }
    }

    /// Every file path under the root, up to `max`.
    pub fn files(&self, max: usize) -> Result<Vec<(String, u64)>, String> {
        let mut out = Vec::new();
        let mut queue = vec![String::new()];
        let mut seen = 0;
        while let Some(dir) = queue.pop() {
            seen += 1;
            if out.len() >= max || seen > max {
                break;
            }
            for e in self.list(&dir)? {
                let path = if dir.is_empty() {
                    e.name.clone()
                } else {
                    format!("{dir}/{}", e.name)
                };
                if !e.dir {
                    out.push((path, e.size));
                } else if !SKIPPED.contains(&e.name.as_str()) {
                    queue.push(path);
                }
            }
        }
        out.sort();
        out.truncate(max);
        Ok(out)
    }

    /// Files whose path matches `pattern`, where `*` stands for anything.
    pub fn find(&self, pattern: &str, max: usize) -> Result<String, String> {
        let want = pattern.trim().trim_start_matches("./").to_lowercase();
        if want.is_empty() {
            return Err("the pattern is empty".into());
        }
        let hits: Vec<String> = self
            .files(2000)?
            .into_iter()
            .map(|(p, _)| p)
            .filter(|p| {
                let p = p.to_lowercase();
                let name = p.rsplit('/').next().unwrap_or(&p);
                matches(&want, &p) || matches(&want, name)
            })
            .take(max)
            .collect();
        Ok(if hits.is_empty() {
            "no matches".into()
        } else {
            hits.join("\n")
        })
    }

    /// Lines containing `query`, or one of the words between `|`, ignoring case, as
    /// `path:line: text`. `below` limits it to a folder or file; `around` adds the lines about
    /// each match.
    pub fn search(
        &self,
        query: &str,
        below: &str,
        around: usize,
        max: usize,
    ) -> Result<String, String> {
        let below = clean_path(below)?;
        let folder = format!("{below}/");
        let mut files = self.files(2000)?;
        files.retain(|(path, size)| {
            *size <= MAX_FILE && (below.is_empty() || *path == below || path.starts_with(&folder))
        });
        let texts = files.into_iter().filter_map(|(path, _)| {
            let text = self.read(&path).ok()?;
            Some((path, text))
        });
        hunt(query, around, max, texts)
    }
}

/// The search itself, in texts that each have a name.
pub fn hunt(
    query: &str,
    around: usize,
    max: usize,
    texts: impl Iterator<Item = (String, String)>,
) -> Result<String, String> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split('|').filter(|w| !w.trim().is_empty()).collect();
    if words.is_empty() {
        return Err("the search query is empty".into());
    }
    let (mut hits, mut found, around) = (Vec::new(), 0, around.min(10));
    'files: for (path, text) in texts {
        let lines: Vec<&str> = text.lines().collect();
        let mut shown = 0;
        for (n, line) in lines.iter().enumerate() {
            let low = line.to_lowercase();
            if !(low.contains(&query) || words.iter().any(|w| low.contains(w))) {
                continue;
            }
            let from = n.saturating_sub(around).max(shown);
            if around > 0 && !hits.is_empty() && (shown == 0 || from > shown) {
                hits.push("--".into());
            }
            shown = (n + around + 1).min(lines.len());
            for (i, l) in lines.iter().enumerate().take(shown).skip(from.min(n)) {
                let part: String = l.trim_end().chars().take(200).collect();
                let mark = if i == n { ':' } else { '-' };
                let part = if around == 0 {
                    part.trim_start()
                } else {
                    &part
                };
                hits.push(format!("{path}:{}{mark} {part}", i + 1));
            }
            found += 1;
            if found >= max {
                hits.push(format!(
                    "[only the first {max} matches; search more exactly]"
                ));
                break 'files;
            }
        }
    }
    Ok(if hits.is_empty() {
        "no matches".into()
    } else {
        hits.join("\n")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> (PathBuf, Workspace) {
        let dir = std::env::temp_dir().join(format!("aureo-ws-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let ws = Workspace::open(&dir.to_string_lossy());
        (dir, ws)
    }

    #[test]
    fn paths_cannot_leave_the_folder() {
        for bad in ["../x", "a/../../x", "/etc/passwd", "C:/x", "a\\..\\..\\x"] {
            assert!(clean_path(bad).is_err(), "{bad}");
        }
        assert_eq!(clean_path("./a//b.txt").as_deref(), Ok("a/b.txt"));
        let (dir, ws) = temp();
        assert!(ws.write("../escape.txt", "x").is_err());
        assert!(ws.delete("").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn writes_lists_searches_and_moves() {
        let (dir, ws) = temp();
        ws.write(
            "web/index.html",
            "<link rel=\"stylesheet\" href=\"s.css\"><script src=\"./a.js\"></script>",
        )
        .expect("html");
        ws.write("web/s.css", "body{color:red}").expect("css");
        ws.write("web/a.js", "let Needle = 1;").expect("js");
        ws.write("node_modules/x.js", "needle").expect("skip");
        assert_eq!(ws.files(100).expect("files").len(), 3);
        assert_eq!(
            ws.search("needle", "", 0, 10).expect("s"),
            "web/a.js:1: let Needle = 1;"
        );
        assert_eq!(ws.find("*.css", 9).expect("f"), "web/s.css");
        assert_eq!(ws.find("web/*.js", 9).expect("f"), "web/a.js");
        assert_eq!(ws.find("index", 9).expect("f"), "web/index.html");
        assert_eq!(ws.find("*.py", 9).expect("f"), "no matches");
        ws.rename("web/s.css", "web/css/s.css").expect("move");
        assert!(ws.has_file("web/css/s.css") && !ws.has_file("web/s.css"));
        assert!(ws.rename("web/a.js", "web/index.html").is_err());
        assert!(ws.rename("web/a.js", "../a.js").is_err());
        assert!(ws.delete("web").is_err(), "a folder with files stays");
        ws.delete("web/a.js").expect("delete");
        std::fs::remove_dir_all(dir).ok();
    }
}
