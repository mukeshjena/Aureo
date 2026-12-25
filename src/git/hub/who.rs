//! Who writes the commits: the account behind the GitHub sign-in. Nobody is asked for a name or
//! an address, and an author git already knows is never changed.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::account;
use crate::git::run::plain;
use crate::git::strings as text;
use crate::state::session::KEY_NAME;
use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::terminal::machine;

/// Setting: the account the sign-in belongs to, so that it is asked for once.
const ME: &str = "git.me";
/// Setting: the address this app gave to git. Any other one is the person's own.
const OURS: &str = "git.author";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Me {
    pub login: String,
    name: String,
    id: u64,
}

impl Me {
    pub(super) fn of(v: &Value) -> Option<Self> {
        Some(Self {
            login: v["login"].as_str()?.into(),
            name: v["name"].as_str().unwrap_or_default().trim().into(),
            id: v["id"].as_u64()?,
        })
    }

    /// The name in commits.
    fn shown(&self) -> &str {
        match self.name.is_empty() {
            true => &self.login,
            false => &self.name,
        }
    }

    /// The address GitHub gives everybody for commits; the private one is never used.
    fn email(&self) -> String {
        format!("{}+{}@users.noreply.github.com", self.id, self.login)
    }
}

/// The account together with a mark of the token it was read with. The token cannot be told
/// from the mark.
#[derive(Serialize, Deserialize)]
struct Kept {
    mark: u64,
    me: Me,
}

fn mark(token: &str) -> u64 {
    let mut h = DefaultHasher::new();
    token.hash(&mut h);
    h.finish()
}

/// The account of `token`, when it was asked for before.
pub fn known(ctx: &Ctx, token: &str) -> Option<Me> {
    let text = settings::get(&ctx.db, &ctx.owner_id, ME).ok().flatten()?;
    let kept: Kept = serde_json::from_str(&text).ok()?;
    (kept.mark == mark(token)).then_some(kept.me)
}

/// Remembers whose token it is.
pub fn remember(ctx: &Ctx, token: &str, me: &Me) {
    let kept = Kept {
        mark: mark(token),
        me: me.clone(),
    };
    if let Ok(text) = serde_json::to_string(&kept) {
        let _ = settings::set(&ctx.db, &ctx.owner_id, ME, &text);
    }
    account::named(token, &me.login);
}

/// What git says about the author in a folder.
#[derive(Debug, Default, PartialEq, Eq)]
struct Found {
    name: String,
    email: String,
    /// The person wants no name but one set for the repository.
    strict: bool,
}

/// Reads `config --get-regexp ^user\.`; what comes last counts.
fn found_in(raw: &str) -> Found {
    let mut f = Found::default();
    for (key, value) in raw.lines().filter_map(|l| l.split_once(' ')) {
        match key {
            "user.name" => f.name = value.trim().into(),
            "user.email" => f.email = value.trim().into(),
            "user.useconfigonly" => f.strict = value.trim() == "true",
            _ => {}
        }
    }
    f
}

/// What to do about the author.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    Keep,
    /// Only the name is missing.
    Name,
    /// Nobody is known, or the account of an earlier sign-in.
    Both,
}

fn step(found: &Found, ours: Option<&str>, me: Option<&Me>) -> Step {
    if found.email.is_empty() {
        return Step::Both;
    }
    let old = ours == Some(&found.email);
    if old && me.is_some_and(|m| m.email() != found.email) {
        return Step::Both;
    }
    match found.name.is_empty() {
        true => Step::Name,
        false => Step::Keep,
    }
}

async fn write(at: &Path, place: &str, name: Option<&str>, email: &str) -> Result<(), String> {
    let pairs = [("user.name", name), ("user.email", Some(email))];
    for (key, value) in pairs {
        let Some(value) = value.filter(|v| !v.is_empty()) else {
            continue;
        };
        let o = plain(at, &["config", place, key, value]).await?;
        if o.code != 0 {
            return Err(o.err.trim().to_string());
        }
    }
    Ok(())
}

/// Asks GitHub whose token it is, unless that is known.
async fn me(ctx: &Ctx, key: &str) -> Result<Me, String> {
    if let Some(me) = known(ctx, key) {
        account::named(key, &me.login);
        return Ok(me);
    }
    let me = super::me(key).await?;
    remember(ctx, key, &me);
    Ok(me)
}

/// Sees to it that git has an author in the folder `at`; `false` when it has none and nobody is
/// signed in. The first time needs GitHub, later ones do not. It is kept for all repositories, so
/// commits of the terminal and of the coding agent have it too.
pub async fn author(ctx: &Ctx, at: &Path, key: &str) -> Result<bool, String> {
    let o = plain(at, &["config", "--get-regexp", r"^user\."]).await?;
    let found = found_in(&o.out);
    let ours = settings::get(&ctx.db, &ctx.owner_id, OURS).ok().flatten();
    let own = !found.email.is_empty() && !found.name.is_empty();
    if own && ours.as_deref() != Some(&found.email) {
        return Ok(true);
    }
    if key.is_empty() {
        return Ok(!found.email.is_empty());
    }
    let me = match me(ctx, key).await {
        Ok(me) => me,
        // Whoever is known already is good enough while GitHub cannot be asked.
        Err(_) if !found.email.is_empty() => return Ok(true),
        Err(e) if e == text::NO_NETWORK => return Err(text::NAME_OFFLINE.into()),
        Err(e) => return Err(e),
    };
    let place = if found.strict { "--local" } else { "--global" };
    match step(&found, ours.as_deref(), Some(&me)) {
        Step::Keep => {}
        Step::Name => write(at, place, Some(me.shown()), "").await?,
        Step::Both => {
            let email = me.email();
            write(at, place, Some(me.shown()), &email).await?;
            let _ = settings::set(&ctx.db, &ctx.owner_id, OURS, &email);
        }
    }
    Ok(true)
}

