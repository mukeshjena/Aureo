//! Anthropic Messages stream event decoding.

use serde_json::{json, Value};

use crate::online::content::split_pictures;
use crate::providers::StreamEvent;

/// One request message; pictures go before the words, as the API advises.
pub fn message(role: &str, content: &str) -> Value {
    let (words, pictures) = split_pictures(content);
    if pictures.is_empty() || role != "user" {
        return json!({"role": role, "content": words});
    }
    let mut blocks: Vec<Value> = pictures
        .iter()
        .filter_map(|url| url.strip_prefix("data:")?.split_once(";base64,"))
        .map(|(kind, data)| {
            json!({"type": "image", "source": {"type": "base64", "media_type": kind, "data": data}})
        })
        .collect();
    blocks.push(json!({"type": "text", "text": words}));
    json!({"role": role, "content": blocks})
}

/// Characters from which it pays to have a request remembered: shorter ones are not kept anyway.
const WORTH: usize = 8_000;

/// Marks `v`, a text or a list of blocks, as the end of what the service should remember.
fn mark(v: &mut Value) {
    if let Some(text) = v.as_str().filter(|t| !t.is_empty()) {
        *v = json!([{"type": "text", "text": text}]);
    }
    let last = v.as_array_mut().and_then(|blocks| blocks.last_mut());
    if let Some(block) = last.filter(|b| b.is_object()) {
        block["cache_control"] = json!({"type": "ephemeral"});
    }
}

/// Asks for the instructions and the talk so far to be remembered, so the next request pays a
/// tenth for them. Other services do this unasked; Claude wants it said.
pub fn remember(body: &mut Value, base_url: &str) {
    let claude = body["model"].as_str().unwrap_or_default().to_lowercase();
    let direct = body.get("system").is_some() || base_url.contains("anthropic");
    let through = base_url.contains("openrouter") && claude.contains("claude");
    let size = body["system"].as_str().map_or(0, str::len)
        + body["messages"].as_array().map_or(0, |all| {
            let sizes = all
                .iter()
                .map(|m| m["content"].as_str().map_or(0, str::len));
            sizes.sum()
        });
    if !(direct || through) || size < WORTH {
        return;
    }
    if body.get("system").is_some() {
        mark(&mut body["system"]);
    }
    if let Some(all) = body["messages"].as_array_mut() {
        if let Some(first) = all.first_mut().filter(|m| m["role"] == "system") {
            mark(&mut first["content"]);
        }
        if let Some(last) = all.last_mut().filter(|m| m["role"] == "user") {
            mark(&mut last["content"]);
        }
    }
}

/// Decodes one Anthropic SSE event (`event` name plus JSON `data`).
/// Returns `Err` with the payload when `data` is not valid JSON.
pub fn decode_event(event: &str, data: &str) -> Result<Vec<StreamEvent>, String> {
    let v: Value = serde_json::from_str(data).map_err(|_| data.to_string())?;
    let mut out = Vec::new();
    match event {
        "message_start" => {
            // What is remembered is counted apart from what is new.
            let count = |name: &str| {
                let n = v.pointer(&format!("/message/usage/{name}"));
                n.and_then(Value::as_u64).unwrap_or(0) as u32
            };
            let known = count("cache_read_input_tokens");
            let input = count("input_tokens") + count("cache_creation_input_tokens") + known;
            out.push(StreamEvent::Usage { input, output: 0 });
            if known > 0 {
                out.push(StreamEvent::Cached(known));
            }
        }
        "content_block_delta" => match v.pointer("/delta/type").and_then(Value::as_str) {
            Some("text_delta") => push_text(&v, "/delta/text", &mut out, false),
            Some("thinking_delta") => push_text(&v, "/delta/thinking", &mut out, true),
            _ => {}
        },
        "message_delta" => {
            if let Some(n) = v.pointer("/usage/output_tokens").and_then(Value::as_u64) {
                out.push(StreamEvent::Usage {
                    input: 0,
                    output: n as u32,
                });
            }
            if let Some(r) = v.pointer("/delta/stop_reason").and_then(Value::as_str) {
                out.push(StreamEvent::Finish(r.to_string()));
            }
        }
        _ => {}
    }
    Ok(out)
}

