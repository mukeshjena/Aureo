//! The set-up itself, on the phone.

use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use futures_util::StreamExt;
use sha2::{Digest, Sha256};

use super::{files, plainly, whole, State, Step};
use crate::config::care_strings as text;
use crate::terminal::machine::phone::place;
use crate::terminal::{session, RUNTIME};

const FROM: &str = "https://cdimage.ubuntu.com/ubuntu-base/releases/24.04/release/";
/// File name and SHA-256 of the system for this processor.
#[cfg(target_arch = "aarch64")]
const SYSTEM: (&str, &str) = (
    "ubuntu-base-24.04.5-base-arm64.tar.gz",
    "a91d5a93010193712d346d761372b7c9db6dfcf093893161c64ca107f05914f2",
);
#[cfg(not(target_arch = "aarch64"))]
const SYSTEM: (&str, &str) = (
    "ubuntu-base-24.04.5-base-amd64.tar.gz",
    "e77b6f10c2590cef872b33ee9f635a0e3fd1f57fb074c0e52b5c7f56147a0c86",
);
/// Size of the unpacked system, for the progress bar.
const UNPACKED: f32 = 98_000_000.0;
/// What adding anything else takes. Everything more is up to the person.
const TOOLS: &str = "apt-get update && apt-get install ca-certificates curl";
/// Written when the system can be used, and when the tools are in.
const DONE: &str = ".aureo/ready";
const EQUIPPED: &str = ".aureo/tools";

static NOW: Mutex<Option<State>> = Mutex::new(None);
/// The system itself is there from an earlier try.
static ONLY_TOOLS: Mutex<bool> = Mutex::new(false);

fn set(state: Option<State>) {
    *NOW.lock().unwrap_or_else(PoisonError::into_inner) = state;
}

/// Shows how far `step` is; the whole never goes back.
fn busy(step: Step, part: f32, line: &str) {
    let mut now = NOW.lock().unwrap_or_else(PoisonError::into_inner);
    let (was, only) = match &*now {
        Some(State::Busy { done, .. }) => (
            *done,
            *ONLY_TOOLS.lock().unwrap_or_else(PoisonError::into_inner),
        ),
        _ => (
            0.0,
            *ONLY_TOOLS.lock().unwrap_or_else(PoisonError::into_inner),
        ),
    };
    *now = Some(State::Busy {
        step,
        done: whole(step, part, only).max(was),
        line: line.to_string(),
    });
}

fn marked(name: &str) -> bool {
    place().is_some_and(|p| p.root.join(name).is_file())
}

/// Commands can be run.
pub fn ready() -> bool {
    marked(DONE)
}

pub fn state() -> State {
    let now = NOW.lock().unwrap_or_else(PoisonError::into_inner).clone();
    match now {
        Some(s) => s,
        None if marked(EQUIPPED) => State::Ready,
        // The system is there but the tools did not arrive; starting again adds them.
        None => State::Missing,
    }
}

/// Brings a system set up by an earlier version of the app up to date, once per start.
pub fn refresh() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if ready() {
        ONCE.call_once(|| {
            if let Some(p) = place() {
                let _ = files::extras(&p.root);
                let _ = files::greet(&p.root);
            }
        });
    }
}

/// Bytes the phone's Linux takes, counted without following links.
pub fn size() -> Option<u64> {
    fn of(dir: &Path) -> u64 {
        let Ok(list) = std::fs::read_dir(dir) else {
            return 0;
        };
        list.flatten()
            .map(|e| match e.metadata() {
                Ok(m) if m.is_dir() => of(&e.path()),
                Ok(m) => m.len(),
                Err(_) => 0,
            })
            .sum()
    }
    place().map(|p| of(&p.root))
}

/// Deletes the phone's Linux with everything in it.
pub fn remove() {
    let Some(p) = place() else { return };
    for row in session::rows() {
        session::close(row.id);
    }
    set(Some(State::Removing));
    std::thread::spawn(move || {
        let gone = p.root.with_extension("old");
        let _ = std::fs::rename(&p.root, &gone);
        let _ = std::fs::remove_dir_all(gone);
        set(None);
    });
}

/// Where a copy of the system is kept, beside the app's other backups. It outlives the app.
const COPIES: &str = "/storage/emulated/0/Documents/Aureo-Backups";
const COPY: &str = "aureo-terminal.tar.gz";

/// The copy that is there, and its size.
pub fn saved() -> Option<(String, u64)> {
    let file = Path::new(COPIES).join(COPY);
    let size = file.metadata().ok()?.len();
    Some((file.to_string_lossy().into_owned(), size))
}

/// Copies the system with all that was added into one file, in the background.
pub fn save() {
    let Some(p) = place().filter(|_| ready()) else {
        return;
    };
    crate::platform::reply_running(
        text::SAVING_LINUX,
        &crate::state::session::Target::Terminal.to_string(),
    );
    std::thread::spawn(move || {
        let done = write_copy(&p.root);
        crate::platform::reply_stopped();
        crate::ui::toast(&match done {
            Ok(()) => text::SAVED_LINUX.to_string(),
            Err(e) => format!("{} {e}", text::NOT_SAVED_LINUX),
        });
    });
}

fn write_copy(root: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(COPIES)?;
    let (part, file) = (
        Path::new(COPIES).join("aureo-terminal.part"),
        Path::new(COPIES).join(COPY),
    );
    let into = std::io::BufWriter::new(std::fs::File::create(&part)?);
    if let Err(e) = files::pack(root, into, |_| {}) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    // The old copy goes only when the new one is whole.
    std::fs::rename(part, file)
}

