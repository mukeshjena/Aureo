//! The files that hold everything commands print: one for each command, in a folder of the app
//! for each conversation. They are outside the project, so source control never sees them, and
//! inside the phone's Linux, so commands can read them too.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::storage::repos::code::Place;

/// Below the folder of the app, or of the phone's Linux.
#[cfg(target_os = "android")]
const BELOW: &str = "var/aureo";
#[cfg(not(target_os = "android"))]
const BELOW: &str = "output";
/// How long a file is kept, and how much all of them together may take.
const KEPT_FOR: Duration = Duration::from_secs(7 * 86_400);
const ROOM: u64 = 200 * 1024 * 1024;
/// Letters of a name. The first is always the same, so a name is known when it is seen.
const LETTERS: usize = 9;
const FIRST: char = 'b';
/// Letters of the project's id in the name of a folder.
const OF_ID: usize = 8;

/// The folder that is trusted to be where it seems to be.
fn anchor() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        crate::terminal::machine::phone::place().map(|p| p.root.clone())
    }
    #[cfg(not(target_os = "android"))]
    {
        use std::sync::LazyLock;
        static DIR: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
            if cfg!(test) {
                let dir = std::env::temp_dir().join(format!("aureo-jobs-{}", std::process::id()));
                std::fs::create_dir_all(&dir).ok()?;
                return Some(dir);
            }
            crate::platform::current().data_dir().ok()
        });
        DIR.clone()
    }
}

fn root() -> Option<PathBuf> {
    Some(anchor()?.join(BELOW))
}

fn project_key(project: &str) -> String {
    let id = project.chars().filter(char::is_ascii_alphanumeric);
    id.take(OF_ID).collect::<String>().to_lowercase()
}

fn key(at: &Place) -> String {
    format!("{}-{}", project_key(&at.project), at.session)
}

/// Where the output of a conversation's commands is kept.
pub fn folder(at: &Place) -> Option<PathBuf> {
    Some(root()?.join(key(at)))
}

/// The path as commands see it, which is the one the model is told.
pub fn shown(path: &Path) -> String {
    #[cfg(target_os = "android")]
    if let Some(place) = crate::terminal::machine::phone::place() {
        let inside = crate::terminal::machine::phone::inside(place, path);
        return inside.to_string_lossy().into_owned();
    }
    path.to_string_lossy().into_owned()
}

/// A name nobody has thought of before.
fn fresh_name() -> String {
    const FROM: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let bytes = uuid::Uuid::new_v4().into_bytes();
    let rest = bytes.iter().take(LETTERS - 1);
    let rest = rest.map(|b| char::from(FROM[usize::from(*b) % FROM.len()]));
    std::iter::once(FIRST).chain(rest).collect()
}

/// Whether `name` can be one of ours.
pub fn is_name(name: &str) -> bool {
    let ours = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    name.len() == LETTERS && name.starts_with(FIRST) && name.chars().all(ours)
}

