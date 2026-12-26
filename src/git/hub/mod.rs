//! The GitHub account behind a token: who it is, its repositories, and a new one. The terminal's
//! own `gh` is asked first; without it the app talks to GitHub itself.

pub mod account;
pub mod actions;
pub mod browser;
pub mod desk;
pub mod lab;
pub mod pulls;
pub mod who;

use std::time::Duration;

use serde_json::{json, Value};

use super::run::gh;
use super::strings as text;
use who::Me;

const API: &str = "https://api.github.com";
const FORMAT: &str = "Accept: application/vnd.github+json";
const PATIENCE: Duration = Duration::from_secs(30);
/// Repositories listed at most, the last used first.
const LISTED: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubRepo {
    /// "owner/name".
    pub name: String,
    pub url: String,
    pub private: bool,
    pub about: String,
}

/// What an answer that is not a good one means.
fn refusal(status: u16, v: &Value) -> String {
    let all = v["errors"].as_array().into_iter().flatten();
    let mut said: Vec<&str> = all
        .filter_map(|e| e["message"].as_str().or(e.as_str()))
        .collect();
    said.extend(v["message"].as_str());
    let has = |words: &str| said.iter().any(|s| s.contains(words));
    match status {
        401 => text::BAD_TOKEN.into(),
        403 | 429 if has("rate limit") => text::TOO_OFTEN.into(),
        403 | 404 => text::TOKEN_RIGHTS.into(),
        _ if has("name already exists") => text::NAME_TAKEN.into(),
        _ if has("pull request already exists") => text::PULL_THERE.into(),
        _ if has("No commits between") => text::NOTHING_TO_PULL.into(),
        _ => said.first().copied().unwrap_or(text::FAILED).to_string(),
    }
}

/// The number in "gh: Not Found (HTTP 404)".
fn status_in(said: &str) -> Option<u16> {
    let (_, rest) = said.rsplit_once("HTTP ")?;
    rest.get(..3)?.parse().ok()
}

/// One request, signed with the token.
async fn call(token: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    match by_cli(token, path, body.as_ref()).await {
        Some(end) => end,
        None => by_net(token, path, body).await,
    }
}

/// The request through `gh`; `None` when it is not there or got no answer from GitHub.
async fn by_cli(token: &str, path: &str, body: Option<&Value>) -> Option<Result<Value, String>> {
    let mut words = vec!["api", "--hostname", "github.com", "-H", FORMAT, path];
    if body.is_some() {
        words.extend(["--method", "POST", "--input", "-"]);
    }
    let input = body.map(Value::to_string).unwrap_or_default();
    let o = gh(&words, token, input).await?;
    let v: Option<Value> = serde_json::from_str(&o.out).ok();
    if o.code == 0 {
        return v.map(Ok);
    }
    let status = status_in(&o.err)?;
    Some(Err(refusal(status, &v.unwrap_or_default())))
}

async fn by_net(token: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    let how = if body.is_some() { "POST" } else { "GET" };
    send(token, how, path, body).await
}

/// One request by the app itself, of any kind. One that changes something goes this way alone,
/// so that it is never sent twice.
async fn send(token: &str, how: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    let client = reqwest::Client::builder()
        .timeout(PATIENCE)
        .user_agent("Aureo")
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!("{API}{path}");
    let how = reqwest::Method::from_bytes(how.as_bytes()).map_err(|e| e.to_string())?;
    let ask = client.request(how, url);
    let ask = match &body {
        Some(b) => ask.json(b),
        None => ask,
    };
    let answer = ask
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| text::NO_NETWORK.to_string())?;
    let status = answer.status().as_u16();
    let v: Value = answer.json().await.unwrap_or_default();
    match status {
        200..=299 => Ok(v),
        _ => Err(refusal(status, &v)),
    }
}

/// "owner/name" when the address is one of GitHub.
pub fn hub_repo(url: &str) -> Option<String> {
    let u = url.trim();
    let u = u.split_once("://").map_or(u, |(_, r)| r);
    let u = u.rsplit_once('@').map_or(u, |(_, r)| r);
    let u = u.trim_start_matches("www.");
    let rest = u.strip_prefix("github.com")?.strip_prefix(['/', ':'])?;
    let name = rest.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = name.split('/');
    let whole = parts.next().is_some_and(|o| !o.is_empty())
        && parts.next().is_some_and(|n| !n.is_empty())
        && parts.next().is_none();
    whole.then(|| name.to_string())
}

fn repo_of(v: &Value) -> Option<HubRepo> {
    Some(HubRepo {
        name: v["full_name"].as_str()?.into(),
        url: v["clone_url"].as_str()?.into(),
        private: v["private"].as_bool().unwrap_or(false),
        about: v["description"].as_str().unwrap_or_default().into(),
    })
}

/// The account of the token, which also proves it.
pub async fn me(token: &str) -> Result<Me, String> {
    let v = call(token, "/user", None).await?;
    Me::of(&v).ok_or_else(|| text::FAILED.into())
}

