//! Where made files are: finding new ones after a command, and opening only what lies inside
//! the folder a conversation works in.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use super::kinds;

/// Folders with files of tools, not of the person.
const SKIPPED: [&str; 11] = [
    "node_modules",
    "target",
    "venv",
    "env",
    "__pycache__",
    "site-packages",
    "vendor",
    "Pods",
    "coverage",
    "bower_components",
    "$RECYCLE.BIN",
];
/// How deep and how far the search goes, so a large folder never holds up a reply.
const DEEPEST: usize = 6;
const MOST_ENTRIES: usize = 20_000;

/// The files with a card in a folder, by their path in it: size and time of change.
pub type Seen = HashMap<String, (u64, Option<SystemTime>)>;

pub fn look(root: &Path) -> Seen {
    let mut out = Seen::new();
    let mut left = MOST_ENTRIES;
    let mut open = vec![(root.to_path_buf(), String::new(), 0)];
    while let Some((dir, before, depth)) = open.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if left == 0 {
                return out;
            }
            left -= 1;
            let name = entry.file_name().to_string_lossy().into_owned();
            // Links are not followed: they may lead out of the folder.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if name.starts_with('.') || kind.is_symlink() {
                continue;
            }
            let path = format!("{before}{name}");
            if kind.is_dir() {
                if depth < DEEPEST && !SKIPPED.contains(&name.as_str()) {
                    open.push((entry.path(), format!("{path}/"), depth + 1));
                }
            } else if kinds::of(&name).is_some() {
                if let Ok(m) = entry.metadata() {
                    out.insert(path, (m.len(), m.modified().ok()));
                }
            }
        }
    }
    out
}

/// Files that are new or changed since `before`, by name, without empty ones.
pub fn fresh(before: &Seen, now: &Seen) -> Vec<String> {
    let mut out: Vec<String> = now
        .iter()
        .filter(|(path, state)| state.0 > 0 && before.get(*path) != Some(state))
        .map(|(path, _)| path.clone())
        .collect();
    out.sort();
    out
}

/// Brings results a command left in the system's folder for temporary files, where nobody can
/// open them, into the folder of the work. Returns their names.
pub fn rescue(temp: &Path, before: &Seen, root: &Path) -> Vec<String> {
    /// More than that is a step of some tool, not a result.
    const MOST: usize = 5;
    let mut found = fresh(before, &look(temp));
    found.retain(|p| kinds::of(p).is_some_and(|k| k.wanted));
    if found.len() > MOST {
        return Vec::new();
    }
    let bring = |path: &String| bring(&temp.join(path), root);
    found.iter().filter_map(bring).collect()
}

/// Copies a file into `root` and returns its name there. Another file with that name stays:
/// the copy gets a number then.
fn bring(from: &Path, root: &Path) -> Option<String> {
    let (stem, end) = (from.file_stem()?.to_str()?, from.extension()?.to_str()?);
    let new = std::fs::read(from).ok()?;
    for n in 1..100 {
        let name = match n {
            1 => format!("{stem}.{end}"),
            _ => format!("{stem}-{n}.{end}"),
        };
        let to = root.join(&name);
        if !to.exists() {
            return std::fs::write(&to, &new).is_ok().then_some(name);
        }
        if std::fs::read(&to).is_ok_and(|old| old == new) {
            return Some(name);
        }
    }
    None
}

/// A path the model handed over. One in the system's folder for temporary files is brought
/// into the folder of the work first, any other is left as it is.
pub fn carried(temp: Option<&Path>, root: &Path, path: &str) -> String {
    let rest = path.trim().strip_prefix("/tmp/");
    let from = temp.zip(rest).and_then(|(t, rest)| locate(t, rest));
    from.and_then(|f| bring(&f, root))
        .unwrap_or_else(|| path.to_string())
}

