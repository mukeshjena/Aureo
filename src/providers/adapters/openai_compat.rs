//! OpenAI-compatible stream chunk decoding.

use serde_json::{json, Value};

use crate::online::content::split_pictures;
use crate::providers::StreamEvent;

/// Marker sent by OpenAI-style servers when the stream is complete.
pub const DONE_MARKER: &str = "[DONE]";

/// One request message; a picture makes its content a list of parts.
pub fn message(role: &str, content: &str) -> Value {
    let (words, pictures) = split_pictures(content);
    if pictures.is_empty() || role != "user" {
        return json!({"role": role, "content": words});
    }
    let mut parts = vec![json!({"type": "text", "text": words})];
    parts.extend(
        pictures
            .iter()
            .map(|url| json!({"type": "image_url", "image_url": {"url": url}})),
    );
    json!({"role": role, "content": parts})
}

/// Decodes one SSE `data:` payload into zero or more events.
/// `reasoning_fields` lists delta keys that carry reasoning text (from the preset).
/// Returns `Err` with the raw payload when it is not valid JSON.
pub fn decode_chunk(data: &str, reasoning_fields: &[String]) -> Result<Vec<StreamEvent>, String> {
    if data.trim() == DONE_MARKER {
        return Ok(Vec::new());
    }
    let v: Value = serde_json::from_str(data).map_err(|_| data.to_string())?;
    let mut out = Vec::new();
    if let Some(choice) = v.pointer("/choices/0") {
        let delta = choice.get("delta");
        // Some servers send the same piece under two names; only one of them counts.
        let piece = |field: &String| {
            let text = delta.and_then(|d| d.get(field)).and_then(Value::as_str);
            text.filter(|t| !t.is_empty())
        };
        if let Some(t) = reasoning_fields.iter().find_map(piece) {
            out.push(StreamEvent::Reasoning(t.to_string()));
        }
        if let Some(t) = delta.and_then(|d| d.get("content")).and_then(Value::as_str) {
            if !t.is_empty() {
                out.push(StreamEvent::Text(t.to_string()));
            }
        }
        if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str) {
            out.push(StreamEvent::Finish(reason.to_string()));
        }
    }
    if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
        let input = u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0) as u32;
        let output = u
            .get("completion_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32;
        out.push(StreamEvent::Usage { input, output });
        // DeepSeek has a name of its own for it.
        let known = u.pointer("/prompt_tokens_details/cached_tokens");
        let known = known.or_else(|| u.get("prompt_cache_hit_tokens"));
        if let Some(n) = known.and_then(Value::as_u64).filter(|n| *n > 0) {
            out.push(StreamEvent::Cached(n as u32));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> Vec<String> {
        vec!["reasoning_content".into()]
    }

    #[test]
    fn decodes_text_reasoning_and_finish() {
        let ev = decode_chunk(r#"{"choices":[{"delta":{"content":"Hi","reasoning_content":"think"},"finish_reason":null}]}"#, &fields()).expect("ok");
        assert_eq!(
            ev,
            vec![
                StreamEvent::Reasoning("think".into()),
                StreamEvent::Text("Hi".into())
            ]
        );
        let ev = decode_chunk(
            r#"{"choices":[{"delta":{},"finish_reason":"length"}]}"#,
            &fields(),
        )
        .expect("ok");
        assert_eq!(ev, vec![StreamEvent::Finish("length".into())]);
    }

    #[test]
    fn a_thought_under_two_names_counts_once() {
        let both = ["reasoning_content".to_string(), "reasoning".to_string()];
        let of = |delta: &str| {
            decode_chunk(&format!(r#"{{"choices":[{{"delta":{delta}}}]}}"#), &both).expect("ok")
        };
        let one = vec![StreamEvent::Reasoning("so".into())];
        assert_eq!(of(r#"{"reasoning":"so","reasoning_content":"so"}"#), one);
        assert_eq!(of(r#"{"reasoning":"so","reasoning_content":""}"#), one);
        assert_eq!(of(r#"{"reasoning":"so"}"#), one);
    }

    #[test]
    fn a_picture_becomes_an_image_part() {
        let shot = crate::online::content::picture_block("data:image/jpeg;base64,QUJD");
        let m = message("user", &format!("look{shot}"));
        assert_eq!(m["content"][0]["text"], "look");
        assert_eq!(
            m["content"][1]["image_url"]["url"],
            "data:image/jpeg;base64,QUJD"
        );
        assert_eq!(message("user", "hi")["content"], "hi");
    }

    #[test]
    fn decodes_final_usage_chunk() {
        let ev = decode_chunk(
            r#"{"choices":[],"usage":{"prompt_tokens":12,"completion_tokens":34}}"#,
            &fields(),
        )
        .expect("ok");
        assert_eq!(
            ev,
            vec![StreamEvent::Usage {
                input: 12,
                output: 34
            }]
        );
    }

    #[test]
    fn done_marker_is_empty_and_garbage_is_error() {
        assert!(decode_chunk("[DONE]", &fields()).expect("ok").is_empty());
        assert!(decode_chunk("{not json", &fields()).is_err());
    }
}
