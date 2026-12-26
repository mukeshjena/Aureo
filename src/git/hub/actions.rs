//! GitHub Actions: how the last runs went, why one failed, and the files they made. A phone can
//! have built there what it cannot build itself.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

use super::{call, send, API};
use crate::git::strings as text;

/// Runs listed.
const LISTED: usize = 12;
/// Letters of a log passed on, and of what stands before the first error.
const LOG: usize = 9_000;
const BEFORE: usize = 2_500;
/// Largest file that is fetched.
const LARGE: usize = 400 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Going,
    Good,
    Bad,
    /// Cancelled or left out.
    Quiet,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: u64,
    pub name: String,
    pub title: String,
    pub branch: String,
    pub url: String,
    pub state: State,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub id: u64,
    pub name: String,
    pub size: u64,
}

fn run_of(v: &Value) -> Option<Run> {
    let of = |key: &str| v[key].as_str().unwrap_or_default().to_string();
    let state = match (v["status"].as_str()?, v["conclusion"].as_str()) {
        ("completed", Some("success")) => State::Good,
        ("completed", Some("failure" | "timed_out" | "startup_failure")) => State::Bad,
        ("completed", _) => State::Quiet,
        _ => State::Going,
    };
    Some(Run {
        id: v["id"].as_u64()?,
        name: of("name"),
        title: of("display_title"),
        branch: of("head_branch"),
        url: v["html_url"]
            .as_str()
            .filter(|u| u.starts_with("https://"))?
            .into(),
        state,
    })
}

pub async fn runs(token: &str, repo: &str) -> Result<Vec<Run>, String> {
    let v = call(
        token,
        &format!("/repos/{repo}/actions/runs?per_page={LISTED}"),
        None,
    )
    .await?;
    let all = v["workflow_runs"].as_array().into_iter().flatten();
    Ok(all.filter_map(run_of).collect())
}

/// A line of a log without its time and its colours.
fn bare(line: &str) -> String {
    let line = match line.split_once("Z ") {
        Some((time, rest)) if time.len() < 32 && time.contains('T') => rest,
        _ => line,
    };
    crate::agent::shell::plain(line.as_bytes())
}

/// The part of a log around its first errors.
fn telling(log: &str) -> String {
    let lines: Vec<String> = log.lines().map(bare).collect();
    let whole = lines.join("\n");
    let end = whole.find("##[error]").unwrap_or(whole.len());
    let mut from = end.saturating_sub(BEFORE.max(LOG.saturating_sub(whole.len() - end)));
    while !whole.is_char_boundary(from) {
        from += 1;
    }
    whole[from..].chars().take(LOG).collect()
}

/// Why a run failed: its broken steps and what they printed.
pub async fn why(token: &str, repo: &str, run: u64) -> Result<String, String> {
    let v = call(
        token,
        &format!("/repos/{repo}/actions/runs/{run}/jobs?per_page=50"),
        None,
    )
    .await?;
    let all = v["jobs"].as_array().into_iter().flatten();
    let bad = all.filter(|j| {
        j["conclusion"]
            .as_str()
            .is_some_and(|c| c != "success" && c != "skipped")
    });
    let mut out = String::new();
    for job in bad.take(2) {
        let steps = job["steps"].as_array().into_iter().flatten();
        let broken = steps.filter(|s| s["conclusion"] == "failure");
        let broken: Vec<&str> = broken.filter_map(|s| s["name"].as_str()).collect();
        out.push_str(&format!(
            "Job \"{}\", failed step: {}\n",
            job["name"].as_str().unwrap_or_default(),
            broken.join(", ")
        ));
        if let Some(id) = job["id"].as_u64() {
            let log = bytes(token, &format!("/repos/{repo}/actions/jobs/{id}/logs")).await;
            if let Ok(log) = log {
                out.push_str(&telling(&String::from_utf8_lossy(&log)));
                out.push('\n');
            }
        }
    }
    match out.is_empty() {
        true => Err(text::FAILED.into()),
        false => Ok(out),
    }
}