/// The path of a file inside `root`, as it is kept in a reply. A model may write it with the
/// folder in front, or by the phone's other name for the same storage. Nothing for files
/// outside, for folders and for files that are not there.
pub fn inside(root: &Path, path: &str) -> Option<String> {
    let path = path.trim().trim_matches(['"', '\'', '`']);
    let path = path.strip_prefix("file://").unwrap_or(path);
    let storage = "/storage/emulated/0/";
    let path = match path.strip_prefix("/sdcard/") {
        Some(rest) => format!("{storage}{rest}"),
        None => path.to_string(),
    };
    let full = locate(root, &path)?;
    let real = root.canonicalize().ok()?;
    let rest = full.strip_prefix(&real).ok()?;
    let parts: Vec<String> = rest
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// The file on the device, only when it has a card and really lies in `root`, links followed.
pub fn locate(root: &Path, path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    if path.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    let full = root.join(path).canonicalize().ok()?;
    let real = root.canonicalize().ok()?;
    let ok = full.starts_with(&real) && full.is_file();
    let name = full.file_name()?.to_string_lossy().into_owned();
    (ok && kinds::of(&name).is_some()).then_some(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_in_the_temporary_folder_is_brought_over() {
        let f = Folder::new();
        f.put("tmp/old.pdf", "old");
        let before = look(&f.0.join("tmp"));
        f.put("tmp/gym.xlsx", "new");
        f.put("tmp/gym.py", "code");
        f.put("tmp/notes.txt", "a step");
        let (temp, work) = (f.0.join("tmp"), f.0.join("work"));
        assert_eq!(rescue(&temp, &before, &work), ["gym.xlsx"]);
        assert!(work.join("gym.xlsx").is_file() && !work.join("old.pdf").exists());
        // The same again needs no second copy, and what is there already is not replaced.
        assert_eq!(rescue(&temp, &before, &work), ["gym.xlsx"]);
        f.put("work/gym.xlsx", "mine");
        assert_eq!(rescue(&temp, &before, &work), ["gym-2.xlsx"]);
        let read = |name: &str| std::fs::read_to_string(work.join(name)).expect("read");
        assert_eq!(
            (read("gym.xlsx"), read("gym-2.xlsx")),
            ("mine".into(), "new".into())
        );
        // One that was handed over by its path there.
        f.put("tmp/out/plan.pdf", "plan");
        let carry = |path: &str| carried(Some(&temp), &work, path);
        assert_eq!(carry("/tmp/out/plan.pdf"), "plan.pdf");
        assert_eq!(carry("/tmp/none.pdf"), "/tmp/none.pdf");
        assert_eq!(carry("/tmp/../work/gym.xlsx"), "/tmp/../work/gym.xlsx");
        assert_eq!(carry("cv.pdf"), "cv.pdf");
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("aureo-made-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(dir.join("work/node_modules/x")).expect("dir");
            Self(dir)
        }

        fn put(&self, name: &str, text: &str) {
            let file = self.0.join(name);
            std::fs::create_dir_all(file.parent().expect("parent")).expect("dir");
            std::fs::write(file, text).expect("write");
        }

        fn work(&self) -> PathBuf {
            self.0.join("work")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn new_and_changed_files_are_found() {
        let f = Folder::new();
        f.put("work/old.pdf", "a");
        f.put("work/same.png", "a");
        let before = look(&f.work());
        assert_eq!(before.len(), 2);
        f.put("work/old.pdf", "longer");
        f.put("work/cv/cv.pdf", "b");
        f.put("work/empty.pdf", "");
        f.put("work/main.rs", "b");
        f.put("work/node_modules/x/logo.png", "b");
        f.put("work/.cache/logo.png", "b");
        assert_eq!(fresh(&before, &look(&f.work())), ["cv/cv.pdf", "old.pdf"]);
    }

    #[test]
    fn only_files_in_the_folder_can_be_opened() {
        let f = Folder::new();
        f.put("work/cv/cv.pdf", "a");
        f.put("work/run.sh", "a");
        f.put("outside.pdf", "a");
        let root = f.work();
        assert_eq!(inside(&root, " `cv/cv.pdf` ").as_deref(), Some("cv/cv.pdf"));
        assert_eq!(inside(&root, "./cv/cv.pdf").as_deref(), Some("cv/cv.pdf"));
        let whole = root.join("cv/cv.pdf");
        let whole = whole.to_string_lossy();
        assert_eq!(inside(&root, &whole).as_deref(), Some("cv/cv.pdf"));
        for no in [
            "../outside.pdf",
            "cv/../../outside.pdf",
            "cv",
            "",
            "run.sh",
            "none.pdf",
        ] {
            assert_eq!(inside(&root, no), None, "{no}");
        }
        let out = f.0.join("outside.pdf");
        assert_eq!(locate(&root, &out.to_string_lossy()), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_does_not_lead_out() {
        let f = Folder::new();
        f.put("outside.pdf", "a");
        let link = f.work().join("in.pdf");
        std::os::unix::fs::symlink(f.0.join("outside.pdf"), link).expect("link");
        assert_eq!(locate(&f.work(), "in.pdf"), None);
        assert!(look(&f.work()).is_empty());
    }
}
