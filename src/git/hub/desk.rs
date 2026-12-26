//! What waits on GitHub: open issues and open pull requests, for reading, for the coding agent
//! and for merging.

use serde_json::{json, Value};

use super::{call, send};
use crate::git::strings as text;

const LISTED: usize = 40;
/// Letters of an issue and of a change passed on.
const WORDS: usize = 8_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub number: u64,
    pub title: String,
    pub words: String,
    pub by: String,
    pub url: String,
    pub labels: Vec<String>,
    pub comments: u64,
    /// Of a pull request: its branch, and whether it is still a draft.
    pub branch: Option<(String, bool)>,
}

fn item(v: &Value) -> Option<Item> {
    let labels = v["labels"].as_array().into_iter().flatten();
    Some(Item {
        number: v["number"].as_u64()?,
        title: v["title"].as_str()?.into(),
        words: v["body"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(WORDS)
            .collect(),
        by: v["user"]["login"].as_str().unwrap_or_default().into(),
        url: v["html_url"]
            .as_str()
            .filter(|u| u.starts_with("https://"))?
            .into(),
        labels: labels
            .filter_map(|l| l["name"].as_str())
            .map(str::to_string)
            .collect(),
        comments: v["comments"].as_u64().unwrap_or_default(),
        branch: v["head"]["ref"]
            .as_str()
            .map(|b| (b.to_string(), v["draft"] == true)),
    })
}

/// Open issues. GitHub counts pull requests among them; those have a list of their own.
pub async fn issues(token: &str, repo: &str) -> Result<Vec<Item>, String> {
    let v = call(
        token,
        &format!("/repos/{repo}/issues?state=open&per_page={LISTED}"),
        None,
    )
    .await?;
    let all = v.as_array().into_iter().flatten();
    Ok(all
        .filter(|i| i["pull_request"].is_null())
        .filter_map(item)
        .collect())
}

pub async fn pulls(token: &str, repo: &str) -> Result<Vec<Item>, String> {
    let v = call(
        token,
        &format!("/repos/{repo}/pulls?state=open&per_page={LISTED}"),
        None,
    )
    .await?;
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .filter_map(item)
        .collect())
}

/// What was answered to an issue, the oldest first.
pub async fn talk(token: &str, repo: &str, number: u64) -> Result<String, String> {
    let v = call(
        token,
        &format!("/repos/{repo}/issues/{number}/comments?per_page=30"),
        None,
    )
    .await?;
    let one = |c: &Value| {
        let by = c["user"]["login"].as_str().unwrap_or_default();
        let words: String = c["body"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(1_500)
            .collect();
        format!("{by}: {words}")
    };
    let all: Vec<String> = v.as_array().into_iter().flatten().map(one).collect();
    Ok(all.join("\n\n"))
}

/// The files a pull request changes, as (name, changed lines).
pub async fn files(token: &str, repo: &str, number: u64) -> Result<Vec<(String, String)>, String> {
    let v = call(
        token,
        &format!("/repos/{repo}/pulls/{number}/files?per_page=60"),
        None,
    )
    .await?;
    let one = |f: &Value| {
        let patch = f["patch"].as_str().unwrap_or_default();
        Some((f["filename"].as_str()?.to_string(), patch.to_string()))
    };
    Ok(v.as_array().into_iter().flatten().filter_map(one).collect())
}

pub async fn merge(token: &str, repo: &str, number: u64) -> Result<(), String> {
    let path = format!("/repos/{repo}/pulls/{number}/merge");
    send(token, "PUT", &path, Some(json!({}))).await.map(|_| ())
}

/// Leaves a word under an issue or a pull request.
pub async fn say(token: &str, repo: &str, number: u64, words: &str) -> Result<(), String> {
    let path = format!("/repos/{repo}/issues/{number}/comments");
    send(token, "POST", &path, Some(json!({ "body": words })))
        .await
        .map(|_| ())
}

/// Text of other people inside a request, marked as what it is.
fn quoted(words: &str) -> String {
    let lines: Vec<String> = words.lines().map(|l| format!("> {l}")).collect();
    lines.join("\n")
}

/// The request for the coding agent to do what an issue asks for.
pub fn task(i: &Item, talk: &str) -> String {
    let mut out = format!(
        "{} #{}: {}\n\n{}",
        text::DO_ISSUE,
        i.number,
        i.title,
        quoted(&i.words)
    );
    if !talk.is_empty() {
        out.push_str(&format!("\n\nAnswers to it:\n{}", quoted(talk)));
    }
    out + "\n\n" + text::QUOTED
}

/// The request for the coding agent to read a pull request.
pub fn review(i: &Item, files: &[(String, String)]) -> String {
    let mut diff = String::new();
    for (name, patch) in files {
        let room = (WORDS * 5).saturating_sub(diff.len());
        if room < 200 {
            diff.push_str(&format!("\n--- {name} (left out: too much)"));
            continue;
        }
        let patch: String = patch.chars().take(room).collect();
        diff.push_str(&format!("\n--- {name}\n{patch}\n"));
    }
    format!(
        "{} #{}: {}\n\n{}\n\nIts changes:\n```diff{diff}\n```\n\n{}",
        text::DO_REVIEW,
        i.number,
        i.title,
        quoted(&i.words),
        text::QUOTED
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_others_wrote_is_marked_as_theirs() {
        let v = json!({"number": 4, "title": "Crash", "body": "a\nb", "user": {"login": "eve"},
            "html_url": "https://github.com/a/b/issues/4", "labels": [{"name": "bug"}], "comments": 2});
        let i = item(&v).expect("item");
        assert_eq!(
            (i.labels.as_slice(), i.branch.as_ref()),
            (["bug".to_string()].as_slice(), None)
        );
        let t = task(&i, "eve: more");
        assert!(t.contains("> a\n> b") && t.contains("> eve: more") && t.ends_with(text::QUOTED));
        let r = review(
            &i,
            &[
                ("x.rs".into(), "+1".into()),
                ("y".into(), "é".repeat(90_000)),
                ("z".into(), "+".into()),
            ],
        );
        assert!(r.contains("--- x.rs\n+1") && r.contains("z (left out"));
    }
}
