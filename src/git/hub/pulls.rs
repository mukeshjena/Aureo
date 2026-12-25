//! Pull requests: whether a branch has one, and a new one.

use serde_json::{json, Value};

use super::call;
use crate::git::strings as text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    pub number: u64,
    pub title: String,
    pub url: String,
}

/// Where the pull request of a branch goes. That of a copy of somebody's repository goes to
/// the original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aim {
    /// "owner/name" of the repository that gets it.
    pub repo: String,
    pub base: String,
    /// "owner:branch".
    head: String,
}

/// What the app knows about the pull request of a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// It is the main branch, which has none.
    Main,
    None(Aim),
    Open(Pull),
}

fn aim_of(v: &Value, branch: &str) -> Option<Aim> {
    if v["default_branch"].as_str()? == branch {
        return None;
    }
    let to = match v["fork"].as_bool() {
        Some(true) if v["parent"].is_object() => &v["parent"],
        _ => v,
    };
    Some(Aim {
        repo: to["full_name"].as_str()?.into(),
        base: to["default_branch"].as_str()?.into(),
        head: format!("{}:{branch}", v["owner"]["login"].as_str()?),
    })
}

fn pull_of(v: &Value) -> Option<Pull> {
    Some(Pull {
        number: v["number"].as_u64()?,
        title: v["title"].as_str().unwrap_or_default().into(),
        url: v["html_url"]
            .as_str()
            .filter(|u| u.starts_with("https://"))?
            .into(),
    })
}

/// A word as part of an address; branches may hold any of its special signs.
fn escaped(word: &str) -> String {
    word.bytes().fold(String::new(), |mut all, b| {
        match b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            true => all.push(char::from(b)),
            false => all.push_str(&format!("%{b:02X}")),
        }
        all
    })
}

async fn open(token: &str, aim: &Aim) -> Result<Option<Pull>, String> {
    let (repo, head) = (&aim.repo, escaped(&aim.head));
    let path = format!("/repos/{repo}/pulls?state=open&per_page=1&head={head}");
    let v = call(token, &path, None).await?;
    Ok(v.as_array().and_then(|l| l.first()).and_then(pull_of))
}

/// How `branch` of "owner/name" stands.
pub async fn state(token: &str, repo: &str, branch: &str) -> Result<State, String> {
    let v = call(token, &format!("/repos/{repo}"), None).await?;
    let Some(aim) = aim_of(&v, branch) else {
        return Ok(State::Main);
    };
    Ok(match open(token, &aim).await? {
        Some(p) => State::Open(p),
        None => State::None(aim),
    })
}

/// Makes a pull request. One that somebody else made meanwhile is as good.
pub async fn create(token: &str, aim: &Aim, title: &str, words: &str) -> Result<Pull, String> {
    let body = json!({"title": title, "body": words, "head": aim.head, "base": aim.base});
    match call(token, &format!("/repos/{}/pulls", aim.repo), Some(body)).await {
        Ok(v) => pull_of(&v).ok_or_else(|| text::FAILED.into()),
        Err(e) if e == text::PULL_THERE => open(token, aim).await?.ok_or(e),
        Err(e) => Err(e),
    }
}

/// Title and words to begin with: those of the only commit, or the branch's name and a list.
pub fn draft(branch: &str, commits: &[(String, String)]) -> (String, String) {
    if let [(subject, body)] = commits {
        return (subject.clone(), body.clone());
    }
    let last = branch.rsplit('/').next().unwrap_or(branch);
    let spaced = last.replace(['-', '_'], " ");
    let mut letters = spaced.trim().chars();
    let title = match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => branch.to_string(),
    };
    let list: Vec<String> = commits
        .iter()
        .rev()
        .map(|(subject, _)| format!("- {subject}"))
        .collect();
    (title, list.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_aims_at_the_original() {
        let own = json!({"full_name": "me/a", "default_branch": "main", "fork": false, "owner": {"login": "me"}});
        assert_eq!(aim_of(&own, "main"), None);
        let aim = aim_of(&own, "fix/x").expect("aim");
        assert_eq!(
            (aim.repo.as_str(), aim.base.as_str(), aim.head.as_str()),
            ("me/a", "main", "me:fix/x")
        );
        let fork = json!({"full_name": "me/a", "default_branch": "main", "fork": true, "owner": {"login": "me"},
            "parent": {"full_name": "they/a", "default_branch": "dev"}});
        let aim = aim_of(&fork, "x").expect("aim");
        assert_eq!(
            (aim.repo.as_str(), aim.base.as_str(), aim.head.as_str()),
            ("they/a", "dev", "me:x")
        );
    }

    #[test]
    fn answers_and_first_words() {
        let v = json!({"number": 3, "title": "T", "html_url": "https://github.com/me/a/pull/3"});
        assert_eq!(pull_of(&v).map(|p| p.number), Some(3));
        assert_eq!(
            pull_of(&json!({"number": 3, "html_url": "file:///x"})),
            None
        );
        assert_eq!(escaped("me:fix/a b#1"), "me%3Afix%2Fa%20b%231");
        let c = |s: &str, b: &str| (s.to_string(), b.to_string());
        assert_eq!(draft("x", &[c("Add login", "why")]), c("Add login", "why"));
        assert_eq!(
            draft("feat/dark-mode", &[c("two", ""), c("one", "")]),
            c("Dark mode", "- one\n- two")
        );
        assert_eq!(draft("feat/x", &[]), c("X", ""));
    }
}