/// Makes the file of a new command: its name, its path, and the file.
pub fn make(at: &Place) -> (String, PathBuf, Option<File>) {
    let dir = folder(at).unwrap_or_default();
    let ready = !dir.as_os_str().is_empty() && std::fs::create_dir_all(&dir).is_ok();
    loop {
        let name = fresh_name();
        let path = dir.join(format!("{name}.txt"));
        if !ready {
            return (name, path, None);
        }
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return (name, path, Some(file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return (name, path, None),
        }
    }
}

/// A path written one way, to compare it.
fn plain(path: &str) -> String {
    let path = path.trim().replace('\\', "/");
    let path = path.trim_end_matches('/');
    if cfg!(windows) {
        path.to_lowercase()
    } else {
        path.to_string()
    }
}

/// The folder and the file name of a path below the folder of all output; `None` when it is
/// somewhere else.
fn parts(path: &str) -> Option<(String, String)> {
    let home = plain(&shown(&root()?));
    let path = plain(path);
    let below = path.strip_prefix(&home)?.strip_prefix('/')?;
    let (dir, file) = below.split_once('/').unwrap_or((below, ""));
    Some((dir.to_string(), file.to_string()))
}

/// The file itself, unless something led away from where it belongs: commands could put a link
/// in its place.
fn real(dir: &str, file: &str) -> Result<PathBuf, String> {
    let gone = || format!("{file}: no such output. Old output is deleted after a few days");
    let name = file.strip_suffix(".txt").unwrap_or_default();
    if !is_name(name) || dir.is_empty() || dir.contains(['/', '.']) {
        return Err(format!("{file}: not the output of a command"));
    }
    let base = anchor().and_then(|a| a.canonicalize().ok());
    let want = base.ok_or_else(gone)?.join(BELOW).join(dir).join(file);
    let found = want.canonicalize().map_err(|_| gone())?;
    if found != want || !found.is_file() {
        return Err(format!("{file}: leads somewhere else"));
    }
    Ok(found)
}

/// The output files a conversation means with `path`: one of its own by path or by name, or its
/// whole folder. `None` when it is a path for the project, and an error for the output of
/// another conversation or anything else there.
pub fn find(at: &Place, path: &str) -> Option<Result<Vec<PathBuf>, String>> {
    let own = key(at);
    let Some((dir, file)) = parts(path) else {
        // Only a name, as it stands on the screen.
        let file = plain(path);
        let name = file.strip_suffix(".txt").unwrap_or(&file);
        if !is_name(name) {
            return None;
        }
        return real(&own, &format!("{name}.txt")).ok().map(|f| Ok(vec![f]));
    };
    if dir != own {
        let why = format!("{path}: only the output of this session's commands can be read");
        return Some(Err(why));
    }
    if !file.is_empty() {
        return Some(real(&dir, &file).map(|f| vec![f]));
    }
    let list = folder(at).and_then(|d| std::fs::read_dir(d).ok());
    let names = list.into_iter().flatten().flatten();
    let names = names.map(|e| e.file_name().to_string_lossy().into_owned());
    let mut all: Vec<PathBuf> = names.filter_map(|n| real(&dir, &n).ok()).collect();
    all.sort();
    Some(Ok(all))
}

/// Whether a path on the screen is the output of a command, of any conversation.
pub fn is_output(path: &str) -> bool {
    parts(path).is_some()
}

/// The file behind a path on the screen.
fn opened(path: &str) -> Result<PathBuf, String> {
    let (dir, file) = parts(path).ok_or_else(|| format!("{path}: not the output of a command"))?;
    real(&dir, &file)
}

/// Everything a command printed, for the screen.
pub fn whole(path: &str) -> Result<String, String> {
    text(&opened(path)?)
}

/// The last `bytes` of it, in whole lines.
pub fn tail(path: &str, bytes: u64) -> Option<String> {
    let mut file = File::open(opened(path).ok()?).ok()?;
    let from = file.metadata().ok()?.len().saturating_sub(bytes);
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut raw = Vec::new();
    file.read_to_end(&mut raw).ok()?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    match text.split_once('\n') {
        Some((_, rest)) if from > 0 => Some(rest.to_string()),
        _ => Some(text),
    }
}

pub fn text(file: &Path) -> Result<String, String> {
    let raw = std::fs::read(file).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

/// A command line without the way to this conversation's output, so looking into it counts as
/// staying in the project.
pub fn without_folder(line: &str, at: &Place) -> String {
    let Some(dir) = folder(at).map(|d| shown(&d)) else {
        return line.to_string();
    };
    line.replace(&dir, ".")
        .replace(&dir.replace('\\', "/"), ".")
}

/// One file as the cleaning sees it: path, age, size.
type Aged = (PathBuf, Duration, u64);

/// Of all files, those that are too old, and the oldest while they take too much room. `busy`
/// ones are still written.
fn outdated(mut all: Vec<Aged>, busy: &[PathBuf], room: u64) -> Vec<PathBuf> {
    all.sort_by_key(|(_, age, _)| *age);
    let mut taken = 0u64;
    let mut out = Vec::new();
    for (path, age, size) in all {
        taken = taken.saturating_add(size);
        if (age > KEPT_FOR || taken > room) && !busy.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// Deletes what is no longer worth its place.
pub fn tidy(busy: &[PathBuf]) {
    let Some(root) = root() else { return };
    let now = SystemTime::now();
    let folders: Vec<PathBuf> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    let files = folders
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten();
    let all = files.filter_map(|e| {
        let m = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
        let age = m.modified().ok().and_then(|t| now.duration_since(t).ok());
        Some((e.path(), age.unwrap_or_default(), m.len()))
    });
    for path in outdated(all.collect(), busy, ROOM) {
        let _ = std::fs::remove_file(path);
    }
    // Only empty folders can be removed this way. One that was made just now may be about to
    // get its first file.
    for dir in folders {
        let new = dir.metadata().and_then(|m| m.modified()).ok();
        let new = new.and_then(|t| now.duration_since(t).ok());
        if new.is_some_and(|age| age > Duration::from_secs(60)) {
            let _ = std::fs::remove_dir(dir);
        }
    }
}

/// Deletes all output of a conversation.
pub fn remove(at: &Place) {
    if let Some(dir) = folder(at) {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Deletes all output of a project's conversations, or of every project.
pub fn remove_of(project: Option<&str>) {
    let begins = project.map(|p| format!("{}-", project_key(p)));
    let list = root().and_then(|r| std::fs::read_dir(r).ok());
    for e in list.into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if begins.as_ref().is_none_or(|b| name.starts_with(b)) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Place {
        Place::new(&uuid::Uuid::new_v4().to_string(), 3)
    }

    fn made(at: &Place, text: &str) -> (String, PathBuf) {
        let (name, path, file) = make(at);
        assert!(file.is_some() && is_name(&name), "{name}");
        std::fs::write(&path, text).expect("write");
        (name, path)
    }

    #[test]
    fn every_command_gets_a_file_of_its_own() {
        let at = place();
        let (a, first) = made(&at, "1");
        let (b, second) = made(&at, "2");
        assert!(a != b && first != second && a.starts_with('b'));
        assert!(first.ends_with(format!("{a}.txt")));
        assert!(!is_name("build") && !is_name("bAAAAAAAA") && !is_name("../bbbbbb"));
        assert_eq!(
            find(&at, &shown(&folder(&at).expect("folder"))).map(|f| f.map(|l| l.len())),
            Some(Ok(2))
        );
        remove(&at);
        assert!(!first.exists() && !second.exists());
    }

    #[test]
    fn only_the_output_of_the_same_session_can_be_read() {
        let (at, other) = (place(), place());
        let (name, path) = made(&at, "mine\n");
        let (_, foreign) = made(&other, "theirs\n");
        let own = shown(&path);
        for way in [
            own.clone(),
            own.replace('\\', "/"),
            format!("{name}.txt"),
            name.clone(),
        ] {
            let found = find(&at, &way).expect("an output").expect("allowed");
            assert_eq!(text(&found[0]).as_deref(), Ok("mine\n"), "{way}");
        }
        let dir = shown(&folder(&at).expect("folder"));
        let up = shown(&root().expect("root"));
        for bad in [
            shown(&foreign),
            format!("{dir}/../{}/x.txt", key(&other)),
            format!("{dir}/../../aureo.db"),
            format!("{dir}/sub/{name}.txt"),
            format!("{dir}/aureo.db"),
            format!("{up}/{name}.txt"),
        ] {
            assert!(find(&at, &bad).expect("inside").is_err(), "{bad}");
        }
        // Everything else is a path of the project, where such paths are refused as before.
        for path in [
            "src/app.js",
            "/etc/passwd",
            "bundle.js",
            "bzzzzzzzz.txt",
            "..",
        ] {
            assert!(find(&at, path).is_none(), "{path}");
        }
        assert!(!is_output("/etc/passwd") && is_output(&own));
        assert_eq!(whole(&own).as_deref(), Ok("mine\n"));
        remove(&at);
        remove(&other);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_place_of_an_output_is_refused() {
        let at = place();
        let (name, path) = made(&at, "x");
        std::fs::remove_file(&path).expect("remove");
        std::os::unix::fs::symlink("/etc/passwd", &path).expect("link");
        assert!(find(&at, &shown(&path)).expect("inside").is_err());
        assert!(find(&at, &name).is_none());
        remove(&at);
    }

    #[test]
    fn old_and_large_output_is_cleaned_up() {
        let day = Duration::from_secs(86_400);
        let file = |name: &str, days: u32, size: u64| (PathBuf::from(name), day * days, size);
        let all = vec![
            file("old", 9, 1),
            file("new", 0, 60),
            file("big", 1, 50),
            file("running", 8, 1),
            file("middle", 2, 1),
        ];
        let busy = [PathBuf::from("running")];
        let gone = outdated(all.clone(), &busy, 1000);
        assert_eq!(gone, [PathBuf::from("old")]);
        let gone = outdated(all, &busy, 100);
        assert_eq!(gone, ["big", "middle", "old"].map(PathBuf::from));
    }

    #[test]
    fn the_end_of_a_file_comes_in_whole_lines() {
        let at = place();
        let (_, path) = made(&at, "one\ntwo\nthree\n");
        assert_eq!(tail(&shown(&path), 8).as_deref(), Some("three\n"));
        assert_eq!(
            tail(&shown(&path), 800).as_deref(),
            Some("one\ntwo\nthree\n")
        );
        let line = without_folder(&format!("tail {}", shown(&path)), &at);
        assert!(
            line.starts_with("tail .") && !line.contains("jobs-"),
            "{line}"
        );
        remove(&at);
    }
}
