//! Pages the app cannot read by itself, such as those that are drawn by a script and PDFs.

use std::time::Duration;

use serde_json::{json, Value};

use super::ask::PROGRAM;
use super::keys::Service;
use super::plan::doors;
use crate::online::tools;

const PAGE: &str = "https://api.keenable.ai/v1/fetch";
const PATIENCE: Duration = Duration::from_secs(20);
const MOST: usize = 40_000;
/// Parts of an address that open something private.
const SECRET: [&str; 7] = [
    "token",
    "key=",
    "sig=",
    "signature",
    "password",
    "secret",
    "auth",
];

/// True for an address anybody can open: nothing in the home network, and no secret in it.
fn is_public(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    let (host, path) = rest.split_once(['/', '?', '#']).unwrap_or((rest, ""));
    let path = path.to_lowercase();
    outside(host) && !SECRET.iter().any(|s| path.contains(s))
}

/// True for the name of a computer on the internet, not for a number or one in the home network.
pub fn outside(host: &str) -> bool {
    let ending = host.rsplit('.').next().unwrap_or_default();
    let named = host.contains('.') && ending.chars().all(|c| c.is_ascii_alphabetic());
    named && !["local", "lan", "internal", "home", "localhost"].contains(&ending)
}

/// The text of a page, read by a service. Nothing when the page is private or it fails.
pub async fn read(url: &str) -> Option<String> {
    if !is_public(url) {
        return None;
    }
    let http = tools::client(PATIENCE).ok()?;
    let own = doors()
        .into_iter()
        .find(|d| d.service == Service::Keenable && !super::rest::rests(d));
    let call = match own {
        Some(door) => http.post(PAGE).header("X-API-Key", door.key),
        None => http
            .post(format!("{PAGE}/public"))
            .header(PROGRAM.0, PROGRAM.1),
    };
    let body = json!({ "urls": [url], "content": { "max_chars": MOST } });
    let answer = call.json(&body).send().await.ok()?;
    let answer: Value = answer.error_for_status().ok()?.json().await.ok()?;
    let text = answer.pointer("/results/0/content")?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::is_public;

    #[test]
    fn private_addresses_stay_on_the_phone() {
        assert!(is_public("https://a.example.com/x?page=2") && is_public("http://rust-lang.org"));
        for url in [
            "http://localhost:3000/",
            "http://192.168.1.4/x",
            "http://printer.local/",
            "https://a.com/doc?token=1",
            "https://me:pw@a.com:80/",
            "ftp://a.com",
        ] {
            assert!(!is_public(url), "{url}");
        }
    }
}