fn push_text(v: &Value, path: &str, out: &mut Vec<StreamEvent>, reasoning: bool) {
    if let Some(t) = v
        .pointer(path)
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
    {
        out.push(if reasoning {
            StreamEvent::Reasoning(t.into())
        } else {
            StreamEvent::Text(t.into())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_text_and_thinking_deltas() {
        let t = decode_event(
            "content_block_delta",
            r#"{"delta":{"type":"text_delta","text":"Hello"}}"#,
        )
        .expect("ok");
        assert_eq!(t, vec![StreamEvent::Text("Hello".into())]);
        let k = decode_event(
            "content_block_delta",
            r#"{"delta":{"type":"thinking_delta","thinking":"hmm"}}"#,
        )
        .expect("ok");
        assert_eq!(k, vec![StreamEvent::Reasoning("hmm".into())]);
    }

    #[test]
    fn a_long_talk_is_remembered() {
        let long = "x".repeat(WORTH);
        let body = |system: &str| json!({"model": "claude-x", "system": system, "messages": [{"role": "user", "content": "hi"}]});
        let mut b = body(&long);
        remember(&mut b, "https://api.anthropic.com/v1");
        assert_eq!(b["system"][0]["cache_control"]["type"], "ephemeral");
        assert_eq!(b["messages"][0]["content"][0]["text"], "hi");
        assert!(b["messages"][0]["content"][0]["cache_control"].is_object());
        let mut short = body("be brief");
        remember(&mut short, "https://api.anthropic.com/v1");
        assert_eq!(short, body("be brief"));
        let open = |model: &str| json!({"model": model, "messages": [{"role": "system", "content": long}, {"role": "user", "content": "hi"}]});
        let mut o = open("anthropic/claude-x");
        remember(&mut o, "https://openrouter.ai/api/v1");
        assert!(o["messages"][0]["content"][0]["cache_control"].is_object());
        let mut other = open("z-ai/glm");
        remember(&mut other, "https://openrouter.ai/api/v1");
        assert_eq!(other, open("z-ai/glm"));
        let start = r#"{"message":{"usage":{"input_tokens":5,"cache_read_input_tokens":90,"cache_creation_input_tokens":5}}}"#;
        assert_eq!(
            decode_event("message_start", start).unwrap(),
            [
                StreamEvent::Usage {
                    input: 100,
                    output: 0
                },
                StreamEvent::Cached(90)
            ]
        );
    }

    #[test]
    fn a_picture_becomes_an_image_block() {
        let shot = crate::online::content::picture_block("data:image/jpeg;base64,QUJD");
        let m = message("user", &format!("look{shot}"));
        assert_eq!(m["content"][0]["source"]["media_type"], "image/jpeg");
        assert_eq!(m["content"][0]["source"]["data"], "QUJD");
        assert_eq!(m["content"][1]["text"], "look");
        assert_eq!(message("assistant", "hi")["content"], "hi");
    }

    #[test]
    fn decodes_usage_and_stop_reason() {
        let s = decode_event(
            "message_start",
            r#"{"message":{"usage":{"input_tokens":9}}}"#,
        )
        .expect("ok");
        assert_eq!(
            s,
            vec![StreamEvent::Usage {
                input: 9,
                output: 0
            }]
        );
        let d = decode_event(
            "message_delta",
            r#"{"delta":{"stop_reason":"max_tokens"},"usage":{"output_tokens":5}}"#,
        )
        .expect("ok");
        assert_eq!(
            d,
            vec![
                StreamEvent::Usage {
                    input: 0,
                    output: 5
                },
                StreamEvent::Finish("max_tokens".into())
            ]
        );
    }
}
