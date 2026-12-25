//! One search at one service: how it is asked, and what its answer means.

use std::time::Duration;

use serde_json::{json, Value};

use super::keys::{Door, Service};
use super::own::{call, find, strings as text};
use super::rest::{self, How};
use crate::online::tools::{self, text_of, Hit};

const TAVILY: &str = "https://api.tavily.com/search";
const BRAVE: &str = "https://api.search.brave.com/res/v1/web/search";
const TINYFISH: &str = "https://api.search.tinyfish.ai";
const KEENABLE: &str = "https://api.keenable.ai/v1/search";
/// Keenable wants to know what kind of program asks without a key.
pub const PROGRAM: (&str, &str) = ("X-Keenable-Title", "AI chat app");
/// A service that takes longer is passed over, so a search never hangs.
const PATIENCE: Duration = Duration::from_secs(9);
/// Characters kept of what a service says about a page.
const WORDS: usize = 900;
/// Most of an answer that is taken, in bytes, and of what it says about a refusal.
const MOST: usize = 3_000_000;
const REASON: usize = 160;
/// Names of the day of a page.
pub const DAYS: [&str; 6] = [
    "date",
    "published_at",
    "published_date",
    "publishedDate",
    "publishedAt",
    "age",
];
/// Lately, for a search about news.
const LATELY: &str = "7d";

#[derive(Debug)]
pub enum Told {
    Hits(Vec<Hit>),
    /// It takes no more searches for now, and why in words.
    Refused(How, &'static str),
    /// This search went wrong; the next one may work. The words never hold a key.
    Failed(String),
}

/// The connections: a common one, and one that takes a key nowhere else.
pub struct Net {
    pub plain: reqwest::Client,
    careful: reqwest::Client,
}

impl Net {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            plain: tools::client(tools::SEARCH_TIMEOUT)?,
            careful: tools::careful(tools::SEARCH_TIMEOUT)?,
        })
    }
}

