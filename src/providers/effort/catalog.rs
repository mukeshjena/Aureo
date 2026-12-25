//! The public list of models: the thinking levels they take and how much they can read and
//! write. It is fetched while the app is used, so a new model needs no new version of the app.

use std::collections::HashMap;
use std::io::Read;
use std::sync::{PoisonError, RwLock, RwLockReadGuard};
use std::time::Duration;

use crate::config::Thinking;
use crate::providers::models::lines_of;
use crate::state::now_secs;
use crate::storage::repos::settings;
use crate::storage::Db;

/// Where the last list is kept: the time it was fetched, then a line for every model.
const KEY_LIST: &str = "models.list";
const DAY: i64 = 86_400;
/// Seconds until a fetch that failed is tried again; longer after every failure.
const AGAIN: u64 = 30;
const AGAIN_MOST: u64 = 3600;

static LIST: RwLock<Option<Catalog>> = RwLock::new(None);

/// What is known about one model.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    /// Tokens it can read, and write in one reply.
    pub window: Option<u32>,
    pub output: Option<u32>,
    /// Whether it takes pictures; `None` when the list does not say.
    pub sees: Option<bool>,
    /// How well it builds and designs, as a rating; higher is better.
    pub skill: Option<u32>,
    /// Its thinking levels, as `line` writes them.
    pub levels: String,
}

/// The words of a name without its version, and the version: "gpt-6-2-astra" is 6.2 of "gpt astra".
fn version_of(key: &str) -> (Vec<&str>, f64) {
    let mut words = Vec::new();
    let (mut version, mut step) = (0.0, 1.0);
    for part in key.split('-') {
        match part.parse::<u32>() {
            // Longer ones are dates.
            Ok(n) if part.len() < 3 => {
                version += f64::from(n) * step;
                step /= 10.0;
            }
            Ok(_) => {}
            Err(_) if matches!(part, "preview" | "latest" | "free") => {}
            Err(_) => words.push(part),
        }
    }
    (words, version)
}

/// Up to this many billions of parameters a model is a small one, good for short answers.
const SMALL: f64 = 14.0;
/// The rating of a small model that nobody rated.
const TINY: u32 = 700;

/// The size in a name, in billions: 1.7 for "lfm-3-1.7b", 30 for "qwen-30b-a3b".
fn billions(model: &str) -> Option<f64> {
    let name = model.to_lowercase();
    let parts = name.split(['-', '_', ':', '/', ' ']);
    let sizes = parts.filter_map(|p| p.strip_suffix('b')?.parse::<f64>().ok());
    sizes.max_by(f64::total_cmp)
}

/// All of them by name.
#[derive(Debug, Default)]
pub struct Catalog(HashMap<String, Row>);

/// The name of a model without its maker and variant, with dashes only.
fn key(model: &str) -> String {
    let name = model.rsplit('/').next().unwrap_or(model);
    let name = name.split(':').next().unwrap_or(name).to_lowercase();
    name.replace(['.', '_', ' '], "-")
}

impl Catalog {
    /// Reads lines of `model|window|output|default|levels`. An `i` behind `output` stands for a model
    /// that takes pictures, a `t` for one that reads only text; a rating may follow after a `*`.
    pub fn read(text: &str) -> Self {
        let mut all = HashMap::new();
        for line in text.lines() {
            let mut parts = line.splitn(4, '|');
            let mut next = || parts.next().unwrap_or_default();
            let (model, window, output, levels) = (next(), next(), next(), next());
            let (output, skill) = output.split_once('*').unwrap_or((output, ""));
            // The plain model comes first, then its variants.
            all.entry(key(model)).or_insert_with(|| Row {
                window: window.parse().ok(),
                output: output.trim_end_matches(['i', 't']).parse().ok(),
                sees: match output.chars().last() {
                    Some('i') => Some(true),
                    Some('t') => Some(false),
                    _ => None,
                },
                skill: skill.parse().ok(),
                levels: levels.to_string(),
            });
        }
        Self(all)
    }

    /// What is known about a model, or about the one it is a dated or named edition of. `related` also
    /// takes the nearest relative, for a model that is newer than the list.
    pub fn find(&self, model: &str, related: bool) -> Option<&Row> {
        let key = key(model);
        if let Some(row) = self.0.get(&key) {
            return Some(row);
        }
        let edition = |k: &str| {
            let rest = key.strip_prefix(k).and_then(|r| r.strip_prefix('-'))?;
            let part = rest.split('-').next().unwrap_or(rest);
            // "x-5-9" is another model than "x-5", "x-5-2025-08-07" is not.
            let other = part.len() < 3 && part.starts_with(|c: char| c.is_ascii_digit());
            (!other).then_some(k.len())
        };
        let near = self
            .0
            .iter()
            .filter_map(|(k, line)| Some((edition(k)?, line)));
        if let Some((_, line)) = near.max_by_key(|(n, _)| *n) {
            return Some(line);
        }
        let family = key.split(|c: char| c.is_ascii_digit()).next()?;
        if !related || family.len() < 3 {
            return None;
        }
        let shared = |k: &str| {
            let both = k.bytes().zip(key.bytes());
            both.take_while(|(a, b)| a == b).count()
        };
        let kin = self.0.iter().filter(|(k, _)| k.starts_with(family));
        kin.max_by_key(|(k, _)| (shared(k), k.as_str()))
            .map(|(_, row)| row)
    }
}

