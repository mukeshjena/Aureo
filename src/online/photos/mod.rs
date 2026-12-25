//! Free photos for websites, from services the person has a key of.

use std::collections::VecDeque;
use std::sync::{Mutex, RwLock};
use std::time::Duration;

use reqwest::StatusCode;
use serde_json::Value;

use super::tools::careful;
use crate::state::Ctx;

/// The secret that holds the keys, one per line: the name of the service and its key.
pub const KEY: &str = "aureo-photos";
/// Time for one service: its search and the photo itself.
const PATIENCE: Duration = Duration::from_secs(12);
/// Most bytes of a photo, and of the answer to a search.
const HEAVY: usize = 600 * 1024;
const LONG: usize = 2_000_000;
/// Photos in one answer, and answers looked through for one that is new.
const EACH: &str = "3";
const PAGES: usize = 2;
/// Photos remembered, so that a site does not show the same one twice.
const REMEMBERED: usize = 40;
const ABOUT: usize = 200;

const NO_KEY: &str = "No key of a photo service is set. One can be added in Settings, Web search.";
const NOTHING: &str = "No fitting photo was found";
const NO_ANSWER: &str = "The photo service could not be reached";
const SLOW: &str = "The photo service did not answer in time";
const BAD_KEY: &str = "The photo service does not accept this key";
const LIMIT: &str = "The limit of the photo service is reached. Try again later";
const BROKEN: &str = "The photo service gave no usable answer";
const NO_PHOTO: &str = "The photo could not be loaded";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Pexels,
    Pixabay,
}

impl Source {
    /// In the order they are asked.
    pub const ALL: [Self; 2] = [Self::Pexels, Self::Pixabay];

    /// The name it is stored under.
    pub fn id(self) -> &'static str {
        match self {
            Self::Pexels => "pexels",
            Self::Pixabay => "pixabay",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Pexels => "Pexels",
            Self::Pixabay => "Pixabay",
        }
    }

    pub fn named(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    fn address(self) -> &'static str {
        match self {
            Self::Pexels => "https://api.pexels.com/v1/search",
            Self::Pixabay => "https://pixabay.com/api/",
        }
    }
}

pub struct Photo {
    /// A JPEG.
    pub bytes: Vec<u8>,
    /// What it shows, in the words of the service.
    pub about: String,
    /// Who took it.
    pub by: String,
    pub from: &'static str,
}

/// One photo of an answer, not loaded yet.
#[derive(Debug, PartialEq)]
struct Offer {
    id: String,
    /// Its addresses, the best size first.
    urls: Vec<String>,
    about: String,
    by: String,
}

type Keys = Vec<(Source, String)>;
static KEYS: RwLock<Keys> = RwLock::new(Vec::new());
static GIVEN: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// A key that can be sent and stored: one word of plain letters.
fn is_key(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_graphic())
}

/// The keys in the stored text, one for each service, in the order they are asked.
fn listed(stored: &str) -> Keys {
    let find = |source: Source| {
        let mut lines = stored.lines().filter_map(|l| l.trim().split_once(' '));
        let (_, key) = lines.find(|(id, key)| *id == source.id() && is_key(key.trim()))?;
        Some((source, key.trim().to_string()))
    };
    Source::ALL.into_iter().filter_map(find).collect()
}

/// Reads the stored keys and uses them from now on.
pub fn apply(ctx: &Ctx) {
    let stored = ctx.platform.secret_get(KEY).ok().flatten();
    if let Ok(mut keys) = KEYS.write() {
        *keys = listed(&stored.unwrap_or_default());
    }
}

