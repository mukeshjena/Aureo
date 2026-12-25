//! Finding the results in an answer whose shape is not known. Most services call the same things
//! by a few names, so the person has to say where they are only for an unusual one.

use serde_json::Value;

use super::Own;
use crate::online::tools::{Hit, RESULTS};
use crate::online::web::engine::ask::{hit, DAYS};

/// Names of the list, of the part it is in, and of lists that are something else.
const LISTS: [&str; 8] = [
    "results",
    "organic",
    "organic_results",
    "items",
    "value",
    "hits",
    "data",
    "documents",
];
const PARTS: [&str; 3] = ["web", "webpages", "organic"];
const OTHERS: [&str; 11] = [
    "images",
    "image_results",
    "inline_images",
    "videos",
    "ads",
    "peoplealsoask",
    "people_also_ask",
    "related_questions",
    "relatedsearches",
    "sitelinks",
    "infoboxes",
];
const TITLES: [&str; 4] = ["title", "name", "heading", "headline"];
const LINKS: [&str; 5] = ["url", "link", "href", "uri", "source_url"];
const WORDS: [&str; 9] = [
    "snippet",
    "content",
    "description",
    "highlights",
    "summary",
    "extract",
    "abstract",
    "text",
    "body",
];
/// How deep a list may lie, and how many entries of an outer list are looked into.
const DEEP: usize = 5;
const FEW: usize = 3;

/// The value at a path such as `web.results` or `items.0.link`.
fn at<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let parts = path.split(['.', '/']).filter(|p| !p.is_empty());
    parts.into_iter().try_fold(value, |v, part| match v {
        Value::Array(all) => all.get(part.parse::<usize>().ok()?),
        v => v.get(part),
    })
}

/// A text, or several short ones as one.
fn said(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(s) => s.clone(),
        Value::Array(all) => {
            let all: Vec<&str> = all.iter().filter_map(Value::as_str).collect();
            all.join(" \u{2026} ")
        }
        _ => String::new(),
    };
    (!text.trim().is_empty()).then_some(text)
}

/// The text under the name the person gave, else under the first usual one that has any.
fn text(row: &Value, named: &str, usual: &[&str]) -> Option<String> {
    if !named.is_empty() {
        return at(row, named).and_then(said);
    }
    usual.iter().find_map(|n| row.get(n).and_then(said))
}

fn link(row: &Value, named: &str) -> Option<String> {
    let web = |url: &String| url.starts_with("http://") || url.starts_with("https://");
    if !named.is_empty() {
        return at(row, named).and_then(said).filter(web);
    }
    let mut all = LINKS.iter().filter_map(|n| row.get(n).and_then(said));
    all.find(web)
}

fn read(row: &Value, own: &Own) -> Option<Hit> {
    let url = link(row, &own.link)?;
    let title = text(row, &own.title, &TITLES).unwrap_or_else(|| url.clone());
    let words = text(row, &own.words, &WORDS).unwrap_or_default();
    let day = DAYS.iter().find_map(|n| row.get(n)?.as_str());
    // A closing tag means markup; a single `<` is part of the text.
    Some(hit(&title, &url, &words, day, words.contains("</")))
}

/// How much a list looks like the results.
fn worth(rows: &[Value], own: &Own) -> usize {
    let good = |r: &&Value| link(r, &own.link).is_some();
    let named = |r: &&Value| text(r, &own.title, &TITLES).is_some();
    let told = |r: &&Value| text(r, &own.words, &WORDS).is_some();
    let rows: Vec<&Value> = rows.iter().take(RESULTS).filter(good).collect();
    rows.len() * 2
        + rows.iter().filter(|r| named(r)).count()
        + rows.iter().filter(|r| told(r)).count()
}

struct Best<'a> {
    worth: usize,
    rows: &'a [Value],
}

fn walk<'a>(value: &'a Value, own: &Own, bonus: usize, deep: usize, best: &mut Option<Best<'a>>) {
    match value {
        Value::Array(rows) => {
            let own_worth = worth(rows, own);
            // An empty list under a usual name is an answer too: nothing was found.
            if own_worth > 0 || (rows.is_empty() && bonus > 0) {
                let worth = own_worth.saturating_mul(4) + bonus;
                if best.as_ref().is_none_or(|b| worth > b.worth) {
                    *best = Some(Best { worth, rows });
                }
            } else if deep > 0 {
                for v in rows.iter().take(FEW) {
                    walk(v, own, 0, deep - 1, best);
                }
            }
        }
        Value::Object(all) if deep > 0 => {
            for (name, v) in all {
                let name = name.to_lowercase();
                if OTHERS.contains(&name.as_str()) {
                    continue;
                }
                let mut more = bonus;
                if LISTS.contains(&name.as_str()) {
                    more += 20;
                }
                if PARTS.contains(&name.as_str()) {
                    more += 10;
                }
                walk(v, own, more, deep - 1, best);
            }
        }
        _ => {}
    }
}

