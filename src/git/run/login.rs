//! `gh auth login` through the browser.

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use super::{command, held, Program};
use crate::git::hub::account;
use crate::git::strings as text;
use crate::terminal::{machine, session};

/// GitHub's codes last 15 minutes; `gh` says so itself then.
const CONFIRMED: Duration = Duration::from_secs(960);

/// Where this sign-in is kept until the app has it, in the home folder. What the person's own
/// `gh` knows stays untouched.
pub(super) const PLACE: &str = ".cache/aureo-sign-in";

/// That folder as the app sees it.
pub(super) fn place() -> PathBuf {
    match cfg!(target_os = "android") {
        true => machine::home().join(PLACE),
        false => std::env::temp_dir().join(format!("aureo-sign-in-{}", std::process::id())),
    }
}

/// Ends `gh` and removes what it wrote, also when the sign-in is given up half way.
struct Tidy(PathBuf, Option<u32>);

impl Drop for Tidy {
    fn drop(&mut self) {
        if let Some(pid) = self.1 {
            session::end_all(pid);
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Signs in and returns the token. `tell` gets every line `gh` says, among them the code and
/// the page to confirm it on. An error is all it said.
pub(in crate::git) async fn login(tell: impl Fn(&str)) -> Result<String, String> {
    let mut tidy = Tidy(place(), None);
    let _ = std::fs::remove_dir_all(&tidy.0);
    std::fs::create_dir_all(&tidy.0).map_err(|e| e.to_string())?;
    // Pushing changes of workflows needs a right that `gh` does not ask for by itself.
    let words = [
        "auth",
        "login",
        "--hostname",
        "github.com",
        "--git-protocol",
        "https",
        "--web",
        "--insecure-storage",
        "--scopes",
        "workflow",
    ]
    .map(str::to_string);
    let mut c = command(Program::Login, &machine::home(), &words, "")?;
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    tidy.1 = child.id();
    let all = held(&mut child, String::new(), String::new(), tell);
    let end = tokio::time::timeout(CONFIRMED, all).await;
    let end = end.map_err(|_| text::TOO_LONG.to_string())??;
    tidy.1 = None;
    match account::token_in(&tidy.0) {
        Some(token) if end.code == 0 => Ok(token),
        _ => Err(format!("{}\n{}", end.out, end.err)),
    }
}
