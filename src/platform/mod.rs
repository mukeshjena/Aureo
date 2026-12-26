//! Device-specific behaviour behind traits. Only this module may call Android APIs.

mod files;
pub mod traits;
mod voice;

pub use files::{has_share_sheet, keep_file, open_file, pdf_page, share_file};
pub use voice::*;

#[cfg(not(target_os = "android"))]
pub mod desktop;
#[cfg(not(target_os = "android"))]
pub mod single;

#[cfg(target_os = "android")]
pub mod android;

/// Opens the system photo picker (Android only; elsewhere the page falls back to a file input).
pub fn pick_image() -> bool {
    #[cfg(target_os = "android")]
    {
        android::pick_image().is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

/// Opens the camera (Android only); the picture comes back like a picked photo.
pub fn take_photo() -> bool {
    #[cfg(target_os = "android")]
    {
        android::take_photo().is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

/// Opens the system file picker for a text attachment (Android only).
pub fn pick_file() -> bool {
    #[cfg(target_os = "android")]
    {
        android::pick_file().is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

/// Outcome of asking the platform to save a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    /// Written already (desktop); carries the path.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    Saved(String),
    /// The system dialog is open; the result arrives through `window.aureoSaved(ok)` (Android).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Started,
    /// Nothing was written.
    Failed,
}

/// Outcome of asking the platform for a document to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenOutcome {
    /// The picker is open; the text arrives through `window.aureoRestore(text)` (Android).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Started,
    /// Read already (desktop).
    #[cfg_attr(target_os = "android", allow(dead_code))]
    Loaded(String),
    /// Nothing could be read.
    Failed,
}

/// Largest document the desktop fallback will read.
#[cfg(not(target_os = "android"))]
const MAX_READ_BYTES: u64 = 33 * 1024 * 1024;

/// Saves `content` as `name`: the system "save as" dialog on Android, the current directory
/// elsewhere.
pub fn save_document(name: &str, content: &str) -> SaveOutcome {
    #[cfg(target_os = "android")]
    {
        match android::create_document(name, content) {
            Ok(()) => SaveOutcome::Started,
            Err(_) => SaveOutcome::Failed,
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let Some(file) = std::path::Path::new(name).file_name() else {
            return SaveOutcome::Failed;
        };
        match std::fs::write(file, content) {
            Ok(()) => SaveOutcome::Saved(file.to_string_lossy().into_owned()),
            Err(_) => SaveOutcome::Failed,
        }
    }
}

/// Reads a document: the system picker on Android, `default_name` in the current directory
/// elsewhere.
pub fn open_document(default_name: &str) -> OpenOutcome {
    #[cfg(target_os = "android")]
    {
        let _ = default_name;
        match android::open_document() {
            Ok(()) => OpenOutcome::Started,
            Err(_) => OpenOutcome::Failed,
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let small = std::fs::metadata(default_name).is_ok_and(|m| m.len() <= MAX_READ_BYTES);
        match small.then(|| std::fs::read_to_string(default_name)) {
            Some(Ok(text)) => OpenOutcome::Loaded(text),
            _ => OpenOutcome::Failed,
        }
    }
}

/// The page a tapped notification belongs to, handed over once (Android only).
pub fn opened_for() -> Option<String> {
    #[cfg(target_os = "android")]
    {
        android::opened_for().ok().filter(|go| !go.is_empty())
    }
    #[cfg(not(target_os = "android"))]
    {
        None
    }
}

/// What was asked from outside the app, as JSON and handed over once, see
/// `state::session::outside` (Android only).
pub fn outside() -> Option<String> {
    #[cfg(target_os = "android")]
    {
        android::outside().ok().filter(|asked| !asked.is_empty())
    }
    #[cfg(not(target_os = "android"))]
    {
        None
    }
}

/// Puts the cursor into the message box and opens the keyboard; `false` where the page can do
/// that by itself.
pub fn show_keyboard() -> bool {
    #[cfg(target_os = "android")]
    {
        android::show_keyboard().is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

/// Copies the code, says `hint` and opens the page it belongs to in a browser tab of the app's
/// own window (Android only; elsewhere the page of the app does it).
pub fn open_with_code(page: &str, code: &str, hint: &str) {
    #[cfg(target_os = "android")]
    {
        let _ = android::open_with_code(page, code, hint);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (page, code, hint);
    }
}

/// Closes such a tab, which brings the app back (Android only).
pub fn to_front() {
    #[cfg(target_os = "android")]
    {
        let _ = android::to_front();
    }
}

/// The page that is on screen, as a target.
static ON_SCREEN: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Notes the page that is on screen now, so a notice about it goes once the person sees it.
pub fn on_screen(go: &str) {
    let mut now = ON_SCREEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *now == go {
        return;
    }
    *now = go.to_string();
    #[cfg(target_os = "android")]
    {
        let _ = android::on_screen(go);
    }
}

/// That page is gone, unless another one took its place already.
pub fn off_screen(go: &str) {
    let now = ON_SCREEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let same = *now == go;
    drop(now);
    if same {
        on_screen("");
    }
}

/// Tells the user a reply finished while the app was in the background (Android only). `go` is
/// the page that a tap opens, see `state::session::Target`.
pub fn notify_done(title: &str, text: &str, go: &str) {
    #[cfg(target_os = "android")]
    {
        let _ = android::notify_done(title, text, go);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (title, text, go);
    }
}

/// Work that wants the process kept alive: replies and coding runs.
static KEEP_ALIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Starts the foreground service that keeps running work alive in the background (Android
/// only); tapping its notice opens `go`. Each call is matched by one `reply_stopped`.
pub fn reply_running(title: &str, go: &str) {
    KEEP_ALIVE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    reply_retitled(title, go);
}

/// Changes what the running notice says, without counting as another piece of work.
pub fn reply_retitled(title: &str, go: &str) {
    #[cfg(target_os = "android")]
    {
        let _ = android::reply_running(title, go);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (title, go);
    }
}

/// Stops the foreground service once nothing needs it any more.
pub fn reply_stopped() {
    use std::sync::atomic::Ordering::SeqCst;
    let before = KEEP_ALIVE.try_update(SeqCst, SeqCst, |n| n.checked_sub(1));
    if before.map_or(true, |n| n <= 1) {
        #[cfg(target_os = "android")]
        {
            let _ = android::reply_stopped();
        }
    }
}

/// How far long work is, as a bar in the notice of `reply_running` (Android only).
pub fn progress(title: &str, text: &str, done: usize, all: usize, go: &str) {
    #[cfg(target_os = "android")]
    {
        let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let _ = android::progress(title, text, count(done), count(all), go);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (title, text, done, all, go);
    }
}

/// One operation on a granted document tree (Android only).
pub fn tree_fs(tree: &str, op: &str, path: &str, data: &str) -> Result<String, String> {
    #[cfg(target_os = "android")]
    {
        let answer = android::tree_fs(tree, op, path, data).map_err(|e| e.to_string())?;
        match answer.strip_prefix('+') {
            Some(ok) => Ok(ok.to_string()),
            None => Err(answer.trim_start_matches('-').to_string()),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (tree, op, path, data);
        Err("document folders exist only on Android".into())
    }
}

/// One operation of the phone pilot (Android only), with JSON in and out. It may block and is
/// never to be called on the UI thread.
pub fn pilot(op: &str, data: &str) -> Result<String, String> {
    #[cfg(target_os = "android")]
    {
        let answer = android::pilot(op, data).map_err(|e| e.to_string())?;
        match answer.strip_prefix('+') {
            Some(ok) => Ok(ok.to_string()),
            None => Err(answer.trim_start_matches('-').to_string()),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (op, data);
        Err(crate::config::pilot_strings::ONLY_ANDROID.to_string())
    }
}

/// What the app may do with the phone's storage.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub enum FilesAccess {
    /// All files access is on; the path is the root of shared storage.
    Granted(String),
    /// The settings switch was opened; `window.aureoFilesAllowed` fires once it is on.
    Asked,
    /// No such permission here (desktop, Android before 11).
    Unavailable,
}

/// Checks All files access, asking for it when it is off.
pub fn files_access() -> FilesAccess {
    #[cfg(target_os = "android")]
    {
        match android::files_access() {
            Ok(s) if s.is_empty() => FilesAccess::Asked,
            Ok(s) if s.starts_with('/') => FilesAccess::Granted(s),
            _ => FilesAccess::Unavailable,
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        FilesAccess::Unavailable
    }
}

/// Opens the system folder picker; `false` where the app takes a path instead.
pub fn pick_folder() -> bool {
    #[cfg(target_os = "android")]
    {
        android::pick_folder().is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

/// Runs a page full screen in an isolated web view; `false` where there is none.
pub fn preview_page(title: &str, html: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        android::preview_page(title, html).is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (title, html);
        false
    }
}

/// Asks for the notification permission once, the first time a reply is requested.
pub fn ask_notify_permission() {
    #[cfg(target_os = "android")]
    {
        let _ = android::ask_notify_permission();
    }
}

/// Saves a `data:` picture to the gallery, or to the downloads of a computer.
pub fn save_image(data_url: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        android::save_image(data_url).unwrap_or(false)
    }
    #[cfg(not(target_os = "android"))]
    {
        desktop::save_image(data_url).is_some()
    }
}

/// Hands a `data:` picture to another app (Android only).
pub fn share_image(data_url: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        android::share_image(data_url).unwrap_or(false)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = data_url;
        false
    }
}

/// Opens the share sheet; `false` when the platform has none.
pub fn share(text: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        android::share_text(text).is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = text;
        false
    }
}

/// Draws the app behind the status and gesture bars, with icons readable on the theme
/// (Android only).
pub fn system_bars(dark: bool) {
    #[cfg(target_os = "android")]
    {
        let _ = android::system_bars(dark);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = dark;
    }
}

/// The app's private folder and the folder of its unpacked native files.
#[cfg(target_os = "android")]
pub fn app_folders() -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    Some((android::files_dir().ok()?, android::native_dir().ok()?))
}

pub use traits::{Platform, PlatformError};

/// Returns the platform implementation for the current target.
pub fn current() -> Box<dyn Platform> {
    #[cfg(target_os = "android")]
    {
        Box::new(android::AndroidPlatform)
    }
    #[cfg(not(target_os = "android"))]
    {
        Box::new(desktop::DesktopPlatform)
    }
}

/// Seconds the phone's clock is ahead of UTC at that moment; 0 where it is not known.
pub fn utc_offset_secs(at_unix_ms: i64) -> i64 {
    #[cfg(target_os = "android")]
    {
        android::utc_offset_secs(at_unix_ms).unwrap_or(0)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = at_unix_ms;
        0
    }
}

/// The words on each page of a PDF; nothing where the phone cannot read them (before Android 11, or
/// without its newest parts) and no other program can.
pub fn pdf_words(file: &std::path::Path) -> Option<Vec<String>> {
    #[cfg(target_os = "android")]
    {
        use crate::pilot::hands::{Hands as _, Phone};
        let ask = serde_json::json!({ "path": file.to_string_lossy() });
        let v = Phone.call("pdf_words", ask).ok()?;
        let pages = v["pages"].as_array()?.iter();
        Some(
            pages
                .map(|p| p.as_str().unwrap_or_default().to_string())
                .collect(),
        )
    }
    #[cfg(not(target_os = "android"))]
    {
        let out = std::process::Command::new("pdftotext")
            .arg("-layout")
            .arg(file)
            .arg("-")
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let pages = text.trim_end_matches('\u{c}').split('\u{c}');
        out.status
            .success()
            .then(|| pages.map(str::to_string).collect())
    }
}

/// Opens the system's printing, which also saves as PDF. A computer gets the page as a file.
pub fn print(name: &str, html: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        use crate::pilot::hands::{Hands as _, Phone};
        let ask = serde_json::json!({ "name": name, "html": html });
        Phone.call("print", ask).is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        matches!(
            save_document(&format!("{name}.html"), html),
            SaveOutcome::Saved(_)
        )
    }
}