/// A name and an address without any account, from the name in the profile.
fn plain_author(name: &str) -> (String, String) {
    let name = name.trim();
    let short: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_lowercase();
    let or = |s: &str, other: &str| if s.is_empty() { other } else { s }.to_string();
    (or(name, "Me"), format!("{}@aureo.local", or(&short, "me")))
}

/// Gives git an author for somebody who is not signed in. A later sign-in takes its place, as
/// the address counts as this app's own.
pub async fn alone(ctx: &Ctx, at: &Path) -> Result<(), String> {
    let o = plain(at, &["config", "--get-regexp", r"^user\."]).await?;
    let found = found_in(&o.out);
    if !found.email.is_empty() {
        return Ok(());
    }
    let name = settings::get(&ctx.db, &ctx.owner_id, KEY_NAME);
    let (name, email) = plain_author(&name.ok().flatten().unwrap_or_default());
    let place = if found.strict { "--local" } else { "--global" };
    let new = found.name.is_empty().then_some(name.as_str());
    write(at, place, new, &email).await?;
    let _ = settings::set(&ctx.db, &ctx.owner_id, OURS, &email);
    Ok(())
}

/// Does the same outside of a repository, ahead of the first commit wherever it is made. What
/// goes wrong is told when somebody commits.
pub async fn settle(ctx: &Ctx) {
    if !machine::ready() {
        return;
    }
    let key = account::current(ctx).await;
    if !key.is_empty() {
        let _ = author(ctx, &machine::home(), &key).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn me(login: &str) -> Me {
        let v = json!({"login": login, "id": 7, "name": null, "email": "private@example.com"});
        Me::of(&v).expect("me")
    }

    #[test]
    fn without_an_account_the_profile_gives_the_name() {
        let of = |n: &str| plain_author(n);
        assert_eq!(
            of(" Ann Lee "),
            ("Ann Lee".into(), "annlee@aureo.local".into())
        );
        assert_eq!(of(""), ("Me".into(), "me@aureo.local".into()));
        // The first sign-in replaces it.
        let found = found_in("user.name Ann Lee\nuser.email annlee@aureo.local\n");
        let ann = me("ann");
        assert_eq!(
            step(&found, Some("annlee@aureo.local"), Some(&ann)),
            Step::Both
        );
    }

    #[test]
    fn the_private_address_is_never_used() {
        let m = me("octo");
        assert_eq!(m.shown(), "octo");
        assert_eq!(m.email(), "7+octo@users.noreply.github.com");
        let v = json!({"login": "octo", "id": 7, "name": " Octo Cat "});
        assert_eq!(Me::of(&v).expect("me").shown(), "Octo Cat");
        assert_eq!(Me::of(&json!({"message": "x"})), None);
    }

    #[test]
    fn an_author_of_the_person_stays() {
        let f = found_in("user.name Ann Lee\nuser.email a@b.c\nuser.useconfigonly true\n");
        assert_eq!(
            (f.name.as_str(), f.email.as_str(), f.strict),
            ("Ann Lee", "a@b.c", true)
        );
        let (octo, other) = (me("octo"), me("other"));
        assert_eq!(step(&f, None, Some(&octo)), Step::Keep);
        assert_eq!(step(&f, Some(&octo.email()), Some(&other)), Step::Keep);
        // One the app wrote follows the account.
        let mine = Found {
            name: "octo".into(),
            email: octo.email(),
            strict: false,
        };
        assert_eq!(step(&mine, Some(&octo.email()), Some(&octo)), Step::Keep);
        assert_eq!(step(&mine, Some(&octo.email()), Some(&other)), Step::Both);
        assert_eq!(step(&mine, None, Some(&other)), Step::Keep);
        assert_eq!(step(&found_in(""), None, Some(&octo)), Step::Both);
        let half = found_in("user.email a@b.c\n");
        assert_eq!(step(&half, None, Some(&octo)), Step::Name);
    }

    #[cfg(not(target_os = "android"))]
    #[tokio::test]
    async fn git_is_told_once() {
        let dir = std::env::temp_dir().join(format!("aureo-who-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        plain(&dir, &["init", "-q"]).await.expect("init");
        let m = me("octo");
        write(&dir, "--local", Some(m.shown()), &m.email())
            .await
            .expect("write");
        let o = plain(&dir, &["config", "--local", "--get-regexp", r"^user\."])
            .await
            .expect("read");
        let f = found_in(&o.out);
        assert_eq!((f.name, f.email), ("octo".into(), m.email()));
        std::fs::remove_dir_all(dir).ok();
    }
}
