//! Questions that an open data site answers better than a search: weather, money, versions.
//! They are asked at the same time as the search, and their answer is live.

mod code;
mod money;
mod weather;

use std::time::Duration;

use serde_json::Value;

use crate::online::tools::Hit;

pub use code::programmers;

/// A data site that takes longer is left out; the search goes on without it.
const PATIENCE: Duration = Duration::from_secs(6);

/// The words of a question in small letters; `node.js` and `c#` stay whole.
fn words(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || ".+#-".contains(c)))
        .map(|w| w.trim_matches(['.', '-']).to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

/// `words` without what only asks.
fn without<'a>(words: &'a [String], asking: &[&str]) -> Vec<&'a str> {
    let kept = words.iter().map(String::as_str);
    kept.filter(|w| !asking.contains(w) && !w.chars().all(|c| c.is_ascii_digit()))
        .collect()
}

async fn json(http: &reqwest::Client, url: &str, query: &[(&str, &str)]) -> Option<Value> {
    let call = http.get(url).query(query).timeout(PATIENCE);
    let answer = call.send().await.ok()?.error_for_status().ok()?;
    answer.json().await.ok()
}

/// Live data that answers the question, usually nothing.
pub async fn live(http: &reqwest::Client, query: &str) -> Vec<Hit> {
    let words = words(query);
    let (sky, money, version) = tokio::join!(
        weather::ask(http, &words),
        money::ask(http, &words),
        code::version(http, &words),
    );
    [sky, money, version].into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_whole() {
        assert_eq!(
            words("Latest Node.js version?"),
            ["latest", "node.js", "version"]
        );
        assert_eq!(
            without(&words("weather in New York 2026"), &["weather", "in"]),
            ["new", "york"]
        );
    }
}
