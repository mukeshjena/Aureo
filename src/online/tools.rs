//! Web search from the phone without a key, and what its requests share.

use std::time::Duration;

use serde_json::Value;

const SEARCH_URL: &str = "https://lite.duckduckgo.com/lite/";
/// The same search with another page, for when the small one does not answer.
const WIDE_URL: &str = "https://html.duckduckgo.com/html/";
const FALLBACK_URL: &str = "https://en.wikipedia.org/w/api.php";
const AGENT: &str = "Mozilla/5.0 (Linux; Android 14) Mobile Safari";
pub const RESULTS: usize = 10;
pub const QUERY_CHARS: usize = 300;
pub const SEARCH_TIMEOUT: Duration = Duration::from_secs(25);

/// (title, address, extract)
pub type Hit = (String, String, String);

pub fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    let made = reqwest::Client::builder().timeout(timeout);
    made.user_agent(AGENT).build().map_err(|e| e.to_string())
}

/// One for requests that carry a key: it follows an answer that sends on only within the same
/// host, and never from a safe connection to an open one.
pub fn careful(timeout: Duration) -> Result<reqwest::Client, String> {
    let same = reqwest::redirect::Policy::custom(|to| {
        let (new, old) = (to.url(), to.previous().last());
        let near = old.is_some_and(|old| {
            let safer = old.scheme() == "http" && new.scheme() == "https";
            let port = new.port_or_known_default() == old.port_or_known_default();
            new.host_str() == old.host_str() && (safer || (port && new.scheme() == old.scheme()))
        });
        if near && to.previous().len() < 4 {
            to.follow()
        } else {
            to.stop()
        }
    });
    let made = reqwest::Client::builder().timeout(timeout).redirect(same);
    made.user_agent(AGENT).build().map_err(|e| e.to_string())
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| s.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(v) => (out.push(v), i += 3),
            None => (out.push(b[i]), i += 1),
        };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Drops tags and the few entities search pages use.
pub fn text_of(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The address behind a link of the search page.
fn behind(href: &str) -> String {
    let href = href.split('"').next().unwrap_or_default();
    match href.split_once("uddg=") {
        Some((_, u)) => percent_decode(u.split('&').next().unwrap_or_default()),
        None => href.to_string(),
    }
}

/// Adverts point back at the search engine itself.
fn is_result(url: &str, title: &str) -> bool {
    url.starts_with("http") && !url.contains("duckduckgo.com/y.js") && !title.is_empty()
}

/// The results of the wide page.
fn parse_wide(html: &str) -> Vec<Hit> {
    let parts = html.split("class=\"result__a\"").skip(1);
    let rows = parts.filter_map(|part| {
        let (_, link) = part.split_once("href=\"")?;
        let url = behind(link);
        let title = text_of(link.split_once('>')?.1.split("</a>").next()?);
        let said = part.split_once("class=\"result__snippet\"");
        let said = said.and_then(|(_, s)| s.split_once('>')?.1.split("</a>").next());
        is_result(&url, &title).then(|| (title, url, text_of(said.unwrap_or_default())))
    });
    rows.take(RESULTS).collect()
}

fn parse_results(html: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    // Each result link is followed by its own extract cell.
    let parts: Vec<&str> = html.split("class='result-link'>").collect();
    for pair in parts.windows(2) {
        let (before, after) = (pair[0], pair[1]);
        let Some(href) = before.rsplit_once("href=\"").map(|(_, h)| h) else {
            continue;
        };
        let url = behind(href);
        let title = text_of(after.split("</a>").next().unwrap_or_default());
        let extract = after
            .split_once("class='result-snippet'>")
            .and_then(|(_, s)| s.split("</td>").next())
            .map(text_of)
            .unwrap_or_default();
        if is_result(&url, &title) {
            hits.push((title, url, extract));
        }
        if hits.len() == RESULTS {
            break;
        }
    }
    hits
}

pub async fn encyclopedia(http: &reqwest::Client, query: &str) -> Option<Vec<Hit>> {
    let v: Value = http
        .get(FALLBACK_URL)
        .query(&[
            ("action", "query"),
            ("list", "search"),
            ("format", "json"),
            ("srsearch", query),
        ])
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    let rows = v.pointer("/query/search")?.as_array()?;
    Some(
        rows.iter()
            .take(RESULTS)
            .filter_map(|r| {
                let title = r.get("title")?.as_str()?.to_string();
                let url = format!("https://en.wikipedia.org/wiki/{}", title.replace(' ', "_"));
                let extract = text_of(r.get("snippet")?.as_str()?);
                Some((title, url, extract))
            })
            .collect(),
    )
}

/// The free search pages: their results, and the answer's status when one came. A page that
/// refuses is not asked again at its other address.
pub async fn free(http: &reqwest::Client, query: &str) -> (Vec<Hit>, Option<reqwest::StatusCode>) {
    let mut last = None;
    for url in [SEARCH_URL, WIDE_URL] {
        let Ok(answer) = http.get(url).query(&[("q", query)]).send().await else {
            continue;
        };
        last = Some(answer.status());
        let page = answer.text().await.unwrap_or_default();
        let hits = if url == WIDE_URL {
            parse_wide(&page)
        } else {
            parse_results(&page)
        };
        if !hits.is_empty() || last != Some(reqwest::StatusCode::OK) {
            return (hits, last);
        }
    }
    (Vec::new(), last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_are_read_from_the_search_page() {
        let page = "<a rel=\"nofollow\" href=\"//duckduckgo.com/l/?uddg=https%3A%2F%2Freleases.rs%2F&amp;rut=1\" class='result-link'>Rust &amp; more</a>\n<td class='result-snippet'>\n <b>Rust</b> 1.0 </td>";
        let hits = parse_results(page);
        assert_eq!(
            hits,
            [(
                "Rust & more".to_string(),
                "https://releases.rs/".to_string(),
                "Rust 1.0".to_string()
            )]
        );
        let wide = "<h2><a rel=\"nofollow\" class=\"result__a\" href=\"//duckduckgo.com/l/?uddg=https%3A%2F%2Freleases.rs%2F&amp;rut=1\">Rust &amp; more</a></h2><a class=\"result__snippet\" href=\"x\"><b>Rust</b> 1.0</a>";
        assert_eq!(parse_wide(wide), hits);
    }
}