/// The last used repositories. The list is longer than what is kept of a program's output, so
/// `gh` is not asked.
pub async fn repos(token: &str) -> Result<Vec<HubRepo>, String> {
    let v = by_net(
        token,
        &format!("/user/repos?sort=pushed&per_page={LISTED}"),
        None,
    )
    .await?;
    Ok(v.as_array()
        .map(|l| l.iter().filter_map(repo_of).collect())
        .unwrap_or_default())
}

/// Makes an empty repository and returns its address.
pub async fn create(token: &str, name: &str, private: bool) -> Result<String, String> {
    let v = call(
        token,
        "/user/repos",
        Some(json!({"name": name, "private": private})),
    )
    .await?;
    repo_of(&v)
        .map(|r| r.url)
        .ok_or_else(|| text::FAILED.into())
}

/// A name GitHub accepts, made from a project's name.
pub fn hub_name(project: &str) -> String {
    let clean: String = project
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    clean.trim_matches('-').chars().take(90).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_and_names_are_read() {
        let v = json!({"full_name": "me/a", "clone_url": "https://github.com/me/a.git", "private": true, "description": null});
        let r = repo_of(&v).unwrap();
        assert!(r.private && r.about.is_empty() && r.name == "me/a");
        assert_eq!(hub_name(" My Shop! "), "My-Shop");
        for url in [
            "https://github.com/me/shop.git",
            "https://www.github.com/me/shop/",
            "git@github.com:me/shop.git",
            "ssh://git@github.com/me/shop",
        ] {
            assert_eq!(hub_repo(url).as_deref(), Some("me/shop"), "{url}");
        }
        for url in [
            "https://gitlab.com/me/shop",
            "https://github.com/me",
            "C:/x",
        ] {
            assert_eq!(hub_repo(url), None, "{url}");
        }
    }

    #[test]
    fn refusals_are_told_in_plain_words() {
        assert_eq!(status_in("gh: Not Found (HTTP 404)\n"), Some(404));
        assert_eq!(status_in("error connecting to api.github.com"), None);
        let v = json!({"message": "Validation Failed", "errors": [{"message": "name already exists on this account"}]});
        assert_eq!(refusal(422, &v), text::NAME_TAKEN);
        let v = json!({"message": "Validation Failed", "errors": [{"message": "No commits between main and a"}]});
        assert_eq!(refusal(422, &v), text::NOTHING_TO_PULL);
        let v = json!({"message": "Validation Failed", "errors": ["odd"]});
        assert_eq!(refusal(422, &v), "odd");
        assert_eq!(refusal(401, &Value::Null), text::BAD_TOKEN);
        assert_eq!(refusal(500, &Value::Null), text::FAILED);
    }

    /// Publishing against the real GitHub. Run by hand with a token in `AUREO_HUB_TOKEN` and the
    /// name of a repository that does not exist yet in `AUREO_HUB_REPO`; delete it afterwards.
    #[tokio::test]
    #[ignore = "makes a real private repository"]
    async fn a_project_can_be_published() {
        use crate::git::{clone, printed, Repo};
        let token = std::env::var("AUREO_HUB_TOKEN").expect("AUREO_HUB_TOKEN");
        let name = std::env::var("AUREO_HUB_REPO").expect("AUREO_HUB_REPO");
        let base = std::env::temp_dir().join(format!("aureo-hub-{}", uuid::Uuid::new_v4()));
        let (dir, other) = (base.join("work"), base.join("other"));
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(me("not-a-token").await, Err(text::BAD_TOKEN.into()));
        let me = me(&token).await.unwrap().login;
        let r = Repo::init(&dir).await.unwrap();
        r.set_author("Test", "test@example.com").await.unwrap();
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        let s = r.status().await.unwrap();
        r.commit(&s, &s.files, "first").await.unwrap();

        // The same three steps as the Publish button.
        let url = create(&token, &name, true).await.unwrap();
        r.set_remote(&url).await.unwrap();
        r.push(&token).await.unwrap();
        assert_eq!(
            create(&token, &name, true).await,
            Err(text::NAME_TAKEN.into())
        );
        let all = repos(&token).await.unwrap();
        let mine = all.iter().find(|x| x.name == format!("{me}/{name}"));
        assert!(mine.is_some_and(|x| x.private));

        // A second copy sends a change, and the first one receives it.
        clone(&base, &url, "other", &token, |_| {}).await.unwrap();
        let o = Repo::open(&other).await.unwrap().unwrap();
        o.set_author("Test", "test@example.com").await.unwrap();
        std::fs::write(other.join("b.txt"), "two\n").unwrap();
        let s = o.status().await.unwrap();
        o.commit(&s, &s.files, "second").await.unwrap();
        o.push(&token).await.unwrap();
        r.fetch(&token).await.unwrap();
        assert_eq!(r.status().await.unwrap().behind, 1);
        r.pull(&token).await.unwrap();
        assert!(dir.join("b.txt").exists());
        r.tag("v1").await.unwrap();
        r.push_tags(&token).await.unwrap();

        // The token is in no file of the project.
        let kept = std::fs::read_to_string(dir.join(".git/config")).unwrap();
        assert!(!kept.contains(&token) && !printed().join("").contains(&token));
        std::fs::remove_dir_all(base).ok();
    }
}
