//! Looking things up: a web search, or the text of one page.

use std::time::Duration;

use crate::online::tools::text_of;
use crate::online::web::engine::{reader, search};

const PATIENCE: Duration = Duration::from_secs(30);
const NO_TEXT: &str = "That is not a text page";
/// Most of a page that is read.
const MOST: usize = 3_000_000;
/// Parts of a page that hold no text for people.
const SILENT: [&str; 6] = ["script", "style", "svg", "noscript", "template", "head"];
/// Tags that end a line.
const BREAKS: [&str; 17] = [
    "</header>",
    "</footer>",
    "</nav>",
    "</p>",
    "<br",
    "</div>",
    "</li>",
    "</h1>",
    "</h2>",
    "</h3>",
    "</h4>",
    "</tr>",
    "</pre>",
    "</section>",
    "</article>",
    "</table>",
    "</ul>",
];

/// Leaves out everything from `<name` to `</name>`.
fn without(html: &str, name: &str) -> String {
    let (low, open, close) = (
        html.to_ascii_lowercase(),
        format!("<{name}"),
        format!("</{name}>"),
    );
    let (mut out, mut at) = (String::with_capacity(html.len()), 0);
    while let Some(from) = low[at..].find(&open).map(|i| at + i) {
        let whole = low[from + open.len()..].starts_with(|c: char| !c.is_ascii_alphanumeric());
        let end = low[from..].find(&close).map(|i| from + i + close.len());
        let Some(end) = end.filter(|_| whole) else {
            out.push_str(&html[at..from + open.len()]);
            at = from + open.len();
            continue;
        };
        out.push_str(&html[at..from]);
        at = end;
    }
    out.push_str(&html[at..]);
    out
}

/// A page as plain lines.
fn readable(html: &str) -> String {
    let mut page = html.to_string();
    for name in SILENT {
        page = without(&page, name);
    }
    for tag in BREAKS {
        page = page.replace(tag, &format!("\u{1}{tag}"));
    }
    // Line breaks inside code are kept, elsewhere they mean nothing but do no harm.
    let lines: Vec<String> = page
        .split(['\u{1}', '\n'])
        .map(text_of)
        .filter(|l| !l.is_empty())
        .collect();
    lines.join("\n")
}

/// A page with less text than this is drawn by a script and says nothing by itself.
const EMPTY: usize = 200;

/// The text of a page. One that only a browser could show is read by a service instead.
pub async fn page(url: &str) -> Result<String, String> {
    match fetch(url).await {
        Ok((text, true)) if text.chars().count() < EMPTY => {
            Ok(reader::read(url).await.unwrap_or(text))
        }
        Ok((text, _)) => Ok(text),
        Err(e) if e.starts_with(NO_TEXT) => reader::read(url).await.ok_or(e),
        Err(e) => Err(e),
    }
}

/// The text at an address, and whether it was a web page.
async fn fetch(url: &str) -> Result<(String, bool), String> {
    let http = reqwest::Client::builder()
        .timeout(PATIENCE)
        .user_agent("Mozilla/5.0 (compatible; Aureo)")
        .build()
        .map_err(|e| e.to_string())?;
    let mut answer = http
        .get(url)
        .send()
        .await
        .map_err(|e| format!("The page could not be opened: {}", e.without_url()))?;
    if !answer.status().is_success() {
        return Err(format!("The page answered {}", answer.status()));
    }
    let kind = answer
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/html")
        .to_lowercase();
    if !["text", "json", "xml", "javascript"]
        .iter()
        .any(|k| kind.contains(k))
    {
        return Err(format!("{NO_TEXT} ({kind})"));
    }
    let mut body = Vec::new();
    while let Ok(Some(part)) = answer.chunk().await {
        body.extend_from_slice(&part);
        if body.len() > MOST {
            break;
        }
    }
    let body = String::from_utf8_lossy(&body);
    let html = kind.contains("html");
    let text = if html {
        readable(&body)
    } else {
        body.into_owned()
    };
    Ok((text, html))
}

/// The answer to `query`: the page when it is an address, otherwise what a search finds.
pub async fn look_up(query: &str) -> Result<String, String> {
    if query.starts_with("http://") || query.starts_with("https://") {
        return page(query).await;
    }
    let hits = search(query).await?.hits;
    if hits.is_empty() {
        return Err("The web search returned nothing".to_string());
    }
    let list = hits
        .iter()
        .map(|(title, url, extract)| format!("{title}\n{url}\n{extract}"));
    Ok(list.collect::<Vec<_>>().join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_become_plain_lines() {
        let html = "<html><head><title>x</title></head><body><header>Top</header><script>var a = '<p>';</script>\
<h1>Title</h1><p>One &amp; two</p><ul><li>a<li>b</li></ul></body></html>";
        assert_eq!(readable(html), "Top\nTitle\nOne & two\nab");
        assert_eq!(without("<STYLE>a</STYLE>b", "style"), "b");
    }
}
