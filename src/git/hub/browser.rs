//! Signing in through the browser. GitHub's own `gh` asks for a one-time code, the person
//! confirms it on GitHub's page, and `gh` hands the sign-in over. The app needs no password, no
//! registration at GitHub and no server of its own for it.

use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

use dioxus::prelude::{GlobalSignal, Signal};
use tokio::sync::watch;
use tokio::task::AbortHandle;

use super::{account, who};
use crate::git::{run, strings as text};
use crate::platform;
use crate::state::Ctx;
use crate::terminal::{machine, setup, spawn, RUNTIME};

/// How long the app may need to come back to the front before a notice tells instead.
const RETURN: Duration = Duration::from_millis(1200);

/// How far a sign-in is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Idle,
    /// `gh` is not there yet and is being added.
    Adding,
    /// `gh` asks GitHub for the code.
    Asking,
    /// The person confirms this code on that page.
    Code {
        code: String,
        page: String,
    },
    /// Confirmed; the app looks who it is.
    Taking,
    Failed(String),
    /// Signed in as this account.
    Done(String),
}

static NOW: LazyLock<watch::Sender<Stage>> = LazyLock::new(|| watch::Sender::new(Stage::Idle));
/// The same for the pages, see `ui::source::menu::enter`.
pub static STAGE: GlobalSignal<Stage> = Signal::global(Stage::default);
static WORK: Mutex<Option<AbortHandle>> = Mutex::new(None);

/// Tells how far the sign-in is.
pub fn news() -> watch::Receiver<Stage> {
    NOW.subscribe()
}

fn tell(now: Stage) {
    NOW.send_replace(now);
}

/// Keeps the app awake behind the browser for as long as it lives.
struct Awake;

impl Awake {
    fn new() -> Self {
        platform::reply_running(text::SIGNING_IN, "");
        Self
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        platform::reply_stopped();
    }
}

/// Begins a sign-in; one that is still under way is replaced.
pub fn begin(ctx: &Ctx) {
    let mut work = WORK.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(old) = work.take() {
        old.abort();
    }
    tell(Stage::Asking);
    let ctx = ctx.clone();
    let task = RUNTIME.spawn(async move {
        let _awake = Awake::new();
        let end = through(&ctx).await;
        platform::to_front();
        match end {
            Ok(login) => {
                tell(Stage::Done(login.clone()));
                tokio::time::sleep(RETURN).await;
                // Says nothing while the app is on screen.
                platform::notify_done(text::HUB, &format!("{} {login}", text::CONNECTED_AS), "");
            }
            Err(e) => tell(Stage::Failed(e)),
        }
    });
    *work = Some(task.abort_handle());
}

/// Ends a sign-in that is under way, and forgets how the last one ended.
pub fn stop() {
    let mut work = WORK.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(old) = work.take() {
        old.abort();
    }
    tell(Stage::Idle);
}

async fn through(ctx: &Ctx) -> Result<String, String> {
    if !run::gh_there().await {
        tell(Stage::Adding);
        add_gh().await?;
        tell(Stage::Asking);
    }
    let token = run::login(|line| {
        // The code comes first, the page after it.
        if let Some(code) = code_in(line) {
            tell(Stage::Code {
                code: code.into(),
                page: String::new(),
            });
        }
        let known = NOW.borrow().clone();
        if let (Some(page), Stage::Code { code, .. }) = (page_in(line), known) {
            platform::open_with_code(page, &code, text::PASTE_CODE);
            tell(Stage::Code {
                code,
                page: page.into(),
            });
        }
    })
    .await
    .map_err(|said| meaning(&said))?;
    tell(Stage::Taking);
    let me = super::me(&token).await?;
    account::sign_in(ctx, &token, &me.login)?;
    who::remember(ctx, &token, &me);
    who::settle(ctx).await;
    Ok(me.login)
}

/// Adds `gh` to the phone's Linux. On a computer that is up to the person.
async fn add_gh() -> Result<(), String> {
    if !cfg!(target_os = "android") {
        return Err(text::NO_GH.into());
    }
    setup::wait(|_| {}).await?;
    // Goes on when the sign-in is given up: an installation is never cut off half way.
    let adding = RUNTIME.spawn(async {
        static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _one = ONE.lock().await;
        if run::gh_there().await {
            return Ok(true);
        }
        let mut c = spawn::piped(&machine::home(), "aureo add gh")?;
        c.stdin(std::process::Stdio::null());
        let end = c.output().await.map_err(|e| e.to_string())?;
        Ok::<bool, String>(end.status.success())
    });
    let added = adding.await.map_err(|e| e.to_string())??;
    match added && run::gh_there().await {
        true => Ok(()),
        false => Err(text::GH_NOT_ADDED.into()),
    }
}

/// "ABCD-1234" in what `gh` says.
fn code_in(line: &str) -> Option<&str> {
    let part = |p: &str| {
        p.len() == 4
            && p.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    };
    line.split_whitespace()
        .find(|w| w.split_once('-').is_some_and(|(a, b)| part(a) && part(b)))
}

/// The page to confirm it on.
fn page_in(line: &str) -> Option<&str> {
    line.split_whitespace()
        .find(|w| w.starts_with("https://github.com/"))
}

/// What the last words of a `gh` that gave up mean.
fn meaning(said: &str) -> String {
    let has = |all: &[&str]| all.iter().any(|w| said.contains(w));
    if has(&["access_denied", "denied"]) {
        return text::SIGN_IN_DENIED.into();
    }
    if has(&["expired"]) || said == text::TOO_LONG {
        return text::CODE_EXPIRED.into();
    }
    if has(&["dial tcp", "no such host", "timeout", "connection"]) {
        return text::NO_NETWORK.into();
    }
    let last = said.lines().rfind(|l| {
        let l = l.trim();
        !l.is_empty() && code_in(l).is_none() && page_in(l).is_none()
    });
    last.map_or(text::SIGN_IN_ENDED, str::trim).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_and_the_page_are_found_in_what_gh_says() {
        let first = "! First copy your one-time code: 8F3A-19BD";
        let then = "Open this URL to continue in your web browser: https://github.com/login/device";
        assert_eq!(code_in(first), Some("8F3A-19BD"));
        assert_eq!((code_in(then), page_in(first)), (None, None));
        assert_eq!(page_in(then), Some("https://github.com/login/device"));
        assert_eq!(code_in("a one-time code"), None);
    }

    #[test]
    fn an_end_without_a_sign_in_is_told_in_plain_words() {
        let of = |said: &str| meaning(said);
        assert_eq!(
            of("failed to authenticate via web browser: access_denied"),
            text::SIGN_IN_DENIED
        );
        assert_eq!(of("expired_token"), text::CODE_EXPIRED);
        assert_eq!(
            of("Post \"https://github.com/login/device/code\": dial tcp: lookup github.com"),
            text::NO_NETWORK
        );
        assert_eq!(
            of("something else\n! First copy your one-time code: 8F3A-19BD\n"),
            "something else"
        );
        assert_eq!(of(""), text::SIGN_IN_ENDED);
    }
}
