//! One GitHub sign-in for the whole app. On the phone the terminal's own `gh` and `git` share
//! it: signing in or out on either side counts for both. On a computer the app reads the
//! sign-in of the person's `gh`, but never changes it.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use crate::git::run::gh;
use crate::state::Ctx;
use crate::storage::repos::settings;

/// Secure-storage name of the token.
const TOKEN: &str = "github-token";
/// Setting: "2" once both `gh` and `git` of the terminal have the sign-in, "1" when it may be one
/// of them (earlier versions), "0" after signing out.
const GIVEN: &str = "git.given";
const HOST: &str = "github.com";
/// The folder of `gh` below a home folder, and its list of sign-ins in there.
pub const GH_DIR: &str = ".config/gh";
const HOSTS: &str = ".config/gh/hosts.yml";
const LOGINS: &str = ".git-credentials";

/// The sign-in of a computer's own `gh`, in memory alone.
static OF_CLI: Mutex<Option<String>> = Mutex::new(None);
/// Two screens may ask at once, and asking also writes.
static ONE: Mutex<()> = Mutex::new(());

/// The lines of `gh`'s file that belong to github.com, and all others.
fn halves(text: &str) -> (Vec<&str>, Vec<&str>) {
    let mut mine = false;
    text.lines().partition(|l| {
        if !l.starts_with([' ', '\t', '#']) && !l.trim().is_empty() {
            mine = l.trim_end().trim_end_matches(':') == HOST;
        }
        mine
    })
}

fn is_login(line: &str) -> bool {
    line.split_once('@')
        .is_some_and(|(_, host)| host.trim_end_matches('/') == HOST)
}

fn text_of(home: &Path, name: &str) -> String {
    std::fs::read_to_string(home.join(name)).unwrap_or_default()
}

/// The tokens `gh` and `git` of the terminal use, read from the home folder `home`.
fn read(home: &Path) -> (Option<String>, Option<String>) {
    let hosts = text_of(home, HOSTS);
    let (mine, _) = halves(&hosts);
    let of_gh = mine
        .iter()
        .find_map(|l| l.trim().strip_prefix("oauth_token:"))
        .map(|t| t.trim().trim_matches(['"', '\'']).to_string());
    let logins = text_of(home, LOGINS);
    let of_git = logins.lines().find(|l| is_login(l)).and_then(|l| {
        let (who, _) = l.split_once('@')?;
        who.rsplit_once(':').map(|(_, t)| t.to_string())
    });
    let real = |t: &String| t.len() >= 20;
    (of_gh.filter(real), of_git.filter(real))
}

/// The token a `gh` with this home folder signed in with.
pub fn token_in(home: &Path) -> Option<String> {
    read(home).0
}

