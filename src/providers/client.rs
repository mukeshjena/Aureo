//! Streaming HTTP client over reqwest. Keys never appear in errors or logs.

use std::time::Duration;

use futures_util::StreamExt;
use serde_json::{json, Value};
use thiserror::Error;
use tokio::sync::mpsc::Sender;

use super::adapters::sse::SseParser;
use super::adapters::{anthropic, openai_compat};
use super::effort::{self, catalog};
use super::errors::{
    classify, embedded_error, parse_retry_after, retry_delay_from_body, server_message, ErrorClass,
};
use super::thoughts::Thoughts;
use super::{Cleaner, StreamEvent};
use crate::config::presets::AdapterKind;
use crate::config::Preset;

const ANTHROPIC_VERSION: &str = "2023-06-01";

/// Longest reply to ask for where the service needs a number: what its preset says, or less when
/// the model itself cannot write that much.
fn most_tokens(req: &StreamRequest) -> u32 {
    let usual = req.preset.max_tokens;
    let own = catalog::current().with(|list| list.find(&req.model, false)?.output);
    own.map_or(usual, |n| n.min(usual))
}

/// A role and text, the provider-neutral shape handed to adapters.
#[derive(Debug, Clone)]
pub struct WireMessage {
    pub role: &'static str,
    pub content: String,
}

/// Everything needed for one streamed request.
#[derive(Debug, Clone)]
pub struct StreamRequest {
    pub preset: Preset,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub system: Option<String>,
    pub messages: Vec<WireMessage>,
    pub max_tokens: Option<u32>,
    /// Selected reasoning effort level, if the profile has one.
    pub effort: Option<String>,
    /// The level is one the model itself knows, not one the service makes out of on and off.
    pub own_level: bool,
    pub connect_timeout: Duration,
    pub first_token_timeout: Duration,
    pub idle_timeout: Duration,
}

/// Failure of a streamed request.
#[derive(Debug, Error, Clone)]
pub enum ClientError {
    #[error("http {status}{}", said(.message))]
    Http {
        status: u16,
        class: ErrorClass,
        retry_after: Option<u64>,
        /// What the server said, shortened; empty when it said nothing readable.
        message: String,
    },
    #[error("network error: {0}")]
    Network(String),
    #[error("timed out waiting for data")]
    Timeout,
    #[error("malformed stream data")]
    Malformed,
    /// The connection closed before the server said the reply was complete.
    #[error("the connection closed before the reply was finished")]
    Cut,
    /// A finished reply without any words in it.
    #[error("the model returned an empty reply")]
    Empty,
}

fn said(message: &str) -> String {
    if message.is_empty() {
        String::new()
    } else {
        format!(": {message}")
    }
}

impl ClientError {
    /// Class used by failover; network failures, timeouts and broken streams count as server errors.
    pub fn class(&self) -> ErrorClass {
        match self {
            Self::Http { class, .. } => *class,
            Self::Network(_) | Self::Timeout | Self::Malformed | Self::Cut | Self::Empty => {
                ErrorClass::Server
            }
        }
    }

    /// True when the same request may well work a moment later. A server that says it is
    /// switched off, or refuses the request itself, is not asked again.
    pub fn transient(&self) -> bool {
        match self {
            Self::Http {
                status, message, ..
            } => {
                matches!(status, 408 | 500 | 502 | 503 | 504 | 520..=529)
                    && !message.contains(OFFLINE_WORDS)
            }
            Self::Empty => false,
            _ => true,
        }
    }
}

/// Builds the JSON body for the request's adapter.
pub fn build_body(req: &StreamRequest) -> Value {
    let mut body = build_base_body(req);
    if let Some(e) = req.effort.as_deref() {
        effort::apply(&mut body, &req.preset, e, req.own_level);
    }
    anthropic::remember(&mut body, &req.base_url);
    body
}

fn build_base_body(req: &StreamRequest) -> Value {
    match req.preset.adapter {
        AdapterKind::OpenaiCompatible => {
            let mut msgs: Vec<Value> = Vec::new();
            if let Some(s) = &req.system {
                msgs.push(json!({"role": "system", "content": s}));
            }
            msgs.extend(
                req.messages
                    .iter()
                    .map(|m| openai_compat::message(m.role, &m.content)),
            );
            let mut body = json!({"model": req.model, "messages": msgs, "stream": true});
            if req.preset.send_stream_usage {
                body["stream_options"] = json!({"include_usage": true});
            }
            if let Some(n) = req.max_tokens {
                body["max_tokens"] = json!(n);
            }
            body
        }
        AdapterKind::Anthropic => {
            let msgs: Vec<Value> = req
                .messages
                .iter()
                .map(|m| anthropic::message(m.role, &m.content))
                .collect();
            let mut body = json!({
                "model": req.model,
                "messages": msgs,
                "stream": true,
                "max_tokens": req.max_tokens.unwrap_or_else(|| most_tokens(req)),
            });
            if let Some(s) = &req.system {
                body["system"] = json!(s);
            }
            body
        }
    }
}