/// The results in an answer. `None` when there is no list of them at all.
pub fn hits(answer: &Value, own: &Own) -> Option<Vec<Hit>> {
    let rows = if own.list.is_empty() {
        let mut best = None;
        walk(answer, own, 0, DEEP, &mut best);
        best?.rows
    } else {
        at(answer, &own.list)?.as_array()?.as_slice()
    };
    let hits = rows.iter().filter_map(|r| read(r, own)).take(RESULTS);
    let hits: Vec<Hit> = hits.collect();
    // Entries without an address mean that another field holds it.
    (rows.is_empty() || !hits.is_empty()).then_some(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn auto(answer: Value) -> Vec<Hit> {
        hits(&answer, &Own::default()).expect("a list")
    }

    fn one(title: &str, url: &str, words: &str) -> Vec<Hit> {
        vec![(title.into(), url.into(), words.into())]
    }

    #[test]
    fn the_usual_shapes_are_found_by_themselves() {
        let serper = json!({ "searchParameters": { "q": "x" }, "credits": 1,
            "peopleAlsoAsk": [{ "title": "P", "link": "https://p.p", "snippet": "p" }, { "title": "P", "link": "https://p.q", "snippet": "p" }],
            "organic": [{ "title": "A", "link": "https://a.b", "snippet": "s", "date": "Dec 1, 2026", "sitelinks": [{ "title": "in", "link": "https://a.b/1" }] }] });
        assert_eq!(auto(serper), one("A", "https://a.b", "(Dec 1, 2026) s"));
        let searx = json!({ "query": "x", "answers": [], "suggestions": ["y"], "results": [{ "url": "https://s.x", "title": "S", "content": "a Vec<T>", "publishedDate": null }] });
        assert_eq!(auto(searx), one("S", "https://s.x", "a Vec<T>"));
        let exa = json!({ "requestId": "1", "results": [{ "id": "https://e.a", "url": "https://e.a", "title": "E", "publishedDate": "2026-12-01T00:00:00.000Z", "highlights": ["one", "two"] }] });
        assert_eq!(
            auto(exa),
            one("E", "https://e.a", "(2026-12-01) one \u{2026} two")
        );
        let linkup = json!({ "results": [{ "type": "text", "name": "L", "url": "https://l.u", "content": "c", "favicon": "https://l.u/f" }] });
        assert_eq!(auto(linkup), one("L", "https://l.u", "c"));
        let brave = json!({ "news": { "results": [{ "title": "N", "url": "https://n.n", "description": "n" }] },
            "web": { "results": [{ "title": "W", "url": "https://w.w", "description": "<strong>y</strong> z" }] } });
        assert_eq!(auto(brave), one("W", "https://w.w", "y z"));
        let bing = json!({ "webPages": { "value": [{ "name": "B", "url": "https://b.b", "snippet": "b" }] } });
        assert_eq!(auto(bing), one("B", "https://b.b", "b"));
        let bare = json!([{ "href": "https://d.d", "title": "D", "body": "d" }]);
        assert_eq!(auto(bare), one("D", "https://d.d", "d"));
    }

    #[test]
    fn nothing_found_is_not_the_same_as_not_understood() {
        assert_eq!(auto(json!({ "organic": [] })), []);
        let own = Own::default();
        assert_eq!(hits(&json!({ "error": "no" }), &own), None);
        assert_eq!(hits(&json!({ "results": [{ "title": "x" }] }), &own), None);
        assert_eq!(hits(&Value::Null, &own), None);
    }

    #[test]
    fn a_named_place_is_read_as_it_is_named() {
        let answer = json!({ "a": { "b": [{ "x": { "t": "T" }, "goes": "https://g.o", "w": "words" }, { "goes": "mailto:a" }] } });
        assert_eq!(hits(&answer, &Own::default()), None);
        let mut own = Own {
            list: "a.b".into(),
            title: "x.t".into(),
            link: "goes".into(),
            words: "w".into(),
            ..Own::default()
        };
        assert_eq!(hits(&answer, &own), Some(one("T", "https://g.o", "words")));
        // The names of the fields alone are enough to find the list.
        own.list.clear();
        assert_eq!(hits(&answer, &own), Some(one("T", "https://g.o", "words")));
        own.list = "a.c".into();
        assert_eq!(hits(&answer, &own), None);
    }
}
