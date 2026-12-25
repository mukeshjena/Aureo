//! Versions of programs and packages, and answers of programmers.

use serde_json::Value;

use super::{json, without, words};
use crate::online::tools::{text_of, Hit};

const LIVES: &str = "https://endoflife.date/api/";
const ANSWERS: &str = "https://api.stackexchange.com/2.3/search/advanced";
const ASKING: [&str; 34] = [
    "latest",
    "newest",
    "current",
    "stable",
    "version",
    "versions",
    "release",
    "released",
    "releases",
    "date",
    "of",
    "the",
    "what",
    "whats",
    "s",
    "is",
    "which",
    "lts",
    "new",
    "now",
    "today",
    "download",
    "number",
    "a",
    "for",
    "language",
    "framework",
    "package",
    "npm",
    "pip",
    "pypi",
    "crate",
    "cargo",
    "library",
];
/// Names of data sites that differ from what people say.
const SLUGS: [(&str, &str); 9] = [
    ("node", "nodejs"),
    ("node.js", "nodejs"),
    (".net", "dotnet"),
    ("net", "dotnet"),
    ("next.js", "nextjs"),
    ("vue.js", "vue"),
    ("postgres", "postgresql"),
    ("golang", "go"),
    ("java", "oracle-jdk"),
];
/// Words that make a question one about code.
const CODE: [&str; 30] = [
    "code",
    "error",
    "exception",
    "function",
    "compile",
    "compiler",
    "rust",
    "python",
    "java",
    "javascript",
    "typescript",
    "c#",
    "c++",
    "sql",
    "css",
    "html",
    "react",
    "android",
    "kotlin",
    "swift",
    "docker",
    "git",
    "linux",
    "bash",
    "api",
    "regex",
    "php",
    "golang",
    "dotnet",
    "node.js",
];
const ANSWERED: usize = 5;

/// The program whose newest version is asked for.
fn program(words: &[String]) -> Option<String> {
    let has = |any: &[&str]| words.iter().any(|w| any.contains(&w.as_str()));
    if !(has(&["latest", "newest", "current", "stable"])
        && has(&["version", "versions", "release"]))
    {
        return None;
    }
    let left = without(words, &ASKING);
    if !(1..=3).contains(&left.len()) {
        return None;
    }
    let name = left.join("-");
    let known = SLUGS.iter().find(|(said, _)| *said == name);
    Some(known.map_or(name, |(_, slug)| (*slug).to_string())).filter(|n| {
        n.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._".contains(c))
    })
}

/// The newest three lines of a program's versions.
fn lines(v: &Value) -> Option<String> {
    let rows = v.as_array()?.iter().take(3).filter_map(|r| {
        let text = |n: &str| r.get(n).and_then(Value::as_str);
        let cycle = text("cycle")?;
        let mut out = format!("{cycle}: newest is {}", text("latest").unwrap_or(cycle));
        if let Some(day) = text("latestReleaseDate").or_else(|| text("releaseDate")) {
            out.push_str(&format!(" from {day}"));
        }
        if let Some(end) = text("eol") {
            out.push_str(&format!(", supported until {end}"));
        }
        if r.get("lts").is_some_and(|l| l.as_bool() != Some(false)) {
            out.push_str(", long-term support");
        }
        Some(out)
    });
    let rows: Vec<String> = rows.collect();
    (!rows.is_empty()).then(|| rows.join(".\n"))
}

/// A package of one of the shops for code, when the question names the shop.
async fn package(http: &reqwest::Client, words: &[String], name: &str) -> Option<Hit> {
    let has = |any: &[&str]| words.iter().any(|w| any.contains(&w.as_str()));
    let (from, at, page) = if has(&["npm"]) {
        (
            format!("https://registry.npmjs.org/{name}/latest"),
            "/version",
            format!("https://www.npmjs.com/package/{name}"),
        )
    } else if has(&["pip", "pypi"]) {
        (
            format!("https://pypi.org/pypi/{name}/json"),
            "/info/version",
            format!("https://pypi.org/project/{name}/"),
        )
    } else if has(&["crate", "cargo"]) {
        (
            format!("https://crates.io/api/v1/crates/{name}"),
            "/crate/max_stable_version",
            format!("https://crates.io/crates/{name}"),
        )
    } else {
        return None;
    };
    let v = json(http, &from, &[]).await?;
    let version = v.pointer(at)?.as_str()?;
    let text = format!("The newest version of the package {name} is {version}.");
    Some((format!("{name} {version}"), page, text))
}

pub async fn version(http: &reqwest::Client, words: &[String]) -> Option<Hit> {
    let name = program(words)?;
    if let Some(hit) = package(http, words, &name).await {
        return Some(hit);
    }
    let v = json(http, &format!("{LIVES}{name}.json"), &[]).await?;
    let url = format!("https://endoflife.date/{name}");
    Some((format!("Versions of {name}"), url, lines(&v)?))
}

/// Questions on Stack Overflow that are like this one; nothing when it is not about code.
pub async fn programmers(http: &reqwest::Client, query: &str) -> Vec<Hit> {
    if !words(query).iter().any(|w| CODE.contains(&w.as_str())) {
        return Vec::new();
    }
    let asked = [
        ("order", "desc"),
        ("sort", "relevance"),
        ("q", query),
        ("answers", "1"),
        ("site", "stackoverflow"),
        ("filter", "withbody"),
    ];
    let Some(v) = json(http, ANSWERS, &asked).await else {
        return Vec::new();
    };
    let rows = v.get("items").and_then(Value::as_array);
    let rows = rows.into_iter().flatten().take(ANSWERED).filter_map(|r| {
        let text = |n: &str| r.get(n).and_then(Value::as_str);
        let body: String = text_of(text("body")?).chars().take(500).collect();
        Some((text_of(text("title")?), text("link")?.to_string(), body))
    });
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_question_for_a_version_names_a_program() {
        let of = |q: &str| program(&words(q));
        assert_eq!(of("latest Node.js version").as_deref(), Some("nodejs"));
        assert_eq!(
            of("what is the latest stable Rust version 2026").as_deref(),
            Some("rust")
        );
        assert_eq!(of("rust ownership explained"), None);
        assert_eq!(
            of("latest version of the story about the king and queen"),
            None
        );
    }

    #[test]
    fn versions_are_told_in_words() {
        let v = json!([{ "cycle": "1.100", "releaseDate": "2026-11-12", "eol": false, "latest": "1.100.1", "latestReleaseDate": "2026-11-27", "lts": false },
            { "cycle": "24", "eol": "2028-04-30", "latest": "24.9.0", "lts": "2025-10-28" }]);
        assert_eq!(
            lines(&v).unwrap(),
            "1.100: newest is 1.100.1 from 2026-11-27.\n24: newest is 24.9.0, supported until 2028-04-30, long-term support"
        );
        assert_eq!(lines(&json!([])), None);
    }
}