fn endpoint(req: &StreamRequest) -> String {
    let base = req.base_url.trim_end_matches('/');
    match req.preset.adapter {
        AdapterKind::OpenaiCompatible => format!("{base}/chat/completions"),
        AdapterKind::Anthropic => format!("{base}/messages"),
    }
}

/// Streams a response, sending decoded events on `tx`. Returns when the stream ends.
pub async fn stream_chat(req: StreamRequest, tx: Sender<StreamEvent>) -> Result<(), ClientError> {
    let http = reqwest::Client::builder()
        .connect_timeout(req.connect_timeout)
        .build()
        .map_err(|e| ClientError::Network(e.to_string()))?;
    let mut builder = http.post(endpoint(&req)).json(&build_body(&req));
    builder = match req.preset.adapter {
        AdapterKind::OpenaiCompatible => builder.bearer_auth(&req.api_key),
        AdapterKind::Anthropic => builder
            .header("x-api-key", &req.api_key)
            .header("anthropic-version", ANTHROPIC_VERSION),
    };
    let resp = tokio::time::timeout(req.first_token_timeout, builder.send())
        .await
        .map_err(|_| ClientError::Timeout)?
        .map_err(|e| ClientError::Network(e.without_url().to_string()))?;
    let status = resp.status().as_u16();
    if !resp.status().is_success() {
        let header_hint = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(parse_retry_after);
        let body = read_capped(resp, MAX_ERROR_BODY).await;
        return Err(ClientError::Http {
            status,
            class: classify(&req.preset, status, &body),
            retry_after: header_hint.or_else(|| retry_delay_from_body(&body)),
            message: server_message(&body),
        });
    }
    let mut parser = SseParser::new();
    let mut bytes = resp.bytes_stream();
    let mut cleaner = Cleaner::default();
    let mut thoughts = Thoughts::default();
    let mut flowing = false;
    // Set once the server says the reply is complete; a stream that just ends was cut.
    let mut finished = false;
    let deadline = tokio::time::Instant::now() + MAX_STREAM_TOTAL;
    loop {
        // Before the first byte a slow model may think for a long time; once
        // text is flowing, a long silence means the link is dead.
        let mut wait = if flowing {
            req.idle_timeout.min(MID_STREAM_STALL)
        } else {
            req.idle_timeout
        };
        wait = wait.min(deadline.saturating_duration_since(tokio::time::Instant::now()));
        let next = tokio::time::timeout(wait, bytes.next())
            .await
            .map_err(|_| ClientError::Timeout)?;
        let Some(chunk) = next else {
            return if finished {
                Ok(())
            } else {
                Err(ClientError::Cut)
            };
        };
        let chunk = match chunk {
            Ok(c) => c,
            // Everything had arrived already, so how the connection ended does not matter.
            Err(_) if finished => return Ok(()),
            Err(e) => return Err(ClientError::Network(e.without_url().to_string())),
        };
        for ev in parser
            .feed_bytes(&chunk)
            .map_err(|_| ClientError::Malformed)?
        {
            finished |= ev.data.trim() == openai_compat::DONE_MARKER
                || ev.event.as_deref() == Some("message_stop");
            let decoded = match req.preset.adapter {
                AdapterKind::OpenaiCompatible => {
                    openai_compat::decode_chunk(&ev.data, &req.preset.reasoning_fields)
                }
                AdapterKind::Anthropic => {
                    anthropic::decode_event(ev.event.as_deref().unwrap_or(""), &ev.data)
                }
            };
            if decoded.as_ref().map_or(true, Vec::is_empty) {
                if let Some(e) = embedded_error(&req.preset, &ev.data) {
                    return Err(ClientError::Http {
                        status: e.status,
                        class: e.class,
                        retry_after: e.retry_after,
                        message: server_message(&ev.data),
                    });
                }
            }
            for e in decoded.map_err(|_| ClientError::Malformed)? {
                let all = match e {
                    StreamEvent::Text(piece) => thoughts.sort(&cleaner.clean(&piece)),
                    StreamEvent::Finish(_) => thoughts.end().into_iter().chain([e]).collect(),
                    other => vec![other],
                };
                for e in all {
                    match e {
                        StreamEvent::Finish(_) => finished = true,
                        StreamEvent::Text(_) | StreamEvent::Reasoning(_) => flowing = true,
                        StreamEvent::Usage { .. } | StreamEvent::Cached(_) => {}
                    }
                    // Bounded channel: a stalled consumer slows the download instead of growing memory.
                    if tx.send(e).await.is_err() {
                        return Ok(());
                    }
                }
            }
        }
    }
}