impl Catalog {
    /// The rating of a model. One that nobody rated yet is taken to be as good as the nearest
    /// version of the same model, and one without such as one of the weaker quarter. A small one
    /// is rated by its size: its bigger kin say nothing about it.
    pub fn skill(&self, model: &str) -> u32 {
        if let Some(n) = self.find(model, false).and_then(|r| r.skill) {
            return n;
        }
        let name = key(model);
        if billions(model).is_some_and(|b| b <= SMALL) {
            return TINY;
        }
        let (line, version) = version_of(&name);
        let kin = self.0.iter().filter_map(|(k, row)| {
            let (same, other) = version_of(k);
            (same == line).then_some(((other - version).abs(), row.skill?))
        });
        if let Some((_, n)) = kin.min_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))) {
            return n;
        }
        let mut all: Vec<u32> = self.0.values().filter_map(|r| r.skill).collect();
        all.sort_unstable();
        all.get(all.len() / 4).copied().unwrap_or_default()
    }
}

/// The list in use; empty until the first one has come.
pub struct Current(RwLockReadGuard<'static, Option<Catalog>>);

impl Current {
    pub fn with<T>(&self, then: impl FnOnce(&Catalog) -> T) -> T {
        match self.0.as_ref() {
            Some(list) => then(list),
            None => then(&Catalog::default()),
        }
    }
}

pub fn current() -> Current {
    Current(LIST.read().unwrap_or_else(PoisonError::into_inner))
}

fn put(text: &str) {
    let list = Some(Catalog::read(text));
    *LIST.write().unwrap_or_else(PoisonError::into_inner) = list;
}

/// Takes the kept list and fetches a new one whenever it is old.
pub async fn keep_fresh(db: Db, owner: String, rules: Thinking) {
    let kept = settings::get(&db, &owner, KEY_LIST).ok().flatten();
    let kept = kept.as_deref().and_then(|t| t.split_once('\n'));
    let mut at: i64 = 0;
    if let Some((time, lines)) = kept {
        at = time.parse().unwrap_or(0);
        put(lines);
    }
    let mut again = AGAIN;
    loop {
        let left = at + rules.list_days * DAY - now_secs();
        if left > 0 {
            tokio::time::sleep(Duration::from_secs(left.unsigned_abs())).await;
            continue;
        }
        match fetch(&rules.list_url).await {
            Some(lines) => {
                at = now_secs();
                put(&lines);
                let _ = settings::set(&db, &owner, KEY_LIST, &format!("{at}\n{lines}"));
                again = AGAIN;
            }
            None => {
                tokio::time::sleep(Duration::from_secs(again)).await;
                again = (again * 2).min(AGAIN_MOST);
            }
        }
    }
}

/// Gets the list. It is the same for everybody: no key and nothing about the person is sent.
async fn fetch(url: &str) -> Option<String> {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .ok()?;
    let ask = http.get(url).header("Accept-Encoding", "gzip");
    let reply = ask.send().await.ok()?.error_for_status().ok()?;
    let packed = reply
        .headers()
        .get("content-encoding")
        .is_some_and(|v| v == "gzip");
    let bytes = reply.bytes().await.ok()?;
    let mut body = String::new();
    if packed {
        let mut open = flate2::read::GzDecoder::new(bytes.as_ref());
        open.read_to_string(&mut body).ok()?;
    } else {
        body = String::from_utf8(bytes.to_vec()).ok()?;
    }
    Some(lines_of(&body)).filter(|l| !l.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_without_rating_takes_that_of_its_nearest_version() {
        let text = "gpt-6-3-astra|9|3*1437||\ngpt-5-1-astra|9|3*1200||\nmini-2-lite-preview|9|3*900||\nlow-1|9|3*800||\nlow-3|9|3*820||";
        let list = Catalog::read(text);
        assert_eq!(list.skill("openai/gpt-6.2-astra"), 1437);
        assert_eq!(list.skill("gpt-5.2-astra"), 1200);
        assert_eq!(list.skill("mini-2-lite"), 900);
        assert_eq!(list.skill("nobody-9"), 820);
        assert_eq!(list.skill("liquid/gpt-6-1.7b:free"), TINY);
        assert_eq!(billions("qwen-4-30b-a3b"), Some(30.0));
    }

    #[test]
    fn editions_and_new_models_are_told_apart() {
        let text = "max/x-ai-5|9|3|a|\nx-ai-5:tiny|8||b|\nx-ai-6|7||c|\nglow-flash-latest||i|d|";
        let list = Catalog::read(text);
        let find = |m: &str, related: bool| list.find(m, related).map(|r| r.levels.as_str());
        assert_eq!(find("X.ai_5", false), Some("a|"));
        assert_eq!(find("x-ai-5-2025-08-07", false), Some("a|"));
        assert_eq!(find("x-ai-5-9", false), None);
        // A model nobody knew yet is taken for its nearest relative.
        assert_eq!(find("x-ai-5-9", true), Some("a|"));
        assert_eq!(find("glow-flash", true), Some("d|"));
        assert_eq!(find("other-1", true), None);
        let row = list.find("x-ai-5", false).expect("row");
        assert_eq!((row.window, row.output, row.sees), (Some(9), Some(3), None));
        let glow = list.find("glow-flash", true).expect("row");
        assert_eq!((glow.output, glow.sees), (None, Some(true)));
        assert_eq!(Catalog::default().find("x-ai-5", true), None);
    }
}
