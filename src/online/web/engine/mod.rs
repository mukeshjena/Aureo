//! Where search results come from. Services with the person's own keys and those the person added
//! come first, in the order they chose; then a service that needs no key, then the free search
//! page, and at last open encyclopedias. One that has reached its limit rests, and the next one
//! takes over within the same search.

mod ask;
pub mod keys;
pub mod own;
pub mod plan;
pub mod reader;
mod rest;

use crate::online::tools::{self, Hit};
use crate::online::web::direct;

use ask::{Net, Told};
use keys::Door;
pub use rest::State;

/// What a search found.
#[derive(Debug, Default)]
pub struct Found {
    pub hits: Vec<Hit>,
    /// Hits at the front that are live data and need no page to be opened.
    pub live: usize,
    /// Only encyclopedias were left to ask.
    pub limited: bool,
}

/// True when the search is about what happened lately.
fn is_news(query: &str) -> bool {
    const NEWS: [&str; 6] = [
        "news",
        "headlines",
        "breaking",
        "khabar",
        "khabren",
        "samachar",
    ];
    let low = query.to_lowercase();
    low.split(|c: char| !c.is_alphanumeric())
        .any(|w| NEWS.contains(&w))
}

/// Asks one door after the other until one has results.
async fn ask_all(net: &Net, doors: &[Door], query: &str) -> Vec<Hit> {
    let news = is_news(query);
    for door in doors {
        if rest::rests(door) {
            continue;
        }
        match ask::ask(net, door, query, news).await {
            Told::Hits(hits) if !hits.is_empty() => return hits,
            Told::Hits(_) | Told::Failed(_) => {}
            Told::Refused(how, _) => rest::send(door, how),
        }
    }
    Vec::new()
}

/// One real search at the first of these doors that has results, also when it rests: that is how
/// the person finds out whether it works again. Otherwise what went wrong, without any key.
pub async fn test(doors: &[Door], query: &str) -> Result<Vec<Hit>, String> {
    let net = Net::new()?;
    let mut why = own::strings::NEED_KEY.to_string();
    for door in doors {
        why = match ask::ask(&net, door, query, is_news(query)).await {
            Told::Hits(hits) => {
                rest::wake(door);
                if !hits.is_empty() {
                    return Ok(hits);
                }
                own::strings::EMPTY.to_string()
            }
            Told::Failed(why) => why,
            Told::Refused(how, why) => {
                rest::send(door, how);
                why.to_string()
            }
        };
    }
    Err(why)
}

/// Encyclopedia articles, and for questions about code also answers of programmers.
async fn last(http: &reqwest::Client, query: &str) -> Vec<Hit> {
    let (known, code) = tokio::join!(
        tools::encyclopedia(http, query),
        direct::programmers(http, query)
    );
    let mut hits = code;
    hits.extend(known.unwrap_or_default());
    hits.truncate(tools::RESULTS);
    hits
}

pub async fn search(query: &str) -> Result<Found, String> {
    let query: String = query.chars().take(tools::QUERY_CHARS).collect();
    let net = Net::new()?;
    let http = &net.plain;
    let doors = plan::doors();
    let (mut hits, found) = tokio::join!(direct::live(http, &query), ask_all(&net, &doors, &query));
    let live = hits.len();
    let limited = found.is_empty() && live == 0;
    hits.extend(match found {
        found if found.is_empty() => last(http, &query).await,
        found => found,
    });
    hits.truncate(tools::RESULTS + live);
    Ok(Found {
        hits,
        live,
        limited,
    })
}