/// Puts the copy in the place of the system that is there.
pub fn restore() {
    let (Some(p), Some((file, _))) = (place(), saved()) else {
        return;
    };
    if matches!(state(), State::Busy { .. } | State::Removing) {
        return;
    }
    for row in session::rows() {
        session::close(row.id);
    }
    set(None);
    busy(Step::Unpack, 0.0, "");
    std::thread::spawn(move || {
        let done = unpack(Path::new(&file), &p.root)
            .and_then(|()| std::fs::write(p.root.join(EQUIPPED), "").map_err(|e| e.to_string()));
        set(done.err().map(State::Failed));
    });
}

async fn fetch(to: &Path) -> Result<(), String> {
    let net = |e: reqwest::Error| {
        if e.is_connect() || e.is_timeout() || e.is_body() {
            "The download broke off. Check the internet connection and try again.".to_string()
        } else {
            format!("The download failed: {e}")
        }
    };
    let url = format!("{FROM}{}", SYSTEM.0);
    let answer = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .read_timeout(std::time::Duration::from_secs(40))
        .build()
        .map_err(net)?
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(net)?;
    let all = answer.content_length().unwrap_or(30_000_000).max(1);
    let mut file = std::fs::File::create(to).map_err(|e| e.to_string())?;
    let (mut have, mut sum) = (0u64, Sha256::new());
    let mut parts = answer.bytes_stream();
    while let Some(part) = parts.next().await {
        let part = part.map_err(net)?;
        sum.update(&part);
        file.write_all(&part).map_err(|e| e.to_string())?;
        have += part.len() as u64;
        let mb = |n: u64| n as f32 / 1_000_000.0;
        let line = format!("{:.0} of {:.0} MB", mb(have), mb(all));
        busy(Step::Fetch, have as f32 / all as f32, &line);
    }
    let sum: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if sum != SYSTEM.1 {
        let _ = std::fs::remove_file(to);
        return Err("The download arrived damaged. Try again.".into());
    }
    Ok(())
}

/// Group numbers of the app.
fn groups() -> Vec<u32> {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("Groups:"))
        .map(|l| {
            l.split_whitespace()
                .filter_map(|n| n.parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

fn unpack(packed: &Path, root: &Path) -> Result<(), String> {
    let part = root.with_extension("part");
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).map_err(|e| e.to_string())?;
    let from = std::fs::File::open(packed).map_err(|e| e.to_string())?;
    let mut shown = 0;
    files::unpack(std::io::BufReader::new(from), &part, |n| {
        if n - shown > 1_000_000 {
            shown = n;
            busy(Step::Unpack, n as f32 / UNPACKED, "");
        }
    })
    .map_err(|e| format!("Unpacking failed: {e}. Is there enough free space?"))?;
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    files::configure(&part, &groups(), cores).map_err(|e| e.to_string())?;
    std::fs::write(part.join(DONE), "").map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(root);
    std::fs::rename(&part, root).map_err(|e| e.to_string())
}

/// Installs the basic tools, showing each line of what goes on.
async fn equip(root: &Path) -> Result<(), String> {
    busy(Step::Tools, 0.0, "");
    let mut said = String::new();
    let run = session::quiet(&root.join("root"), TOOLS, None, None)?;
    let (mut news, mut end) = (run.news(), run.end());
    let mut steps = 0f32;
    while run.alive() {
        tokio::select! {
            _ = news.changed() => {
                let text = String::from_utf8_lossy(&run.newest(4000)).into_owned();
                let line = text.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
                // Each package is fetched, unpacked and set up; there are about thirty.
                if ["Get:", "Unpacking", "Setting up"].iter().any(|w| line.starts_with(w)) {
                    steps += 1.0;
                }
                if let Some(words) = text.lines().rev().find_map(plainly) {
                    said = words;
                }
                busy(Step::Tools, (steps / 90.0).min(0.97), &said);
            }
            _ = end.changed() => {}
        }
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    }
    if run.ended().flatten() != Some(0) {
        let text = String::from_utf8_lossy(&run.newest(2000)).into_owned();
        let why = text
            .lines()
            .rev()
            .find(|l| l.starts_with("E:"))
            .unwrap_or("Check the internet connection and try again.");
        return Err(format!("The tools could not be installed. {why}"));
    }
    std::fs::write(root.join(EQUIPPED), "").map_err(|e| e.to_string())
}

async fn work() -> Result<(), String> {
    let p = place().ok_or("This phone cannot run the terminal.")?;
    if !ready() {
        if let Some(dir) = p.root.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let packed = p.cache.join("linux.tar.gz");
        fetch(&packed).await?;
        busy(Step::Unpack, 0.0, "");
        let (from, root) = (packed.clone(), p.root.clone());
        let done = tokio::task::spawn_blocking(move || unpack(&from, &root)).await;
        let _ = std::fs::remove_file(packed);
        done.map_err(|e| e.to_string())??;
    }
    equip(&p.root).await
}

/// Sets everything up in the background; does nothing while that is already going on.
pub fn start() {
    if matches!(state(), State::Busy { .. } | State::Removing | State::Ready) {
        return;
    }
    let only = ready();
    *ONLY_TOOLS.lock().unwrap_or_else(PoisonError::into_inner) = only;
    set(None);
    busy(if only { Step::Tools } else { Step::Fetch }, 0.0, "");
    crate::platform::reply_running(
        crate::config::code_strings::SETTING_UP_LINUX,
        &crate::state::session::Target::Terminal.to_string(),
    );
    RUNTIME.spawn(async {
        set(match work().await {
            Ok(()) => None,
            Err(why) => Some(State::Failed(why)),
        });
        crate::platform::reply_stopped();
    });
}
