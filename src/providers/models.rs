//! Model list fetching and parsing.

use std::time::Duration;

use serde_json::Value;

use super::client::ClientError;
use super::effort;
use super::errors::classify;
use crate::config::presets::AdapterKind;
use crate::config::Preset;

const ANTHROPIC_VERSION: &str = "2023-06-01";
const PER_MILLION: f64 = 1_000_000.0;
const REQUEST_TIMEOUT_SECS: u64 = 20;

/// What a provider reports about one model.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelInfo {
    pub id: String,
    pub context_window: Option<u32>,
    /// Price per million input tokens, when the provider lists it.
    pub price_in: Option<f64>,
    /// Price per million output tokens, when the provider lists it.
    pub price_out: Option<f64>,
    /// The thinking levels the provider lists, as `effort::line` writes them.
    pub efforts: Option<String>,
}

/// What a list says about thinking: the levels, the usual one, and whether it can be off.
/// `None` when it says nothing about it.
fn efforts(v: &Value) -> Option<String> {
    if let Some(can) = v.get("capabilities") {
        return capabilities(can);
    }
    let r = v.get("reasoning")?;
    let flag = |name: &str| r.get(name).and_then(Value::as_bool);
    let listed = r.get("supported_efforts").and_then(Value::as_array);
    let named = |v: &Value| match v.as_str() {
        Some("none") => Some("off".to_string()),
        other => other.map(str::to_string),
    };
    let mut levels: Vec<String> = listed.into_iter().flatten().filter_map(named).collect();
    if levels.is_empty() && r.is_object() {
        // It thinks, but how much cannot be chosen.
        let off = (flag("mandatory") == Some(false)).then(|| "off".to_string());
        levels = off.into_iter().chain(["on".to_string()]).collect();
    }
    let usual = match flag("default_enabled") {
        Some(false) => Some("off".to_string()),
        _ => r.get("default_effort").and_then(named),
    };
    Some(effort::line(usual.as_deref(), &levels))
}

/// The same from a list that says for every ability whether the model has it.
fn capabilities(can: &Value) -> Option<String> {
    let yes = |v: &Value| v.get("supported").and_then(Value::as_bool) == Some(true);
    let kinds = can.pointer("/thinking/types")?;
    let mut levels = Vec::new();
    if kinds.get("disabled").is_some_and(yes) {
        levels.push("off".to_string());
    }
    let graded = can.get("effort").filter(|e| yes(e));
    if let Some(all) = graded.and_then(Value::as_object) {
        levels.extend(all.iter().filter(|(_, v)| yes(v)).map(|(k, _)| k.clone()));
    } else if can.get("thinking").is_some_and(yes) {
        levels.push("on".to_string());
    } else {
        levels.clear();
    }
    Some(effort::line(None, &levels))
}

fn tokens(v: Option<&Value>) -> Option<u32> {
    let n = v?.as_u64().filter(|n| *n > 0)?;
    Some(u32::try_from(n).unwrap_or(u32::MAX))
}

/// Tokens a model can read, under the names the services use.
fn window(m: &Value) -> Option<u32> {
    tokens(m.get("context_length")).or_else(|| tokens(m.get("max_input_tokens")))
}

/// How well a model builds and designs: its mean rating in contests that people judge, else its
/// index in written tests, brought to about the same scale.
fn skill(m: &Value) -> Option<u32> {
    let contests = m.pointer("/benchmarks/design_arena");
    let rated = contests.and_then(Value::as_array).into_iter().flatten();
    let rated: Vec<f64> = rated.filter_map(|c| c.get("elo")?.as_f64()).collect();
    let tests = || {
        m.pointer("/benchmarks/artificial_analysis/intelligence_index")?
            .as_f64()
    };
    let points = match rated.len() {
        0 => tests()? * 8.0 + 1000.0,
        n => rated.iter().sum::<f64>() / n as f64,
    };
    (points > 0.0).then_some(points as u32)
}

/// All models of the public list as the catalog keeps them, a line for each. One that says
/// nothing about thinking there has nothing to choose.
pub fn lines_of(body: &str) -> String {
    let list = serde_json::from_str::<Value>(body).unwrap_or_default();
    let models = list.get("data").and_then(Value::as_array);
    let one = |m: &Value| {
        let id = m.get("id")?.as_str()?;
        let number = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
        let read = number(window(m));
        let write = number(tokens(m.pointer("/top_provider/max_completion_tokens")));
        let levels = efforts(m).unwrap_or_else(|| effort::line(None, &[]));
        let takes = m.pointer("/architecture/input_modalities");
        let sees = match takes.and_then(Value::as_array) {
            Some(all) if all.iter().any(|k| k == "image") => "i",
            Some(_) => "t",
            None => "",
        };
        let skill = skill(m).map(|n| format!("*{n}")).unwrap_or_default();
        Some(format!("{id}|{read}|{write}{sees}{skill}|{levels}\n"))
    };
    models.into_iter().flatten().filter_map(one).collect()
}

fn price_per_million(v: Option<&Value>) -> Option<f64> {
    let per_token = match v? {
        Value::String(s) => s.parse::<f64>().ok()?,
        Value::Number(n) => n.as_f64()?,
        _ => return None,
    };
    Some(per_token * PER_MILLION)
}

/// Id fragments of models that cannot hold a text chat (speech, images, embeddings...).
const NON_CHAT: [&str; 13] = [
    "embed",
    "tts",
    "imagen",
    "image",
    "veo",
    "whisper",
    "transcribe",
    "moderation",
    "dall-e",
    "aqa",
    "robotics",
    "native-audio",
    "realtime",
];

