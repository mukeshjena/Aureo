//! Starting git and GitHub's own program: directly on a computer, inside the app's Linux on the
//! phone. Both are the ones the terminal and the coding agent use.

mod explain;
mod login;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};

use super::hub::account;
use super::strings as text;
use crate::terminal::RUNTIME;
use explain::explain;
pub(super) use login::login;

/// For work on the computer or phone itself.
const LOCAL: Duration = Duration::from_secs(60);
/// For talking to a server, and for commits: their hooks may test the whole project.
const REMOTE: Duration = Duration::from_secs(300);
/// A first copy of a large repository takes long on a phone.
const CLONE: Duration = Duration::from_secs(1800);
/// Output kept at most.
const KEPT: usize = 600_000;

/// Answers git's question for a password from a variable, so the token is never part of a
/// command line, an address or a file. It is asked for github.com alone.
const HELPER: &str =
    "!f() { test \"$1\" = get && printf 'username=x-access-token\\npassword=%s\\n' \"$AUREO_GIT_TOKEN\"; }; f";
const HELPER_KEY: &str = "credential.https://github.com.helper";
/// The same for a token of GitLab, for gitlab.com alone.
const LAB_KEY: &str = "credential.https://gitlab.com.helper";

/// Lines of the log kept.
const LOGGED: usize = 400;
/// The commands that ran and what they said, for the output on the source control page.
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The newest commands and what they said. A token is never part of it.
pub fn printed() -> Vec<String> {
    let log = LOG.lock().unwrap_or_else(PoisonError::into_inner);
    log.clone()
}

fn note(program: &str, args: &[String], end: &Result<Out, String>, took: Duration) {
    let line = args.join(" ");
    let mut lines = vec![format!("> {program} {line} [{}ms]", took.as_millis())];
    match end {
        Ok(o) => lines.extend(o.err.lines().take(20).map(str::to_string)),
        Err(e) => lines.push(e.clone()),
    }
    let mut log = LOG.lock().unwrap_or_else(PoisonError::into_inner);
    log.extend(lines);
    let over = log.len().saturating_sub(LOGGED);
    log.drain(..over);
}

/// What a command left behind.
pub(super) struct Out {
    pub code: i32,
    pub out: String,
    pub err: String,
}

/// The program to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Program {
    Git,
    /// GitHub's own one.
    Gh,
    /// The same, signing in anew in a folder of its own.
    Login,
}

impl Program {
    fn name(self) -> &'static str {
        match self {
            Self::Git => "git",
            Self::Gh | Self::Login => "gh",
        }
    }

    /// The variable the token is handed over in.
    fn key(self) -> &'static str {
        match self {
            Self::Git => "AUREO_GIT_TOKEN",
            Self::Gh | Self::Login => "GH_TOKEN",
        }
    }

    /// Where it keeps what it knows, seen from `home`; empty for the usual place.
    fn place(self, home: &str) -> String {
        match self {
            Self::Login => format!("{home}/{}", account::GH_DIR),
            Self::Git | Self::Gh => String::new(),
        }
    }
}

/// Settings that keep both from asking or decorating.
const CALM: [(&str, &str); 5] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("LC_ALL", "C.UTF-8"),
    ("GH_PROMPT_DISABLED", "1"),
    ("GH_NO_UPDATE_NOTIFIER", "1"),
    ("NO_COLOR", "1"),
];

/// What the phone's shell runs. The token arrives as the first line of input, so it is part of
/// no command line; without one the program finds the sign-in it keeps itself.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn shell_line(program: Program, words: &[String]) -> String {
    let (key, name) = (program.key(), program.name());
    let mut calm: Vec<String> = CALM.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let place = program.place(&format!("$HOME/{}", login::PLACE));
    if !place.is_empty() {
        calm.push(format!("GH_CONFIG_DIR=\"{place}\""));
    }
    let words: Vec<String> = words.iter().map(|w| quoted(w)).collect();
    format!(
        "IFS= read -r {key}; if [ -n \"${key}\" ]; then export {key}; else unset {key}; fi; export {}; exec {name} {}",
        calm.join(" "),
        words.join(" ")
    )
}