/// Keeps a file with a secret readable for the app alone.
fn keep(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// Writes a file anew when that changes it.
fn renew(home: &Path, name: &str, lines: &[String]) -> std::io::Result<()> {
    let now: String = lines.iter().map(|l| format!("{l}\n")).collect();
    match now == text_of(home, name) {
        true => Ok(()),
        false => keep(&home.join(name), &now),
    }
}

/// Signs `gh` in, or out with no token. Sign-ins to other places stay as they are.
fn write_gh(home: &Path, token: Option<&str>, user: &str) -> std::io::Result<()> {
    let hosts = text_of(home, HOSTS);
    let mut all: Vec<String> = halves(&hosts).1.iter().map(|l| (*l).to_string()).collect();
    if let Some(t) = token {
        all.push(format!("{HOST}:"));
        if !user.is_empty() {
            all.push(format!(
                "    users:\n        {user}:\n            oauth_token: {t}\n    user: {user}"
            ));
        }
        all.push(format!("    git_protocol: https\n    oauth_token: {t}"));
    }
    renew(home, HOSTS, &all)
}

/// The same for `git`.
fn write_git(home: &Path, token: Option<&str>, user: &str) -> std::io::Result<()> {
    let logins = text_of(home, LOGINS);
    let others = logins.lines().filter(|l| !is_login(l));
    let mut all: Vec<String> = others.map(str::to_string).collect();
    if let Some(t) = token {
        let who = if user.is_empty() {
            "x-access-token"
        } else {
            user
        };
        all.push(format!("https://{who}:{t}@{HOST}"));
    }
    renew(home, LOGINS, &all)
}

/// Signs the terminal in, or out with no token.
fn write(home: &Path, token: Option<&str>, user: &str) -> std::io::Result<()> {
    write_gh(home, token, user)?;
    write_git(home, token, user)
}

/// Gives the sign-in to whichever of both does not have it. What `gh` wrote itself stays: it may
/// know several accounts.
fn level(home: &Path, token: &str) {
    let (gh, git) = read(home);
    if gh.is_none() {
        let _ = write_gh(home, Some(token), "");
    }
    if git.as_deref() != Some(token) {
        let _ = write_git(home, Some(token), "");
    }
}

/// Tells `gh` whose token it has, or it would have to ask the server before its first work.
fn name_in(home: &Path, token: &str, login: &str) {
    let hosts = text_of(home, HOSTS);
    let named = halves(&hosts)
        .0
        .iter()
        .any(|l| l.trim().starts_with("user:"));
    if !named && read(home).0.as_deref() == Some(token) {
        let _ = write(home, Some(token), login);
    }
}

/// Keeps the name of the account next to its token.
pub fn named(token: &str, login: &str) {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(home) = home() {
        name_in(&home, token, login);
    }
}

/// The home folder of the phone's terminal, once it is set up.
fn home() -> Option<std::path::PathBuf> {
    (cfg!(target_os = "android") && crate::terminal::machine::ready())
        .then(crate::terminal::machine::home)
}

/// What follows from what each side has.
#[derive(Debug, PartialEq)]
enum Step {
    /// Both agree, or there is nothing.
    Keep(String),
    /// The terminal has not heard of the app's sign-in.
    Give(String),
    /// The terminal signed in by itself, or as someone else.
    Take(String),
    /// Signed out in the terminal.
    Forget,
}

fn compare(own: Option<String>, gh: Option<String>, git: Option<String>, given: &str) -> Step {
    match (own, gh, git) {
        (Some(o), Some(t), _) if o == t => Step::Keep(o),
        (_, Some(t), _) => Step::Take(t),
        // Both had it, and `gh` was signed out.
        (Some(o), None, Some(t)) if given == "2" && o == t => Step::Forget,
        (_, None, Some(t)) => Step::Take(t),
        (Some(_), None, None) if ["1", "2"].contains(&given) => Step::Forget,
        (Some(o), None, None) => Step::Give(o),
        (None, None, None) => Step::Keep(String::new()),
    }
}

/// The token in use, empty without one. Brings the app and the terminal to the same state.
pub fn token(ctx: &Ctx) -> String {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let own = ctx.platform.secret_get(TOKEN).ok().flatten();
    let Some(home) = home() else {
        let theirs = || {
            OF_CLI
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        };
        return own.or_else(theirs).unwrap_or_default();
    };
    let given = settings::get(&ctx.db, &ctx.owner_id, GIVEN);
    let given = given.ok().flatten().unwrap_or_default();
    let mark = |on: &str| {
        let _ = settings::set(&ctx.db, &ctx.owner_id, GIVEN, on);
    };
    let (gh, git) = read(&home);
    match compare(own, gh, git, &given) {
        Step::Keep(t) => {
            if !t.is_empty() {
                level(&home, &t);
                if given != "2" {
                    mark("2");
                }
            }
            t
        }
        Step::Give(t) => {
            if write(&home, Some(&t), "").is_ok() {
                mark("2");
            }
            t
        }
        Step::Take(t) => {
            let _ = ctx.platform.secret_set(TOKEN, &t);
            level(&home, &t);
            mark("2");
            t
        }
        Step::Forget => {
            let _ = ctx.platform.secret_delete(TOKEN);
            let _ = write(&home, None, "");
            mark("0");
            String::new()
        }
    }
}

/// Like `token`, after a look at the sign-in of a computer's own `gh`. Signing out in the app
/// keeps it out until somebody signs in here again.
pub async fn current(ctx: &Ctx) -> String {
    if !cfg!(target_os = "android") {
        let out = settings::get(&ctx.db, &ctx.owner_id, GIVEN).ok().flatten();
        let own = ctx.platform.secret_get(TOKEN).ok().flatten();
        let mut theirs = None;
        if own.is_none() && out.as_deref() != Some("0") {
            let o = gh(&["auth", "token", "--hostname", HOST], "", String::new()).await;
            theirs = o
                .filter(|o| o.code == 0)
                .map(|o| o.out.trim().to_string())
                .filter(|t| t.len() >= 20);
        }
        *OF_CLI.lock().unwrap_or_else(PoisonError::into_inner) = theirs;
    }
    token(ctx)
}

/// Keeps a token that was proven to belong to `user`.
pub fn sign_in(ctx: &Ctx, token: &str, user: &str) -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    ctx.platform
        .secret_set(TOKEN, token)
        .map_err(|e| e.to_string())?;
    if let Some(home) = home() {
        write(&home, Some(token), user).map_err(|e| e.to_string())?;
    }
    let _ = settings::set(&ctx.db, &ctx.owner_id, GIVEN, "2");
    Ok(())
}