/// A file behind an address of GitHub, which sends on to where it lies. The token goes to
/// GitHub alone: the client drops it on the way to another host.
async fn bytes(token: &str, path: &str) -> Result<Vec<u8>, String> {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(900))
        .user_agent("Aureo")
        .build()
        .map_err(|e| e.to_string())?;
    let ask = http.get(format!("{API}{path}")).bearer_auth(token);
    let answer = ask.send().await.map_err(|_| text::NO_NETWORK.to_string())?;
    if !answer.status().is_success() {
        return Err(super::refusal(answer.status().as_u16(), &Value::Null));
    }
    if answer.content_length().is_some_and(|n| n > LARGE as u64) {
        return Err(text::FILE_LARGE.into());
    }
    let all = answer
        .bytes()
        .await
        .map_err(|_| text::NO_NETWORK.to_string())?;
    Ok(all.to_vec())
}

/// Runs the failed parts once more.
pub async fn again(token: &str, repo: &str, run: u64) -> Result<(), String> {
    let path = format!("/repos/{repo}/actions/runs/{run}/rerun-failed-jobs");
    send(token, "POST", &path, None).await.map(|_| ())
}

pub async fn made(token: &str, repo: &str, run: u64) -> Result<Vec<Made>, String> {
    let v = call(
        token,
        &format!("/repos/{repo}/actions/runs/{run}/artifacts"),
        None,
    )
    .await?;
    let all = v["artifacts"].as_array().into_iter().flatten();
    let of = |a: &Value| {
        Some(Made {
            id: a["id"].as_u64()?,
            name: a["name"].as_str()?.into(),
            size: a["size_in_bytes"].as_u64()?,
        })
    };
    Ok(all
        .filter(|a| a["expired"] != true)
        .filter_map(of)
        .collect())
}

/// Fetches what a run made and unpacks it into `to`; the files, apps first.
pub async fn fetch(
    token: &str,
    repo: &str,
    made: &Made,
    to: &Path,
) -> Result<Vec<PathBuf>, String> {
    let packed = bytes(
        token,
        &format!("/repos/{repo}/actions/artifacts/{}/zip", made.id),
    )
    .await?;
    let to = to.to_path_buf();
    let work = tokio::task::spawn_blocking(move || unpack(&packed, &to));
    work.await.map_err(|e| e.to_string())?
}

/// Only plain files, by their last name: a packed path leads nowhere else.
fn unpack(packed: &[u8], to: &Path) -> Result<Vec<PathBuf>, String> {
    let packed = crate::made::Zip::read_all(packed.to_vec()).ok_or(text::FAILED)?;
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for whole in packed.names() {
        let name = whole
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_string();
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        let file = to.join(&name);
        let body = packed.whole(&whole, LARGE as u64).ok_or(text::FAILED)?;
        std::fs::write(&file, body).map_err(|e| e.to_string())?;
        out.push(file);
    }
    out.sort_by_key(|f| f.extension().is_none_or(|e| e != "apk"));
    Ok(out)
}

/// The file a build in the cloud is described in.
pub const FLOW: &str = ".github/workflows/aureo-apk.yml";
const FLOW_NAME: &str = "aureo-apk.yml";

/// What a project is made with, as far as a build in the cloud is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kit {
    Flutter,
    Expo,
    ReactNative,
    Gradle,
}

pub fn kit(dir: &Path) -> Option<Kit> {
    if dir.join("pubspec.yaml").is_file() {
        return Some(Kit::Flutter);
    }
    if let Ok(p) = std::fs::read_to_string(dir.join("package.json")) {
        if p.contains("\"expo\"") {
            return Some(Kit::Expo);
        }
        if p.contains("\"react-native\"") && dir.join("android").is_dir() {
            return Some(Kit::ReactNative);
        }
        return None;
    }
    let gradle = ["settings.gradle.kts", "settings.gradle"];
    gradle
        .iter()
        .any(|f| dir.join(f).is_file())
        .then_some(Kit::Gradle)
}