/// Quotes one word for a Linux shell.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

#[cfg(not(target_os = "android"))]
fn command(program: Program, dir: &Path, words: &[String], token: &str) -> Result<Command, String> {
    let mut c = Command::new(program.name());
    c.args(words).current_dir(dir).envs(CALM);
    if !token.is_empty() {
        c.env(program.key(), token);
    }
    let place = program.place(&login::place().to_string_lossy());
    if !place.is_empty() {
        // With one of these `gh` refuses to sign in.
        c.env("GH_CONFIG_DIR", place)
            .env_remove("GH_TOKEN")
            .env_remove("GITHUB_TOKEN");
    }
    #[cfg(windows)]
    c.creation_flags(0x0800_0000);
    Ok(c)
}

#[cfg(target_os = "android")]
fn command(
    program: Program,
    dir: &Path,
    words: &[String],
    _token: &str,
) -> Result<Command, String> {
    use crate::terminal::machine::{launch, What};
    let line = shell_line(program, words);
    let plan = launch(dir, What::Quiet(&line))?;
    let mut c = Command::new(&plan.program);
    c.args(&plan.args)
        .envs(plan.env.iter().map(|(k, v)| (k, v)))
        .process_group(0);
    if let Some(d) = &plan.dir {
        c.current_dir(d);
    }
    Ok(c)
}

/// Reads to the end, keeps the beginning and reports every line.
async fn drain(from: Option<impl AsyncRead + Unpin>, tell: impl Fn(&str)) -> String {
    let Some(mut from) = from else {
        return String::new();
    };
    let (mut all, mut buf) = (Vec::new(), [0u8; 8192]);
    while let Ok(n @ 1..) = from.read(&mut buf).await {
        if all.len() < KEPT {
            all.extend_from_slice(&buf[..n]);
        }
        let new = String::from_utf8_lossy(&buf[..n]);
        for line in new.split(['\r', '\n']).filter(|l| !l.trim().is_empty()) {
            tell(line.trim());
        }
    }
    String::from_utf8_lossy(&all).into_owned()
}

async fn start(
    dir: PathBuf,
    args: Vec<String>,
    token: String,
    input: String,
    limit: Duration,
    tell: impl Fn(&str) + Send + 'static,
) -> Result<Out, String> {
    let mut words: Vec<String> = [
        "--no-pager",
        "-c",
        "core.quotepath=off",
        "-c",
        "color.ui=false",
    ]
    .map(str::to_string)
    .into();
    if cfg!(target_os = "android") {
        // Shared storage belongs to another user of the phone than the app.
        words.extend(["-c".into(), "safe.directory=*".into()]);
    }
    if !token.is_empty() {
        // Hooks could read the variable, so none run while the token is there.
        let lab = token.starts_with(super::hub::lab::PREFIX);
        let key = if lab { LAB_KEY } else { HELPER_KEY };
        for pair in [
            format!("{key}="),
            format!("{key}={HELPER}"),
            "core.hooksPath=/dev/null".into(),
            "url.https://github.com/.insteadOf=git@github.com:".into(),
            "url.https://github.com/.insteadOf=ssh://git@github.com/".into(),
            "url.https://gitlab.com/.insteadOf=git@gitlab.com:".into(),
        ] {
            words.extend(["-c".into(), pair]);
        }
    }
    words.extend(args.iter().cloned());
    let begun = std::time::Instant::now();
    let end = spawned(Program::Git, dir, words, token, input, limit, tell).await;
    note("git", &args, &end, begun.elapsed());
    end
}

async fn spawned(
    program: Program,
    dir: PathBuf,
    words: Vec<String>,
    token: String,
    input: String,
    limit: Duration,
    tell: impl Fn(&str) + Send + 'static,
) -> Result<Out, String> {
    // The pipes belong to this runtime, whichever thread the screen asks from.
    let work = RUNTIME.spawn(async move {
        let mut c = command(program, &dir, &words, &token)?;
        c.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = c.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => text::NOT_INSTALLED.to_string(),
            _ => e.to_string(),
        })?;
        let all = held(&mut child, token, input, tell);
        let end = tokio::time::timeout(limit, all).await;
        end.map_err(|_| text::TOO_LONG.to_string())?
    });
    work.await.map_err(|e| e.to_string())?
}

