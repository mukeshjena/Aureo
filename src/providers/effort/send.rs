//! How the level is said to each service.

use serde_json::{json, Value};

use crate::config::Preset;

/// Room for the answer after thoughts of a set length.
const ANSWER_ROOM: u64 = 32_000;

/// Whether thinking can be said to be just on or off there.
pub fn switches(preset: &Preset) -> bool {
    matches!(
        preset.effort_param.as_deref(),
        Some("thinking.type" | "reasoning.effort")
    )
}

/// Sets the fields of `body` for the level. `own` when it is one of the model itself.
pub fn apply(body: &mut Value, preset: &Preset, level: &str, own: bool) {
    let off = level == "off";
    let on_off = |on: bool| json!({"type": if on { "enabled" } else { "disabled" }});
    match preset.effort_param.as_deref() {
        // llama.cpp servers switch reasoning off through the chat template.
        // A budget ends the reasoning after that many tokens, so the answer always comes.
        Some("template.thinking") => {
            body["chat_template_kwargs"] = json!({"enable_thinking": !off});
            if let Some(b) = preset.effort_budgets.get(level) {
                body["reasoning_budget_tokens"] = json!(b);
                body["thinking_budget_tokens"] = json!(b);
            }
        }
        Some("thinking.type") => {
            body["thinking"] = on_off(!off);
            if !off && level != "on" {
                body["reasoning_effort"] = json!(level);
            }
        }
        Some("thinking.budget") if off => body["thinking"] = on_off(false),
        Some("thinking.budget") if own => {
            body["thinking"] = json!({"type": "adaptive"});
            body["output_config"] = json!({"effort": level});
        }
        Some("thinking.budget") => {
            if let Some(b) = preset.effort_budgets.get(level) {
                body["thinking"] = json!({"type": "enabled", "budget_tokens": b});
                let most = body["max_tokens"].as_u64().unwrap_or(0);
                if most <= u64::from(*b) {
                    body["max_tokens"] = json!(u64::from(*b) + ANSWER_ROOM);
                }
            }
        }
        Some("reasoning.effort") => {
            body["reasoning"] = match level {
                "off" => json!({"effort": "none"}),
                "on" => json!({"enabled": true}),
                l => json!({"effort": l}),
            }
        }
        _ => body["reasoning_effort"] = json!(if off { "none" } else { level }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PresetCatalog;

    fn sent(preset: &str, level: &str, own: bool) -> Value {
        let all = PresetCatalog::load(None).expect("presets");
        let mut body = json!({"max_tokens": 8192});
        apply(&mut body, all.get(preset).expect("preset"), level, own);
        body
    }

    #[test]
    fn every_service_is_told_in_its_own_words() {
        assert_eq!(sent("openai", "high", true)["reasoning_effort"], "high");
        assert_eq!(sent("gemini", "off", false)["reasoning_effort"], "none");
        assert_eq!(
            sent("openrouter", "low", true)["reasoning"]["effort"],
            "low"
        );
        assert_eq!(
            sent("openrouter", "on", false)["reasoning"]["enabled"],
            true
        );
        for service in ["zai", "deepseek"] {
            assert_eq!(sent(service, "off", true)["thinking"]["type"], "disabled");
            let low = sent(service, "low", true);
            assert_eq!(low["thinking"]["type"], "enabled");
            assert_eq!(low["reasoning_effort"], "low");
        }
    }

    #[test]
    fn a_level_of_the_model_or_a_number_of_tokens() {
        let own = sent("anthropic", "medium", true);
        assert_eq!(own["thinking"]["type"], "adaptive");
        assert_eq!(own["output_config"]["effort"], "medium");
        assert!(own["thinking"].get("budget_tokens").is_none());
        let number = sent("anthropic", "medium", false);
        let budget = number["thinking"]["budget_tokens"].as_u64().unwrap();
        assert!(number["max_tokens"].as_u64().unwrap() > budget);
        assert_eq!(
            sent("anthropic", "off", false)["thinking"]["type"],
            "disabled"
        );
    }
}