/// Changes the key of one service; an empty one takes it away. `false` when it was not kept.
pub fn set_key(ctx: &Ctx, source: Source, key: &str) -> bool {
    let key = key.trim();
    if !key.is_empty() && !is_key(key) {
        return false;
    }
    // Without a look at the other key it would be lost.
    let Ok(stored) = ctx.platform.secret_get(KEY) else {
        return false;
    };
    let mut keys = listed(&stored.unwrap_or_default());
    keys.retain(|k| k.0 != source);
    if !key.is_empty() {
        keys.push((source, key.to_string()));
    }
    let lines: Vec<String> = keys
        .iter()
        .map(|(s, k)| format!("{} {k}", s.id()))
        .collect();
    let done = match lines.is_empty() {
        true => ctx.platform.secret_delete(KEY),
        false => ctx.platform.secret_set(KEY, &lines.join("\n")),
    };
    apply(ctx);
    done.is_ok()
}

fn keys() -> Keys {
    KEYS.read().map(|k| k.clone()).unwrap_or_default()
}

pub fn key_of(source: Source) -> Option<String> {
    keys().into_iter().find(|k| k.0 == source).map(|k| k.1)
}

/// At least one service can be asked.
pub fn ready() -> bool {
    !keys().is_empty()
}

/// The photos in the answer of a service. `None` when it is no such answer.
fn offers(source: Source, answer: &Value, wide: bool) -> Option<Vec<Offer>> {
    let (list, sizes, about, by): (_, &[&str], _, _) = match (source, wide) {
        // The first is 1200 wide, or 1200 high; the second is a little smaller, and not cropped.
        (Source::Pexels, true) => (
            "photos",
            &["/src/landscape", "/src/large"],
            "alt",
            "photographer",
        ),
        (Source::Pexels, false) => (
            "photos",
            &["/src/portrait", "/src/large"],
            "alt",
            "photographer",
        ),
        (Source::Pixabay, _) => ("hits", &["/largeImageURL", "/webformatURL"], "tags", "user"),
    };
    let one = |v: &Value| {
        let text = |name: &str| {
            let text = v.get(name).and_then(Value::as_str).unwrap_or_default();
            let words: Vec<&str> = text.split_whitespace().collect();
            words.join(" ").chars().take(ABOUT).collect::<String>()
        };
        let urls = sizes.iter().filter_map(|s| v.pointer(s)?.as_str());
        // Tests give photos from this computer.
        let urls = urls.filter(|u| u.starts_with("https://") || cfg!(test));
        let urls: Vec<String> = urls.map(str::to_string).collect();
        (!urls.is_empty()).then_some(Offer {
            id: format!("{} {}", source.id(), v.get("id")?),
            urls,
            about: text(about),
            by: text(by),
        })
    };
    Some(
        answer
            .get(list)?
            .as_array()?
            .iter()
            .filter_map(one)
            .collect(),
    )
}

/// What goes wrong on the way. The error itself is not shown: it holds the address, and that of
/// Pixabay holds the key.
fn lost(e: &reqwest::Error) -> String {
    if e.is_timeout() { SLOW } else { NO_ANSWER }.to_string()
}

/// At most `most` bytes of an answer; `None` when it is longer.
async fn bytes(mut answer: reqwest::Response, most: usize) -> Result<Option<Vec<u8>>, String> {
    let mut all = Vec::new();
    while let Some(part) = answer.chunk().await.map_err(|e| lost(&e))? {
        if all.len() + part.len() > most {
            return Ok(None);
        }
        all.extend_from_slice(&part);
    }
    Ok(Some(all))
}

