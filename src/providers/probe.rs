//! One-shot "does this model answer?" check, for one model or for those of all providers.

use std::time::{Duration, Instant};

use tokio::sync::mpsc::channel;

use super::client::{stream_chat, ClientError, StreamRequest, WireMessage};
use super::StreamEvent;
use crate::config::Preset;

const PROBE_PROMPT: &str = "Reply with the single word: ok";
/// The most a test lets a model write.
pub const PROBE_MAX_TOKENS: u32 = 16;
const CONNECT_SECS: u64 = 10;
/// How long a model may be silent when the person tests it alone, and when all are tested.
pub const PATIENT: Duration = Duration::from_secs(45);
pub const QUICK: Duration = Duration::from_secs(25);

/// Sends a tiny request and returns the milliseconds until the first output arrives.
pub async fn probe_model(
    preset: &Preset,
    base_url: &str,
    api_key: &str,
    model: &str,
    patience: Duration,
    limit: Option<u32>,
) -> Result<u128, ClientError> {
    let req = StreamRequest {
        preset: preset.clone(),
        base_url: base_url.to_string(),
        api_key: api_key.to_string(),
        model: model.to_string(),
        system: None,
        messages: vec![WireMessage {
            role: "user",
            content: PROBE_PROMPT.to_string(),
        }],
        max_tokens: limit,
        effort: None,
        own_level: false,
        connect_timeout: Duration::from_secs(CONNECT_SECS),
        first_token_timeout: patience,
        idle_timeout: patience,
    };
    let started = Instant::now();
    let (tx, mut rx) = channel(16);
    let worker = stream_chat(req, tx);
    tokio::pin!(worker);
    let mut ended = None;
    // A quick answer is there in one piece, together with its end, so what came is read first.
    loop {
        tokio::select! {
            biased;
            got = rx.recv() => match got {
                Some(StreamEvent::Text(_) | StreamEvent::Reasoning(_)) => {
                    return Ok(started.elapsed().as_millis());
                }
                Some(_) => {}
                None => break,
            },
            done = &mut worker, if ended.is_none() => ended = Some(done),
        }
    }
    match ended {
        Some(Err(e)) => Err(e),
        _ => Err(ClientError::Malformed),
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    /// The answer and its end arrive together, which must not look like an empty answer.
    #[tokio::test]
    async fn a_very_quick_answer_counts() {
        const SAID: &str = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\
            connection: close\r\n\r\n\
            data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"ok\"}}]}\n\n\
            data: [DONE]\n\n";
        let server = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let url = format!("http://{}/v1", server.local_addr().expect("address"));
        tokio::spawn(async move {
            while let Ok((mut to, _)) = server.accept().await {
                let mut asked = [0u8; 4096];
                let _ = to.read(&mut asked).await;
                let _ = to.write_all(SAID.as_bytes()).await;
                let _ = to.shutdown().await;
            }
        });
        let all = crate::config::PresetCatalog::load(None).expect("presets");
        let preset = all.get("custom").expect("custom");
        for _ in 0..40 {
            let got = probe_model(preset, &url, "k", "m", QUICK, None).await;
            assert!(got.is_ok(), "{got:?}");
        }
    }
}