pub fn sign_out(ctx: &Ctx) {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    *OF_CLI.lock().unwrap_or_else(PoisonError::into_inner) = None;
    let _ = ctx.platform.secret_delete(TOKEN);
    if let Some(home) = home() {
        let _ = write(&home, None, "");
    }
    let _ = settings::set(&ctx.db, &ctx.owner_id, GIVEN, "0");
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "gho_aaaaaaaaaaaaaaaaaaaaaaaa";

    #[test]
    fn the_terminal_is_signed_in_and_out_alone_for_github() {
        let home = std::env::temp_dir().join(format!("aureo-home-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(home.join(".config/gh")).expect("dir");
        let other = "ghe.example.com:\n    oauth_token: other\n    user: x\n";
        std::fs::write(home.join(HOSTS), other).expect("hosts");
        std::fs::write(home.join(LOGINS), "https://u:p@example.com\n").expect("logins");
        let both = || (Some(A.to_string()), Some(A.to_string()));
        assert_eq!(read(&home), (None, None));
        write(&home, Some(A), "octo").expect("in");
        assert_eq!(read(&home), both());
        let logins = std::fs::read_to_string(home.join(LOGINS)).expect("logins");
        assert!(
            logins.contains("u:p@example.com") && logins.contains(&format!("octo:{A}@github.com"))
        );
        write(&home, None, "").expect("out");
        assert_eq!(read(&home), (None, None));
        let of = |name: &str| std::fs::read_to_string(home.join(name)).expect(name);
        assert_eq!(of(HOSTS), other);

        // Signed in with one of both: the other gets it, and what `gh` wrote stays.
        let own = format!("github.com:\n    user: octo\n    oauth_token: {A}\n    editor: vi\n");
        std::fs::write(home.join(HOSTS), &own).expect("hosts");
        level(&home, A);
        assert_eq!((read(&home), of(HOSTS)), (both(), own));
        std::fs::write(home.join(HOSTS), other).expect("hosts");
        level(&home, A);
        assert_eq!(read(&home), both());
        name_in(&home, A, "octo");
        assert!(of(HOSTS).contains("    user: octo") && of(HOSTS).contains("ghe.example.com"));
        std::fs::remove_dir_all(home).ok();
    }

    #[test]
    fn the_last_word_counts() {
        let t = |s: &str| Some(s.to_string());
        assert_eq!(compare(t("a"), None, None, ""), Step::Give("a".into()));
        assert_eq!(compare(t("a"), None, None, "1"), Step::Forget);
        // `gh auth logout` leaves git's copy behind.
        assert_eq!(compare(t("a"), None, t("a"), "2"), Step::Forget);
        assert_eq!(compare(t("a"), None, t("a"), "1"), Step::Take("a".into()));
        assert_eq!(compare(t("a"), t("a"), None, "2"), Step::Keep("a".into()));
        let b = || Step::Take("b".into());
        assert_eq!(compare(t("a"), t("b"), t("a"), "2"), b());
        assert_eq!(compare(None, t("b"), None, "0"), b());
        assert_eq!(compare(None, None, t("b"), "0"), b());
        assert_eq!(compare(None, None, None, "2"), Step::Keep(String::new()));
    }
}
