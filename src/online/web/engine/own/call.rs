//! One question to a service of the person: the words and the key are put where they belong.

use reqwest::header::{HeaderName, HeaderValue, AUTHORIZATION};
use reqwest::{Client, RequestBuilder};
use serde_json::Value;

use super::{strings as text, Own, Send, KEY, QUERY};

/// Text as it may stand in an address.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Fills in the texts of a body, however deep they are. The search words come last: what they
/// say is never read as a place for the key.
fn fill(body: &mut Value, key: &str, query: &str) {
    match body {
        Value::String(s) => *s = s.replace(KEY, key).replace(QUERY, query),
        Value::Array(all) => all.iter_mut().for_each(|v| fill(v, key, query)),
        Value::Object(all) => all.values_mut().for_each(|v| fill(v, key, query)),
        _ => {}
    }
}

pub fn request(
    http: &Client,
    own: &Own,
    key: &str,
    query: &str,
) -> Result<RequestBuilder, &'static str> {
    own.check()?;
    let url = own.url.replace(KEY, &encode(key));
    let url = url.replace(QUERY, &encode(query));
    let mut call = if own.post {
        let mut body = serde_json::from_str(&own.body).unwrap_or_default();
        fill(&mut body, key, query);
        http.post(url).json(&body)
    } else {
        http.get(url)
    };
    call = call.header("Accept", "application/json");
    let (name, value) = match own.send {
        Send::Bearer => (AUTHORIZATION, format!("Bearer {key}")),
        Send::Header => {
            let name = own.header.to_lowercase();
            let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| text::BAD_HEADER)?;
            (name, key.to_string())
        }
        Send::None | Send::Address => return Ok(call),
    };
    let mut value = HeaderValue::from_str(&value).map_err(|_| text::BAD_KEY)?;
    value.set_sensitive(true);
    Ok(call.header(name, value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(own: &Own, query: &str) -> reqwest::Request {
        let call = request(&Client::new(), own, "k/1 \"x", query);
        call.unwrap().build().unwrap()
    }

    #[test]
    fn words_and_key_go_where_they_belong() {
        let mut own = Own {
            name: "Mine".into(),
            url: "https://a.com/s?q={query}&k={key}".into(),
            send: Send::Address,
            ..Own::default()
        };
        let r = sent(&own, "a&b=c {key} \u{e9}");
        assert_eq!(
            r.url().as_str(),
            "https://a.com/s?q=a%26b%3Dc%20%7Bkey%7D%20%C3%A9&k=k%2F1%20%22x"
        );
        own.url = "https://a.com/s".into();
        own.post = true;
        own.send = Send::Header;
        own.header = "X-API-KEY".into();
        own.body = r#"{"q": "{query}", "n": 5, "more": ["{query}!"]}"#.into();
        let r = sent(&own, "say \"{key}\"");
        assert_eq!(r.headers()["x-api-key"], "k/1 \"x");
        assert!(r.headers()["x-api-key"].is_sensitive());
        let body: Value = serde_json::from_slice(r.body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(
            body,
            serde_json::json!({ "q": "say \"{key}\"", "n": 5, "more": ["say \"{key}\"!"] })
        );
        own.send = Send::Bearer;
        assert_eq!(sent(&own, "x").headers()["authorization"], "Bearer k/1 \"x");
        let bad = request(&Client::new(), &own, "a\nb", "x");
        assert_eq!(bad.err(), Some(text::BAD_KEY));
    }
}