/// One result as the rest of the app knows it. `tags` says that the words are HTML.
pub fn hit(title: &str, url: &str, words: &str, day: Option<&str>, tags: bool) -> Hit {
    let words = if tags {
        text_of(words)
    } else {
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let words: String = words.chars().take(WORDS).collect();
    let words = match day {
        // Of a full time only the day.
        Some(d) if d.get(10..11) == Some("T") => format!("({}) {words}", &d[..10]),
        Some(d) => format!("({d}) {words}"),
        None => words,
    };
    (text_of(title), url.to_string(), words)
}

/// Results in the answer of a service: a list of things with a title, an address and words.
fn read(answer: &Value, list: &str, words: &str) -> Vec<Hit> {
    let rows = answer.pointer(list).and_then(Value::as_array);
    let rows = rows.into_iter().flatten().filter_map(|r| {
        let text = |name: &str| r.get(name).and_then(Value::as_str);
        let url = text("url").filter(|u| u.starts_with("http"))?;
        let title = text("title").unwrap_or(url);
        let said = text(words).unwrap_or_default();
        let day = DAYS.iter().find_map(|n| text(n));
        // Only Brave marks words with tags; elsewhere a `<` is part of the text.
        Some(hit(title, url, said, day, words == "description"))
    });
    rows.take(tools::RESULTS).collect()
}

fn request(
    http: &reqwest::Client,
    door: &Door,
    query: &str,
    news: bool,
) -> reqwest::RequestBuilder {
    let key = door.key.as_str();
    match door.service {
        Service::Keenable | Service::Open => {
            let mut body = json!({ "query": query, "max_results": tools::RESULTS });
            if news {
                body["published_after"] = LATELY.into();
            }
            let call = match key {
                "" => http
                    .post(format!("{KEENABLE}/public"))
                    .header(PROGRAM.0, PROGRAM.1),
                key => http.post(KEENABLE).header("X-API-Key", key),
            };
            call.json(&body)
        }
        Service::TinyFish => {
            let kind = if news { "news" } else { "web" };
            http.get(TINYFISH)
                .header("X-API-Key", key)
                .query(&[("query", query), ("domain_type", kind)])
        }
        Service::Tavily => {
            let topic = if news { "news" } else { "general" };
            let body = json!({ "query": query, "max_results": tools::RESULTS, "topic": topic });
            http.post(TAVILY).bearer_auth(key).json(&body)
        }
        Service::Brave | Service::Duck | Service::Own => http
            .get(BRAVE)
            .header("X-Subscription-Token", key)
            .query(&[("q", query)]),
    }
}

/// What the service itself says about a refusal, short and without the key.
fn reason(body: &Value, key: &str) -> Option<String> {
    const PLACES: [&str; 7] = [
        "/error/message",
        "/detail/error",
        "/errors/0/message",
        "/message",
        "/error",
        "/detail",
        "/errors/0",
    ];
    let said = PLACES.iter().find_map(|p| body.pointer(p)?.as_str())?;
    let said = if key.is_empty() {
        said.to_string()
    } else {
        said.replace(key, "\u{2026}")
    };
    let said: String = text_of(&said).chars().take(REASON).collect();
    // It may show the key in another way, such as with a part of it hidden.
    let shown = |part: &str| !key.is_empty() && said.contains(part);
    let ends = (
        key.get(..8),
        key.len().checked_sub(6).and_then(|n| key.get(n..)),
    );
    let shown = ends.0.is_some_and(shown) || ends.1.is_some_and(shown);
    (!said.is_empty() && !shown).then_some(said)
}

/// Why an answer is no good, in words.
fn failure(status: u16, body: &Value, key: &str) -> String {
    let words = match status {
        300..=399 => text::MOVED.to_string(),
        404 => text::NOT_THERE.to_string(),
        500.. => text::BROKEN.to_string(),
        _ => format!("{} ({status}).", text::NOT_TAKEN),
    };
    match reason(body, key) {
        Some(why) => format!("{words} \u{201c}{why}\u{201d}"),
        None => words,
    }
}

/// The names at the top of an answer that was not understood, to say where the results are.
fn unread(body: &Value) -> String {
    let names = body.as_object().into_iter().flat_map(|o| o.keys());
    let names: Vec<&str> = names.map(String::as_str).take(12).collect();
    match names.is_empty() {
        true => text::NO_LIST.to_string(),
        false => format!("{} {} {}", text::NO_LIST, text::HOLDS, names.join(", ")),
    }
}

/// The answer as JSON, or `None` when it is something else. Too much of it is an error.
async fn body_of(mut answer: reqwest::Response) -> Result<Option<Value>, Told> {
    let mut all = Vec::new();
    loop {
        match answer.chunk().await {
            Ok(Some(part)) if all.len() + part.len() <= MOST => all.extend_from_slice(&part),
            Ok(Some(_)) => return Err(Told::Failed(text::TOO_LARGE.into())),
            Ok(None) => return Ok(serde_json::from_slice(&all).ok()),
            Err(e) => return Err(lost(&e)),
        }
    }
}

/// A slow service gets a short rest; without internet nothing is its fault. The error itself is
/// not shown: it holds the address, which may hold the key.
fn lost(e: &reqwest::Error) -> Told {
    if !e.is_timeout() {
        return Told::Failed(text::NO_ANSWER.into());
    }
    let how = How {
        seconds: 45,
        wrong_key: false,
    };
    Told::Refused(how, text::SLOW)
}

async fn duck(http: &reqwest::Client, query: &str) -> Told {
    let free = tokio::time::timeout(PATIENCE, tools::free(http, query)).await;
    match free {
        Ok((hits, _)) if !hits.is_empty() => Told::Hits(hits),
        Ok((_, Some(status))) => match rest::how(Service::Duck, status, None, &Value::Null) {
            Some(how) => Told::Refused(how, text::LIMIT),
            None => Told::Failed(text::EMPTY.into()),
        },
        Ok(_) => Told::Failed(text::NO_ANSWER.into()),
        Err(_) => Told::Failed(text::SLOW.into()),
    }
}

pub async fn ask(net: &Net, door: &Door, query: &str, news: bool) -> Told {
    if door.service == Service::Duck {
        return duck(&net.plain, query).await;
    }
    let call = match &door.own {
        Some(own) => match call::request(&net.careful, own, &door.key, query) {
            Ok(call) => call,
            Err(why) => return Told::Failed(why.into()),
        },
        None => request(&net.careful, door, query, news),
    };
    let answer = match call.timeout(PATIENCE).send().await {
        Ok(answer) => answer,
        Err(e) => return lost(&e),
    };
    let status = answer.status();
    let after = answer.headers().get("retry-after");
    let after = after.and_then(|v| v.to_str().ok()?.trim().parse().ok());
    let body = match body_of(answer).await {
        Ok(body) => body,
        // A refusal counts, however its words end.
        Err(_) if !status.is_success() => None,
        Err(told) => return told,
    };
    if !status.is_success() {
        let body = body.unwrap_or_default();
        let Some(mut how) = rest::how(door.service, status, after, &body) else {
            return Told::Failed(failure(status.as_u16(), &body, &door.key));
        };
        how.wrong_key &= !door.key.is_empty();
        let why = match status.as_u16() {
            _ if how.wrong_key => text::REFUSED_KEY,
            401 | 403 => text::REFUSED,
            500.. => text::BROKEN,
            _ => text::LIMIT,
        };
        return Told::Refused(how, why);
    }
    let Some(body) = body else {
        return Told::Failed(text::NOT_JSON.into());
    };
    Told::Hits(match (&door.own, door.service) {
        (Some(own), _) => match find::hits(&body, own) {
            Some(hits) => hits,
            None => return Told::Failed(unread(&body)),
        },
        (_, Service::Brave) => read(&body, "/web/results", "description"),
        (_, Service::Tavily) => read(&body, "/results", "content"),
        _ => read(&body, "/results", "snippet"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_all_services_are_read() {
        let tavily = json!({ "results": [{ "title": "A", "url": "https://a.b", "content": "x" }, { "title": "no address" }] });
        assert_eq!(
            read(&tavily, "/results", "content"),
            [("A".into(), "https://a.b".into(), "x".into())]
        );
        let brave = json!({ "web": { "results": [{ "title": "B", "url": "https://b.c", "description": "<strong>y</strong> z" }] } });
        assert_eq!(read(&brave, "/web/results", "description")[0].2, "y z");
        let keen = json!({ "results": [{ "title": "K", "url": "https://k.a", "snippet": "a Vec<T>\nof b", "published_at": "2026-12-20T00:23:56Z" }] });
        assert_eq!(
            read(&keen, "/results", "snippet")[0].2,
            "(2026-12-20) a Vec<T> of b"
        );
        let tiny = json!({ "results": [{ "title": "T", "url": "https://t.f", "snippet": "s", "date": "Nov 22, 2026" }] });
        assert_eq!(read(&tiny, "/results", "snippet")[0].2, "(Nov 22, 2026) s");
        assert!(read(&json!({}), "/results", "content").is_empty());
    }

    #[test]
    fn a_reason_never_shows_the_key() {
        let key = "sk-0123456789abcdef";
        let said = |m: &str| failure(400, &json!({ "message": m }), key);
        assert_eq!(
            said("num is <b>wrong</b>"),
            "It did not accept the search (400). \u{201c}num is wrong\u{201d}"
        );
        for told in [
            "Bad key sk-0123456789abcdef!",
            "Bad key sk-01234********",
            "Bad key ***abcdef",
        ] {
            let said = said(told);
            assert!(
                !said.contains("sk-01234") && !said.contains("abcdef"),
                "{said}"
            );
        }
        assert_eq!(failure(302, &Value::Null, key), text::MOVED);
    }
}