/// Largest error body read for classification.
const MAX_ERROR_BODY: usize = 64 * 1024;

/// Hard ceiling for one streamed reply, whatever the idle timers say.
const MAX_STREAM_TOTAL: Duration = Duration::from_secs(30 * 60);

/// Reads at most `cap` bytes of the body as text; read failures end the body early.
async fn read_capped(resp: reqwest::Response, cap: usize) -> String {
    let mut buf: Vec<u8> = Vec::new();
    let mut stream = resp.bytes_stream();
    let read = async {
        while let Some(Ok(chunk)) = stream.next().await {
            let room = cap.saturating_sub(buf.len());
            buf.extend_from_slice(&chunk[..chunk.len().min(room)]);
            if buf.len() >= cap {
                break;
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(10), read).await;
    String::from_utf8_lossy(&buf).into_owned()
}

/// Longest silence tolerated once a reply has started streaming. A shared server pauses every
/// reply while it reads someone else's long prompt, so this is generous.
const MID_STREAM_STALL: Duration = Duration::from_secs(120);

/// Part of the message of a server of one's own when the model server is switched off.
const OFFLINE_WORDS: &str = "server is off";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{presets::OWN_SERVER, PresetCatalog};

    fn req(id: &str) -> StreamRequest {
        let preset = PresetCatalog::load(Some(OWN_SERVER))
            .expect("cat")
            .get(id)
            .expect("p")
            .clone();
        StreamRequest {
            preset,
            base_url: "http://x/v1/".into(),
            api_key: "k".into(),
            model: "m".into(),
            system: Some("sys".into()),
            messages: vec![WireMessage {
                role: "user",
                content: "hi".into(),
            }],
            max_tokens: None,
            effort: None,
            own_level: false,
            connect_timeout: Duration::from_secs(1),
            first_token_timeout: Duration::from_secs(1),
            idle_timeout: Duration::from_secs(1),
        }
    }

    #[test]
    fn openai_body_puts_system_in_messages_and_asks_for_usage() {
        let b = build_body(&req("openai"));
        assert_eq!(b["messages"][0]["role"], "system");
        assert_eq!(b["stream_options"]["include_usage"], true);
        assert_eq!(endpoint(&req("openai")), "http://x/v1/chat/completions");
    }

    #[test]
    fn anthropic_body_has_separate_system_and_max_tokens() {
        let b = build_body(&req("anthropic"));
        assert_eq!(b["system"], "sys");
        assert_eq!(b["messages"].as_array().map(Vec::len), Some(1));
        assert_eq!(b["max_tokens"], 32_000);
    }

    #[test]
    fn thinking_on_an_own_server_is_capped_or_off() {
        let mut r = req("own_server");
        r.effort = Some("low".into());
        let b = build_body(&r);
        assert_eq!(b["chat_template_kwargs"]["enable_thinking"], true);
        assert!(b["reasoning_budget_tokens"].as_u64().is_some_and(|n| n > 0));
        r.effort = Some("off".into());
        let b = build_body(&r);
        assert_eq!(b["chat_template_kwargs"]["enable_thinking"], false);
        assert!(b.get("reasoning_budget_tokens").is_none());
    }

    #[test]
    fn only_passing_trouble_is_retried() {
        let http = |status, message: &str| ClientError::Http {
            status,
            class: ErrorClass::Server,
            retry_after: None,
            message: message.into(),
        };
        assert!(http(502, "").transient() && http(524, "").transient());
        assert!(ClientError::Cut.transient() && ClientError::Timeout.transient());
        assert!(!http(503, "The model server is off or still loading.").transient());
        assert!(!http(400, "").transient() && !http(404, "").transient());
        assert_eq!(http(400, "too long").to_string(), "http 400: too long");
        assert_eq!(http(400, "").to_string(), "http 400");
    }

    #[test]
    fn network_errors_classify_as_server() {
        assert_eq!(ClientError::Timeout.class(), ErrorClass::Server);
    }
}