/// Drops a leading `models/` (Gemini lists ids that way) and reports whether
/// the model is meant for chat.
fn chat_id(raw: &str) -> Option<String> {
    let id = raw.strip_prefix("models/").unwrap_or(raw);
    let low = id.to_lowercase();
    if NON_CHAT.iter().any(|w| low.contains(w)) {
        return None;
    }
    Some(id.to_string())
}

/// Parses a `{"data":[{"id":...}]}` models response. Unknown fields are ignored.
pub fn parse_models(body: &str) -> Vec<ModelInfo> {
    let Ok(v) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let mut out: Vec<ModelInfo> = v
        .get("data")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    let id = chat_id(m.get("id").and_then(Value::as_str)?)?;
                    let context_window = window(m);
                    let price_in = price_per_million(m.pointer("/pricing/prompt"));
                    let price_out = price_per_million(m.pointer("/pricing/completion"));
                    Some(ModelInfo {
                        id,
                        context_window,
                        price_in,
                        price_out,
                        efforts: efforts(m),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// Fetches the model list. Returns the models and the round-trip latency in milliseconds.
pub async fn list_models(
    preset: &Preset,
    base_url: &str,
    api_key: &str,
) -> Result<(Vec<ModelInfo>, u128), ClientError> {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .build()
        .map_err(|e| ClientError::Network(e.to_string()))?;
    let url = format!("{}{}", base_url.trim_end_matches('/'), preset.models_path);
    let mut req = http.get(url);
    req = match preset.adapter {
        AdapterKind::OpenaiCompatible => req.bearer_auth(api_key),
        AdapterKind::Anthropic => req
            .header("x-api-key", api_key)
            .header("anthropic-version", ANTHROPIC_VERSION),
    };
    let started = std::time::Instant::now();
    let resp = req
        .send()
        .await
        .map_err(|e| ClientError::Network(e.without_url().to_string()))?;
    let latency = started.elapsed().as_millis();
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .await
        .map_err(|e| ClientError::Network(e.without_url().to_string()))?;
    if !(200..300).contains(&status) {
        return Err(ClientError::Http {
            status,
            class: classify(preset, status, &body),
            retry_after: None,
            message: super::errors::server_message(&body),
        });
    }
    Ok((parse_models(&body), latency))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_openai_list_sorted() {
        let m = parse_models(r#"{"data":[{"id":"b"},{"id":"a"}]}"#);
        assert_eq!(
            m.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert!(m[0].context_window.is_none() && m[0].price_in.is_none());
    }

    #[test]
    fn parses_openrouter_context_and_pricing() {
        let m = parse_models(
            r#"{"data":[{"id":"x/y","context_length":128000,"pricing":{"prompt":"0.000002","completion":"0.00001"}}]}"#,
        );
        assert_eq!(m[0].context_window, Some(128000));
        assert!((m[0].price_in.expect("in") - 2.0).abs() < 1e-9);
        assert!((m[0].price_out.expect("out") - 10.0).abs() < 1e-9);
    }

    #[test]
    fn strips_models_prefix_and_drops_non_chat() {
        let m = parse_models(
            r#"{"data":[{"id":"models/gemini-3-flash"},{"id":"models/gemini-2.5-flash-preview-tts"},{"id":"text-embedding-3"},{"id":"models/gemini-2.5-flash-image"}]}"#,
        );
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].id, "gemini-3-flash");
    }

    #[test]
    fn thinking_levels_are_read_from_the_list() {
        let body = r#"{"data":[
            {"id":"a","reasoning":{"mandatory":false,"default_effort":"high","supported_efforts":["max","low","none"]}},
            {"id":"b","reasoning":{"mandatory":true}},
            {"id":"c","reasoning":null},
            {"id":"d"},
            {"id":"e","capabilities":{"effort":{"supported":true,"low":{"supported":true},"max":{"supported":false}},"thinking":{"supported":true,"types":{"disabled":{"supported":true}}}}},
            {"id":"f","capabilities":{"effort":{"supported":false},"thinking":{"supported":true,"types":{"disabled":{"supported":true}}}}}
        ]}"#;
        let m = parse_models(body);
        let told: Vec<_> = m.iter().map(|m| m.efforts.as_deref()).collect();
        assert_eq!(
            told,
            [
                Some("high|max,low,off"),
                Some("|on"),
                Some("|"),
                None,
                Some("|off,low"),
                Some("|off,on")
            ]
        );
        assert!(lines_of(body).starts_with("a|||high|max,low,off\nb||||on\nc||||\nd||||\n"));
        let sizes = r#"{"data":[{"id":"a","context_length":9,"top_provider":{"max_completion_tokens":3}}]}"#;
        assert_eq!(lines_of(sizes), "a|9|3||\n");
    }

    #[test]
    fn garbage_gives_empty_list() {
        assert!(parse_models("not json").is_empty());
        assert!(parse_models(r#"{"nope":1}"#).is_empty());
    }

    #[test]
    fn filtering_is_case_insensitive_and_keeps_chat_models() {
        let m = parse_models(
            r#"{"data":[{"id":"GPT-4o"},{"id":"Whisper-1"},{"id":"gpt-4o-realtime-preview"},{"id":"gpt-image-1"},{"id":"omni-moderation-latest"},{"id":"deepseek-chat"},{"id":"models/embedding-001"},{"id":5},{"name":"x"}]}"#,
        );
        let ids: Vec<&str> = m.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["GPT-4o", "deepseek-chat"]);
    }

    #[test]
    fn huge_context_length_saturates_instead_of_wrapping() {
        let m = parse_models(r#"{"data":[{"id":"a","context_length":99999999999}]}"#);
        assert_eq!(m[0].context_window, Some(u32::MAX));
    }
}
