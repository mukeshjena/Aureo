//! What builds leave behind in the phone's Linux: copies of projects in shared storage with their
//! packages, and what installers fetched. All of it comes back by itself when it is needed.

use std::path::{Path, PathBuf};

const SHARED: &str = "/storage/emulated/0";
/// Below the Linux: fetched files that nothing but speed depends on.
const FETCHED: [&str; 8] = [
    "root/.npm/_cacache",
    "root/.npm/_npx",
    "root/.cache",
    "root/.gradle/caches/build-cache-1",
    "root/.gradle/daemon",
    "root/.nuget/packages",
    "var/cache/apt/archives",
    "tmp",
];

fn system() -> Option<PathBuf> {
    let home = super::machine::home();
    home.parent().map(Path::to_path_buf)
}

/// The copy of a project in shared storage. It has to lie below the folder of copies for certain,
/// because it is deleted.
fn copy_of(system: &Path, project: &str) -> Option<PathBuf> {
    let rest = project.strip_prefix(SHARED)?.trim_matches('/');
    let odd = rest.is_empty()
        || rest
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..");
    (!odd).then(|| system.join("root/.work").join(rest))
}

fn weigh(dir: &Path) -> u64 {
    let Ok(list) = std::fs::read_dir(dir) else {
        return 0;
    };
    list.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => weigh(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Deletes the copy of a project that was taken off the list.
pub fn drop_of(project: &str) {
    let Some(dir) = system().and_then(|s| copy_of(&s, project)) else {
        return;
    };
    if cfg!(target_os = "android") {
        std::thread::spawn(move || std::fs::remove_dir_all(dir));
    }
}

fn all(system: &Path) -> Vec<PathBuf> {
    let fetched = FETCHED.iter().map(|f| system.join(f));
    fetched.chain([system.join("root/.work")]).collect()
}

/// Bytes that can be freed. Slow.
pub fn size() -> u64 {
    match system().filter(|_| cfg!(target_os = "android")) {
        Some(s) => all(&s).iter().map(|d| weigh(d)).sum(),
        None => 0,
    }
}

/// Empties all of it. Not while something runs, which may need it.
pub fn clear() -> bool {
    let busy = super::session::rows().iter().any(|r| r.alive);
    let Some(s) = system().filter(|_| cfg!(target_os = "android") && !busy) else {
        return false;
    };
    empty(&all(&s));
    true
}

fn empty(dirs: &[PathBuf]) {
    for e in dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
    {
        let _ = match e.file_type() {
            Ok(t) if t.is_dir() => std::fs::remove_dir_all(e.path()),
            _ => std::fs::remove_file(e.path()),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_copy_is_ever_meant() {
        let s = Path::new("/l");
        let of = |p: &str| copy_of(s, p).map(|p| p.to_string_lossy().replace('\\', "/"));
        assert_eq!(
            of("/storage/emulated/0/Documents/My App").as_deref(),
            Some("/l/root/.work/Documents/My App")
        );
        for p in [
            "/storage/emulated/0",
            "/storage/emulated/0/",
            "/storage/emulated/0/../../etc",
            "/root/projects/a",
            "",
        ] {
            assert_eq!(of(p), None, "{p}");
        }
    }

    #[test]
    fn folders_are_emptied_and_stay() {
        let dir = std::env::temp_dir().join(format!("aureo-copies-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("a/b")).expect("dir");
        std::fs::write(dir.join("a/b/x"), [0; 10]).expect("file");
        assert_eq!(weigh(&dir), 10);
        empty(&[dir.clone(), dir.join("none")]);
        assert!(dir.is_dir() && weigh(&dir) == 0);
        std::fs::remove_dir_all(dir).ok();
    }
}