/// The workflow for one kind of project.
pub fn flow(kit: Kit) -> String {
    let node = "      - uses: actions/setup-node@v4\n        with: { node-version: 22 }\n      - run: npm ci || npm install\n";
    let release = "      - run: chmod +x gradlew && ./gradlew assembleRelease --no-daemon\n        working-directory: android\n";
    let steps = match kit {
        Kit::Flutter => "      - uses: subosito/flutter-action@v2\n        with: { channel: stable }\n      - run: flutter pub get\n      - run: flutter build apk --release\n".to_string(),
        Kit::Expo => format!("{node}      - run: npx expo prebuild -p android --no-install\n{release}"),
        Kit::ReactNative => format!("{node}{release}"),
        Kit::Gradle => "      - uses: gradle/actions/setup-gradle@v4\n      - run: if [ -f gradlew ]; then chmod +x gradlew && ./gradlew assembleRelease; else gradle assembleRelease; fi\n".to_string(),
    };
    format!(
        "# Builds the Android app on GitHub. Made by Aureo; it can be changed like any other file.\n\
name: Android app\non:\n  workflow_dispatch:\n  push:\n    paths: ['{FLOW}']\npermissions:\n  contents: read\n\
jobs:\n  apk:\n    runs-on: ubuntu-latest\n    timeout-minutes: 45\n    steps:\n      - uses: actions/checkout@v4\n\
      - uses: actions/setup-java@v4\n        with: {{ distribution: temurin, java-version: 17 }}\n{steps}\
      - uses: actions/upload-artifact@v4\n        with:\n          name: apk\n          path: '**/build/**/*.apk'\n          if-no-files-found: error\n"
    )
}

/// Starts the build of a branch that already has the workflow.
pub async fn build(token: &str, repo: &str, branch: &str) -> Result<(), String> {
    let path = format!("/repos/{repo}/actions/workflows/{FLOW_NAME}/dispatches");
    send(token, "POST", &path, Some(json!({ "ref": branch })))
        .await
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_and_logs_are_read() {
        let v = |status: &str, end: Value| {
            json!({"id": 1, "name": "CI", "display_title": "t", "head_branch": "main",
            "html_url": "https://github.com/a/b/actions/runs/1", "status": status, "conclusion": end})
        };
        let state = |s, e| run_of(&v(s, e)).expect("run").state;
        assert_eq!(state("in_progress", Value::Null), State::Going);
        assert_eq!(state("completed", json!("failure")), State::Bad);
        assert_eq!(state("completed", json!("cancelled")), State::Quiet);
        let log = format!(
            "{}2026-01-01T10:00:00.1Z cause\n2026-01-01T10:00:00.2Z ##[error]Process ended\n",
            "2026-01-01T10:00:00.0Z noise\n".repeat(2000)
        );
        let part = telling(&log);
        assert!(
            part.contains("cause\n##[error]Process")
                && part.len() < LOG + 10
                && !part.contains("10:00:00")
        );
        assert_eq!(telling("only é"), "only é");
    }

    #[test]
    fn each_kind_of_project_has_its_workflow() {
        for k in [Kit::Flutter, Kit::Expo, Kit::ReactNative, Kit::Gradle] {
            let f = flow(k);
            assert!(
                f.contains("upload-artifact")
                    && f.contains("workflow_dispatch")
                    && !f.contains("\t"),
                "{f}"
            );
            assert!(f.contains("with: { distribution: temurin"));
        }
        let dir = std::env::temp_dir().join(format!("aureo-kit-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        assert_eq!(kit(&dir), None);
        std::fs::write(dir.join("package.json"), r#"{"dependencies":{"expo":"1"}}"#).expect("file");
        assert_eq!(kit(&dir), Some(Kit::Expo));
        std::fs::remove_dir_all(dir).ok();
    }
}