/// Hands a started program its input and waits for its end.
async fn held(
    child: &mut Child,
    token: String,
    input: String,
    tell: impl Fn(&str),
) -> Result<Out, String> {
    let into = child.stdin.take();
    let (out, err) = (child.stdout.take(), child.stderr.take());
    // Given while it is read: a long input would wait for a program that waits as well.
    let give = async move {
        let Some(mut into) = into else { return };
        if cfg!(target_os = "android") {
            let _ = into.write_all(format!("{token}\n").as_bytes()).await;
        }
        let _ = into.write_all(input.as_bytes()).await;
        let _ = into.shutdown().await;
    };
    let (out, err, end, ()) =
        tokio::join!(drain(out, |_| {}), drain(err, tell), child.wait(), give);
    let code = end.map_err(|e| e.to_string())?.code().unwrap_or(-1);
    Ok(Out { code, out, err })
}

/// Whether GitHub's own program can be started. On the phone a look at the system is enough;
/// elsewhere trying it tells.
fn has_gh() -> bool {
    !cfg!(target_os = "android")
        || (crate::terminal::machine::ready() && crate::terminal::setup::tools::has_package("gh"))
}

/// The same, certain on a computer too.
pub(super) async fn gh_there() -> bool {
    has_gh()
        && gh(&["--version"], "", String::new())
            .await
            .is_some_and(|o| o.code == 0)
}

/// Runs GitHub's own program as the account of `token`, or as the one it knows itself; `None`
/// when it is not there. What it prints may be secret and is never part of the log.
pub(super) async fn gh(args: &[&str], token: &str, input: String) -> Option<Out> {
    if !has_gh() {
        return None;
    }
    let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
    let (dir, begun) = (crate::terminal::machine::home(), std::time::Instant::now());
    let (words, key) = (args.clone(), token.to_string());
    let end = spawned(Program::Gh, dir, words, key, input, LOCAL, |_| {}).await;
    if end.as_ref().is_err_and(|e| e == text::NOT_INSTALLED) {
        return None;
    }
    // Reading the sign-in happens all the time and says nothing.
    if args.first().is_none_or(|a| a != "auth") {
        note("gh", &args, &end, begun.elapsed());
    }
    end.ok().filter(|o| o.code != 127)
}

/// Runs git in a folder that need not be a repository.
pub(super) async fn plain(dir: &Path, args: &[&str]) -> Result<Out, String> {
    let words = args.iter().map(|a| (*a).to_string()).collect();
    start(
        dir.into(),
        words,
        String::new(),
        String::new(),
        LOCAL,
        |_| {},
    )
    .await
}

/// An open repository. Paths are always counted from its top folder, also when the project is
/// a folder further down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    dir: PathBuf,
    /// The way from `dir` to the top, such as "../".
    up: String,
}

impl Repo {
    /// Opens the repository `dir` is in; `None` when there is none.
    pub async fn open(dir: &Path) -> Result<Option<Self>, String> {
        // No project is chosen.
        if dir.as_os_str().is_empty() {
            return Ok(None);
        }
        let o = plain(dir, &["rev-parse", "--show-cdup"]).await?;
        if o.code == 0 {
            return Ok(Some(Self {
                dir: dir.into(),
                up: o.out.trim().to_string(),
            }));
        }
        if o.err.contains("not a git repository") {
            return Ok(None);
        }
        Err(explain(&o.err))
    }

    /// Makes `dir` a repository.
    pub async fn init(dir: &Path) -> Result<Self, String> {
        let o = plain(dir, &["init", "-b", "main"]).await?;
        match o.code {
            0 => Ok(Self {
                dir: dir.into(),
                up: String::new(),
            }),
            _ => Err(explain(&o.err)),
        }
    }

