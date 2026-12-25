//! Photo services against a server on this computer.

use std::io::{Read, Write};
use std::sync::Arc;

use serde_json::json;

use super::*;

type Asked = Arc<Mutex<Vec<String>>>;

/// A server that answers by the beginning of what is asked, and keeps what it was asked.
fn server(answers: impl FnOnce(&str) -> Vec<(String, u16, Vec<u8>)>) -> (String, Asked) {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let place = format!("http://{}", door.local_addr().unwrap());
    let (answers, asked) = (answers(&place), Asked::default());
    let kept = asked.clone();
    std::thread::spawn(move || {
        for line in door.incoming() {
            let mut line = line.unwrap();
            let mut all = vec![0; 8000];
            let n = line.read(&mut all).unwrap_or(0);
            let words = String::from_utf8_lossy(&all[..n]).to_string();
            let hit = answers.iter().find(|a| words.contains(&a.0));
            let (status, body) = hit.map_or((404, &[][..]), |a| (a.1, &a.2[..]));
            kept.lock().unwrap().push(words);
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            line.write_all(head.as_bytes()).ok();
            line.write_all(body).ok();
        }
    });
    (place, asked)
}

fn jpeg(size: usize) -> Vec<u8> {
    let mut all = vec![0xff, 0xd8, 0xff];
    all.resize(size, 7);
    all
}

fn pexels(place: &str, ids: &[u32]) -> Vec<u8> {
    let one = |id: &u32| {
        json!({ "id": id, "photographer": "Ann", "alt": format!("A  photo {id}"),
            "src": { "landscape": format!("{place}/land-{id}"), "large": format!("{place}/large-{id}") } })
    };
    let all: Vec<Value> = ids.iter().map(one).collect();
    json!({ "photos": all }).to_string().into_bytes()
}

#[tokio::test]
async fn a_photo_is_not_given_twice() {
    let (place, asked) = server(|p| {
        vec![
            ("page=1&".into(), 200, pexels(p, &[9001, 9002])),
            ("page=2&".into(), 200, pexels(p, &[9002, 9003])),
            // Too heavy in the first size, no JPEG at all, and good at once.
            ("/land-9001 ".into(), 200, jpeg(HEAVY + 1)),
            ("/large-9001 ".into(), 200, jpeg(50)),
            ("/land-9002 ".into(), 200, b"\x89PNG....".to_vec()),
            ("/land-9003 ".into(), 200, jpeg(60)),
        ]
    });
    let at = [(Source::Pexels, place.as_str(), "secret-photo-key")];
    let first = find_at(&at, "a cafe & bar", true).await.ok().unwrap();
    assert_eq!((first.bytes.len(), first.from), (50, "Pexels"));
    assert_eq!(
        (first.about.as_str(), first.by.as_str()),
        ("A photo 9001", "Ann")
    );
    let second = find_at(&at, "another", true).await.ok().unwrap();
    assert_eq!(second.about, "A photo 9003");
    assert_eq!(find_at(&at, "third", true).await.err().unwrap(), NOTHING);
    let asked = asked.lock().unwrap();
    let low = asked[0].to_lowercase();
    assert!(low.contains("authorization: secret-photo-key") && low.contains("per_page=3"));
    assert!(low.contains("query=a+cafe+%26+bar") && low.contains("orientation=landscape"));
    // The key goes to the search alone.
    let photos = asked.iter().filter(|a| a.starts_with("GET /land"));
    assert!(photos.into_iter().all(|a| !a.contains("secret-photo-key")));
}

#[tokio::test]
async fn the_next_service_takes_over() {
    let (busy, _) = server(|_| vec![("GET".into(), 429, Vec::new())]);
    let (place, asked) = server(|p| {
        let hit = json!({ "hits": [{ "id": 9101, "tags": "cup, tea", "user": "bo", "largeImageURL": format!("{p}/big"), "webformatURL": format!("{p}/small") }] });
        vec![
            ("key=".into(), 200, hit.to_string().into_bytes()),
            ("/small ".into(), 200, jpeg(40)),
        ]
    });
    let at = [
        (Source::Pexels, busy.as_str(), "one"),
        (Source::Pixabay, place.as_str(), "two-key"),
    ];
    let photo = find_at(&at, "tea", false).await.ok().unwrap();
    assert_eq!(
        (photo.about.as_str(), photo.by.as_str()),
        ("cup, tea", "bo")
    );
    assert_eq!((photo.from, photo.bytes.len()), ("Pixabay", 40));
    let first = asked.lock().unwrap()[0].clone();
    for part in [
        "key=two-key",
        "q=tea",
        "image_type=photo",
        "safesearch=true",
        "orientation=vertical",
    ] {
        assert!(first.contains(part), "{part}");
    }
    assert_eq!(find_at(&at[..1], "tea", false).await.err().unwrap(), LIMIT);
    assert_eq!(find_at(&[], "tea", false).await.err().unwrap(), NO_KEY);
}

#[tokio::test]
async fn a_test_says_what_is_wrong_without_the_key() {
    let (place, _) = server(|p| {
        vec![
            (
                "key=bad-key".into(),
                400,
                b"[ERROR 400] Invalid or missing API key bad-key".to_vec(),
            ),
            ("key=odd-key".into(), 200, b"<html>".to_vec()),
            ("key=good-key".into(), 200, br#"{"hits": []}"#.to_vec()),
            ("GET".into(), 401, p.as_bytes().to_vec()),
        ]
    });
    let test = |source, key: &'static str| {
        let place = place.clone();
        async move { test_at((source, &place, key)).await }
    };
    assert_eq!(test(Source::Pixabay, "good-key").await, Ok(()));
    assert_eq!(test(Source::Pixabay, "bad-key").await, Err(BAD_KEY.into()));
    assert_eq!(test(Source::Pixabay, "odd-key").await, Err(BROKEN.into()));
    assert_eq!(test(Source::Pexels, "any").await, Err(BAD_KEY.into()));
    let gone = (Source::Pixabay, "http://127.0.0.1:1/", "gone-key");
    assert_eq!(test_at(gone).await, Err(NO_ANSWER.into()));
}

#[test]
fn keys_are_kept_one_to_a_line() {
    let ctx = crate::memory::test_ctx();
    let stored = || ctx.platform.secret_get(KEY).unwrap();
    assert!(!ready());
    assert!(set_key(&ctx, Source::Pixabay, " 123-abc "));
    assert!(set_key(&ctx, Source::Pexels, "PexKey"));
    assert_eq!(stored().unwrap().lines().count(), 2);
    assert!(stored().unwrap().contains("pixabay 123-abc"));
    assert_eq!(key_of(Source::Pixabay).as_deref(), Some("123-abc"));
    assert_eq!(keys()[0].0, Source::Pexels, "asked first");
    assert!(!set_key(&ctx, Source::Pexels, "two words"));
    assert_eq!(key_of(Source::Pexels).as_deref(), Some("PexKey"));
    assert!(set_key(&ctx, Source::Pexels, "") && ready());
    assert!(set_key(&ctx, Source::Pixabay, "") && !ready());
    assert_eq!(stored(), None);
    assert_eq!(Source::named("pixabay"), Some(Source::Pixabay));
}
