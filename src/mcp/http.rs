//! A server on the web, spoken to over the protocol's "streamable HTTP".

use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION};
use serde_json::{json, Value};

use super::{answer_in, LOST, VERSION};

const SESSION: &str = "mcp-session-id";

pub struct Http {
    client: reqwest::Client,
    url: String,
    session: Option<HeaderValue>,
    next: u64,
}

impl Http {
    pub fn new(url: &str, key: Option<String>) -> Result<Self, String> {
        let mut always = HeaderMap::new();
        let both = "application/json, text/event-stream";
        always.insert(ACCEPT, HeaderValue::from_static(both));
        always.insert("mcp-protocol-version", HeaderValue::from_static(VERSION));
        if let Some(key) = key {
            let mut v = HeaderValue::from_str(&format!("Bearer {key}"))
                .map_err(|_| "The key has characters that cannot be sent.".to_string())?;
            v.set_sensitive(true);
            always.insert(AUTHORIZATION, v);
        }
        let client = reqwest::Client::builder()
            .default_headers(always)
            .user_agent("Aureo")
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            url: url.trim().to_string(),
            session: None,
            next: 1,
        })
    }

    async fn send(&mut self, body: &Value) -> Result<reqwest::Response, String> {
        let mut ask = self.client.post(&self.url).json(body);
        if let Some(s) = &self.session {
            ask = ask.header(SESSION, s.clone());
        }
        let answer = ask
            .send()
            .await
            .map_err(|e| format!("The server could not be reached: {}", e.without_url()))?;
        if let Some(s) = answer.headers().get(SESSION) {
            self.session = Some(s.clone());
        }
        match answer.status().as_u16() {
            200..=299 => Ok(answer),
            401 | 403 => Err("The server wants a key, or refused this one.".into()),
            // The server forgot this session, so nothing was done.
            404 if self.session.is_some() => Err(LOST.into()),
            s => Err(format!("The server answered HTTP {s}.")),
        }
    }

    pub async fn tell(&mut self, method: &str) -> Result<(), String> {
        let body = json!({"jsonrpc": "2.0", "method": method});
        self.send(&body).await.map(drop)
    }

    pub async fn ask(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        let body = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let answer = self.send(&body).await?;
        let stream = answer
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|t| t.contains("event-stream"));
        let broken = "The server's answer broke off.".to_string();
        if !stream {
            let v: Value = answer.json().await.map_err(|_| broken.clone())?;
            return answer_in(&v, id).unwrap_or(Err(broken));
        }
        let (mut parts, mut kept) = (answer.bytes_stream(), Vec::new());
        while let Some(Ok(part)) = parts.next().await {
            kept.extend_from_slice(&part);
            while let Some((event, used)) = event_in(&kept) {
                kept.drain(..used);
                let found = serde_json::from_str(&event).ok();
                if let Some(r) = found.and_then(|v: Value| answer_in(&v, id)) {
                    return r;
                }
            }
        }
        Err(broken)
    }
}

/// The data of the first complete event in `bytes`, and how many bytes it took.
fn event_in(bytes: &[u8]) -> Option<(String, usize)> {
    let end = |mark: &[u8]| {
        let at = bytes.windows(mark.len()).position(|w| w == mark);
        at.map(|i| (i, i + mark.len()))
    };
    let (stop, used) = [end(b"\n\n"), end(b"\r\n\r\n")]
        .into_iter()
        .flatten()
        .min()?;
    let text = String::from_utf8_lossy(&bytes[..stop]).into_owned();
    let data: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("data:"))
        .map(|l| l.strip_prefix(' ').unwrap_or(l))
        .collect();
    Some((data.join("\n"), used))
}

#[cfg(test)]
mod tests {
    use super::event_in;

    #[test]
    fn events_are_taken_one_by_one() {
        let all = b"event: message\ndata: {\"a\":\ndata: 1}\n\ndata: x";
        let (event, used) = event_in(all).expect("event");
        assert_eq!(event, "{\"a\":\n1}");
        assert!(event_in(&all[used..]).is_none());
        assert_eq!(event_in(b"data: y\r\n\r\n"), Some(("y".into(), 11)));
    }
}