    /// The repository's top folder.
    pub fn top(&self) -> PathBuf {
        self.dir.join(&self.up)
    }

    async fn go(
        &self,
        args: &[&str],
        token: &str,
        input: String,
        limit: Duration,
    ) -> Result<Out, String> {
        let mut words: Vec<String> = Vec::new();
        if !self.up.is_empty() {
            words.extend(["-C".into(), self.up.clone()]);
        }
        words.extend(args.iter().map(|a| (*a).to_string()));
        start(self.dir.clone(), words, token.into(), input, limit, |_| {}).await
    }

    /// Runs a command and returns what it printed.
    pub async fn git(&self, args: &[&str]) -> Result<String, String> {
        let o = self.go(args, "", String::new(), LOCAL).await?;
        match o.code {
            0 => Ok(o.out),
            _ => Err(explain(&format!("{}\n{}", o.out, o.err))),
        }
    }

    /// Like `git`, for commands that take long and read `input`, such as a list of files that
    /// would be too long for a command line.
    pub async fn feed(&self, args: &[&str], input: String) -> Result<(), String> {
        let o = self.go(args, "", input, REMOTE).await?;
        match o.code {
            0 => Ok(()),
            _ => Err(explain(&format!("{}\n{}", o.out, o.err))),
        }
    }

    /// Like `git`, for commands that answer 1 when they found something.
    pub async fn ask(&self, args: &[&str]) -> Result<String, String> {
        let o = self.go(args, "", String::new(), LOCAL).await?;
        match o.code {
            0 | 1 => Ok(o.out),
            _ => Err(explain(&o.err)),
        }
    }

    /// Runs a command that talks to the server, signed in when there is a token.
    pub async fn far(&self, args: &[&str], token: &str) -> Result<String, String> {
        let o = self.go(args, token, String::new(), REMOTE).await?;
        match o.code {
            0 => Ok(o.out),
            _ => Err(explain(&format!("{}\n{}", o.out, o.err))),
        }
    }
}

/// Whether git can be started at all.
pub async fn there() -> bool {
    let dir = crate::terminal::machine::home();
    let end = plain(&dir, &["--version"]).await;
    end.is_ok_and(|o| o.code == 0)
}

/// Copies the repository at `url` into the new folder `parent/name`; `tell` gets the progress.
pub async fn clone(
    parent: &Path,
    url: &str,
    name: &str,
    token: &str,
    tell: impl Fn(&str) + Send + 'static,
) -> Result<(), String> {
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let words = ["clone", "--progress", "--", url, name].map(str::to_string);
    let o = start(
        parent.into(),
        words.into(),
        token.into(),
        String::new(),
        CLONE,
        tell,
    )
    .await?;
    match o.code {
        0 => Ok(()),
        _ => Err(explain(&o.err)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_survive_the_shell() {
        assert_eq!(quoted("it's $x"), "'it'\\''s $x'");
    }

    #[test]
    fn a_token_is_read_from_the_input_alone() {
        let line = shell_line(Program::Gh, &["api".into(), "/user".into()]);
        assert!(
            line.starts_with("IFS= read -r GH_TOKEN;") && line.ends_with("exec gh 'api' '/user'")
        );
        assert!(!line.contains("GH_CONFIG_DIR"));
        let line = shell_line(Program::Login, &["auth".into()]);
        assert!(line.contains(" GH_CONFIG_DIR=\"$HOME/.cache/aureo-sign-in/.config/gh\";"));
        let line = shell_line(Program::Git, &["push".into()]);
        assert!(line.contains("export AUREO_GIT_TOKEN;") && line.ends_with("exec git 'push'"));
    }

    #[tokio::test]
    async fn long_input_is_handed_over() {
        let dir = std::env::temp_dir();
        let words = vec!["hash-object".to_string(), "--stdin".into()];
        let long = "x".repeat(400_000);
        let o = start(dir, words, String::new(), long, LOCAL, |_| {}).await;
        // A computer without git has nothing to try here.
        assert!(o.is_ok_and(|o| o.out.trim().len() == 40) || !there().await);
    }
}
