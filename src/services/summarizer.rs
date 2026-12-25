//! Summary prompt and defensive parsing of the summariser's reply.

use serde_json::Value;

use crate::domain::{Message, MessageKind};

/// Instruction sent with the transcript. One call returns the summary and the facts.
pub const SUMMARY_INSTRUCTION: &str = "Summarise the conversation so far so it can continue later. \
Reply with strict JSON only: {\"summary\": \"...\", \"facts\": [\"...\"]}. \
\"summary\" is a compact paragraph of context, decisions and open questions. \
\"facts\" lists durable facts about the user (preferences, projects, constraints), one short sentence each, \
or an empty list. No text outside the JSON.";

/// Result of summarising.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub summary: String,
    pub facts: Vec<String>,
}

/// Renders messages as a plain transcript for the summariser. Notices are skipped.
pub fn transcript(messages: &[&Message]) -> String {
    messages
        .iter()
        .filter(|m| m.kind != MessageKind::Notice)
        .map(|m| {
            format!(
                "{}: {}",
                if m.kind == MessageKind::User {
                    "User"
                } else {
                    "Assistant"
                },
                m.content
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Parses the reply. Falls back to using the whole reply as the summary with no facts.
pub fn parse_reply(reply: &str) -> Summary {
    let trimmed = reply.trim();
    let json = trimmed
        .find('{')
        .zip(trimmed.rfind('}'))
        .filter(|(a, b)| a < b)
        .map(|(a, b)| &trimmed[a..=b]);
    if let Some(Ok(v)) = json.map(serde_json::from_str::<Value>) {
        if let Some(summary) = v.get("summary").and_then(Value::as_str) {
            let facts = v
                .get("facts")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|f| f.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            return Summary {
                summary: summary.trim().to_string(),
                facts,
            };
        }
    }
    Summary {
        summary: trimmed.to_string(),
        facts: Vec::new(),
    }
}

/// Assembles the system prompt: custom instructions, memory facts, then the rolling summary.
pub fn system_prompt(
    global: &str,
    chat: Option<&str>,
    facts: &[String],
    summary: Option<&str>,
    memory_cap_chars: usize,
) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for t in [global.trim(), chat.unwrap_or("").trim()] {
        if !t.is_empty() {
            parts.push(t.to_string());
        }
    }
    parts.extend(crate::memory::block(facts, memory_cap_chars));
    if let Some(s) = summary.filter(|s| !s.trim().is_empty()) {
        parts.push(format!(
            "Summary of the earlier conversation:\n{}",
            s.trim()
        ));
    }
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clean_and_fenced_json() {
        let a = parse_reply(r#"{"summary":"S","facts":["a","b"]}"#);
        assert_eq!((a.summary.as_str(), a.facts.len()), ("S", 2));
        let b = parse_reply("```json\n{\"summary\":\"S2\",\"facts\":[]}\n```");
        assert_eq!(b.summary, "S2");
    }

    #[test]
    fn falls_back_to_plain_text_summary() {
        let c = parse_reply("Just a paragraph, no json.");
        assert_eq!(c.summary, "Just a paragraph, no json.");
        assert!(c.facts.is_empty());
        let d = parse_reply("{broken json");
        assert_eq!(d.summary, "{broken json");
    }

    #[test]
    fn system_prompt_orders_parts_and_caps_memory() {
        let p = system_prompt(
            "Be brief.",
            Some("Chat rule"),
            &["Likes Rust".into(), "Lives in Pune".into()],
            Some("Earlier: X"),
            125,
        )
        .expect("prompt");
        assert!(p.starts_with("Be brief.\n\nChat rule"));
        assert!(p.contains("- Likes Rust") && !p.contains("Pune"));
        assert!(p.ends_with("Earlier: X"));
        assert!(system_prompt("", None, &[], None, 100).is_none());
    }
}