/// How a service is doing, by the best of its doors. `None` when it has none.
pub fn state_of(doors: &[Door]) -> Option<State> {
    let rank = |s: &State| match s {
        State::Ready => 0,
        State::Resting(seconds) => 1 + seconds,
        State::WrongKey => u64::MAX,
    };
    doors.iter().map(rest::state).min_by_key(rank)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_is_told_from_other_questions() {
        assert!(is_news("India cricket news today") && is_news("aaj ki khabar"));
        assert!(!is_news("newspaper design ideas"));
    }

    use keys::Service;
    use own::{Own, Send};
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    type Asked = Arc<Mutex<Vec<String>>>;

    /// A server that gives these answers one after the other, and keeps what it was asked.
    fn server(answers: Vec<String>) -> (String, Asked) {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let place = format!("http://{}", door.local_addr().unwrap());
        let asked = Asked::default();
        let kept = asked.clone();
        std::thread::spawn(move || {
            for answer in answers {
                let (mut line, _) = door.accept().unwrap();
                let mut all = vec![0; 8000];
                let n = line.read(&mut all).unwrap();
                let words = String::from_utf8_lossy(&all[..n]).to_lowercase();
                kept.lock().unwrap().push(words);
                line.write_all(answer.as_bytes()).ok();
            }
        });
        (place, asked)
    }

    fn answer(status: &str, body: &str) -> String {
        let long = body.len();
        format!("HTTP/1.1 {status}\r\nContent-Length: {long}\r\nConnection: close\r\n\r\n{body}")
    }

    fn door(place: &str, id: &str) -> Door {
        let own = Own {
            id: id.into(),
            name: id.into(),
            url: format!("{place}/s?q={{query}}"),
            send: Send::Header,
            header: "X-Key".into(),
            ..Own::default()
        };
        Door::own(own, "secret-key-0123")
    }

    const FOUND: &str = r#"{"organic": [{"title": "T", "link": "https://t.t", "snippet": "s"}]}"#;

    #[tokio::test]
    async fn an_own_service_takes_part_and_rests_at_its_limit() {
        let busy = answer("429 Too Many Requests", "{}");
        let (one, asked_one) = server(vec![busy, answer("200 OK", FOUND)]);
        let (two, asked_two) = server(vec![answer("200 OK", FOUND), answer("200 OK", FOUND)]);
        let doors = [door(&one, "limit-one"), door(&two, "limit-two")];
        let net = Net::new().unwrap();
        let hits = ask_all(&net, &doors, "rust & more").await;
        assert_eq!(hits, [("T".into(), "https://t.t".into(), "s".into())]);
        assert!(matches!(
            state_of(&doors[..1]),
            Some(State::Resting(1..=60))
        ));
        assert_eq!(state_of(&doors), Some(State::Ready));
        // The next search does not ask the one that rests.
        ask_all(&net, &doors, "again").await;
        assert_eq!(asked_one.lock().unwrap().len(), 1);
        let two = asked_two.lock().unwrap().clone();
        assert!(two[0].starts_with("get /s?q=rust%20%26%20more ") && two.len() == 2);
        assert!(two[0].contains("x-key: secret-key-0123"));
        // A test asks it all the same, and wakes it.
        assert!(test(&doors[..1], "x").await.is_ok());
        assert_eq!(state_of(&doors[..1]), Some(State::Ready));
    }

    #[tokio::test]
    async fn a_key_goes_nowhere_else_and_is_never_told() {
        let (other, asked) = server(vec![answer("200 OK", FOUND)]);
        let away = format!("HTTP/1.1 307 Away\r\nLocation: {other}/s\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let refused = r#"{"message": "bad secret-key-0123"}"#;
        let (place, _) = server(vec![
            away,
            answer("422 No", refused),
            answer("200 OK", "<html>"),
            answer("200 OK", r#"{"about": 1, "rows": []}"#),
            answer("401 No", refused),
        ]);
        let door = [door(&place, "told")];
        for part in [
            "sends on",
            "(422)",
            "not with JSON",
            "holds: about, rows",
            "accept this key",
        ] {
            let why = test(&door, "x").await.unwrap_err();
            assert!(why.contains(part) && !why.contains("secret-key"), "{why}");
        }
        assert!(asked.lock().unwrap().is_empty());
        assert_eq!(state_of(&door), Some(State::WrongKey));
        // Nobody listens there any more; the address and the key are not in what is said.
        let gone = Own {
            url: "http://127.0.0.1:1/?q={query}&k={key}".into(),
            send: Send::Address,
            name: "Gone".into(),
            ..Own::default()
        };
        let why = test(&[Door::own(gone, "secret-key-0123")], "x").await;
        assert_eq!(why, Err(own::strings::NO_ANSWER.to_string()));
        assert!(test(&[], "x").await.is_err());
    }

    /// Asks the real services; the keys come from the environment.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn every_door_answers() {
        let own = ["KEENABLE_API_KEY", "TINYFISH_API_KEY"].map(|n| std::env::var(n).ok());
        let keyed = own.into_iter().flatten();
        let keyed = keyed.filter_map(|k| Some(Door::new(Service::of(&k)?, &k)));
        let net = Net::new().unwrap();
        let http = &net.plain;
        let plain = http
            .get("https://api.frankfurter.dev/v1/latest")
            .send()
            .await;
        println!("{:?}", plain.map(|a| a.status()));
        for door in keyed.chain(plan::doors()) {
            for query in ["latest stable Rust version", "India economy news"] {
                let at = std::time::Instant::now();
                let told = ask::ask(&net, &door, query, is_news(query)).await;
                let said = match &told {
                    Told::Hits(h) => format!("{} hits, first {:?}", h.len(), h.first()),
                    Told::Failed(why) => why.clone(),
                    Told::Refused(how, why) => format!("refused {how:?} {why}"),
                };
                println!("{:?} {:?} {said}\n", door.service, at.elapsed());
            }
        }
        for query in [
            "weather in Pune today",
            "100 USD to INR",
            "bitcoin price",
            "latest node.js version",
            "weather forecast New York",
        ] {
            let found = search(query).await.unwrap();
            println!("{query}: live {} {:?}\n", found.live, found.hits.first());
        }
        println!("{:?}", last(http, "rust borrow checker loop error").await);
        println!(
            "{:?}",
            reader::read("https://releases.rs/").await.map(|t| t.len())
        );
    }
}