/// One page of photos for these words.
async fn search(
    http: &reqwest::Client,
    (source, address, key): (Source, &str, &str),
    words: &str,
    wide: bool,
    page: usize,
) -> Result<Vec<Offer>, String> {
    let page = page.to_string();
    let call = http
        .get(address)
        .query(&[("per_page", EACH), ("page", &page)]);
    let call = match source {
        Source::Pexels => {
            let way = if wide { "landscape" } else { "portrait" };
            let mut value =
                reqwest::header::HeaderValue::from_str(key).map_err(|_| BAD_KEY.to_string())?;
            value.set_sensitive(true);
            call.header("Authorization", value)
                .query(&[("query", words), ("orientation", way)])
        }
        Source::Pixabay => {
            let way = if wide { "horizontal" } else { "vertical" };
            call.query(&[
                ("key", key),
                ("q", words),
                ("image_type", "photo"),
                ("safesearch", "true"),
                ("orientation", way),
            ])
        }
    };
    let answer = call.send().await.map_err(|e| lost(&e))?;
    let status = answer.status();
    let body = bytes(answer, LONG).await?.unwrap_or_default();
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => return Err(BAD_KEY.into()),
        StatusCode::TOO_MANY_REQUESTS => return Err(LIMIT.into()),
        // Pixabay answers a wrong key as a wrong request, in plain words.
        StatusCode::BAD_REQUEST if String::from_utf8_lossy(&body).contains("API key") => {
            return Err(BAD_KEY.into())
        }
        s if !s.is_success() => return Err(BROKEN.into()),
        _ => {}
    }
    let body: Value = serde_json::from_slice(&body).map_err(|_| BROKEN.to_string())?;
    offers(source, &body, wide).ok_or_else(|| BROKEN.into())
}

/// Marks a photo as given. `false` when it was given lately.
fn take(id: &str) -> bool {
    let Ok(mut given) = GIVEN.lock() else {
        return true;
    };
    if given.iter().any(|g| g == id) {
        return false;
    }
    if given.len() == REMEMBERED {
        given.pop_front();
    }
    given.push_back(id.to_string());
    true
}

/// Loads a photo in the best size that is not too heavy.
async fn load(http: &reqwest::Client, urls: &[String]) -> Option<Vec<u8>> {
    for url in urls {
        let Ok(answer) = http.get(url).send().await else {
            continue;
        };
        if !answer.status().is_success() {
            continue;
        }
        let all = bytes(answer, HEAVY).await.ok().flatten();
        if let Some(all) = all.filter(|b| b.starts_with(&[0xff, 0xd8, 0xff])) {
            return Some(all);
        }
    }
    None
}

async fn one_of(
    http: &reqwest::Client,
    at: (Source, &str, &str),
    words: &str,
    wide: bool,
) -> Result<Photo, String> {
    let mut why = NOTHING;
    for page in 1..=PAGES {
        let found = search(http, at, words, wide, page).await?;
        if found.is_empty() {
            break;
        }
        // Taken before it is loaded: several photos may be looked for at once.
        for offer in found.into_iter().filter(|o| take(&o.id)) {
            if let Some(bytes) = load(http, &offer.urls).await {
                return Ok(Photo {
                    bytes,
                    about: offer.about,
                    by: offer.by,
                    from: at.0.name(),
                });
            }
            why = NO_PHOTO;
        }
    }
    Err(why.into())
}

/// Asks these services in order until one has a photo.
async fn find_at(all: &[(Source, &str, &str)], words: &str, wide: bool) -> Result<Photo, String> {
    let http = careful(PATIENCE)?;
    // Pixabay takes no more letters than this.
    let words: String = words.trim().chars().take(100).collect();
    let mut why = NO_KEY.to_string();
    for at in all {
        let work = one_of(&http, *at, &words, wide);
        match tokio::time::timeout(PATIENCE, work).await {
            Ok(Ok(photo)) => return Ok(photo),
            Ok(Err(e)) => why = e,
            Err(_) => why = SLOW.into(),
        }
    }
    Err(why)
}

/// The best photo for these words that was not given lately. `wide` is for a banner; otherwise
/// it is higher than wide. The words of an error can be shown and hold no key.
pub async fn find(words: &str, wide: bool) -> Result<Photo, String> {
    let keys = keys();
    let all = keys.iter().map(|(s, k)| (*s, s.address(), k.as_str()));
    find_at(&all.collect::<Vec<_>>(), words, wide).await
}

/// Whether a service takes this key, by one small search.
pub async fn test(source: Source, key: &str) -> Result<(), String> {
    test_at((source, source.address(), key.trim())).await
}

async fn test_at(at: (Source, &str, &str)) -> Result<(), String> {
    let http = careful(PATIENCE)?;
    search(&http, at, "nature", true, 1).await.map(|_| ())
}

#[cfg(test)]
mod tests;
