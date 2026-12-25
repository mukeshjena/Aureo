//! Export of a single chat as Markdown or JSON.

use serde_json::json;

use crate::agent::protocol::ask;
use crate::domain::{Chat, Message, MessageKind};
use crate::markdown::rich::said::readable;

const YOU: &str = "You";
const ASSISTANT: &str = "Aureo";
const JSON_FORMAT: &str = "aureo-chat";
const JSON_VERSION: u32 = 1;
const MAX_NAME_CHARS: usize = 40;
const FALLBACK_NAME: &str = "chat";

/// Output format of a single-chat export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatFormat {
    Markdown,
    Json,
}

impl ChatFormat {
    /// File extension without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Json => "json",
        }
    }
}

fn role(kind: MessageKind) -> Option<&'static str> {
    match kind {
        MessageKind::User => Some("user"),
        MessageKind::Assistant => Some("assistant"),
        MessageKind::Notice => None,
    }
}

fn markdown(chat: &Chat, messages: &[Message]) -> String {
    let mut out = format!("# {}\n\n", chat.title);
    for m in messages {
        let who = match m.kind {
            MessageKind::User => YOU,
            MessageKind::Assistant => ASSISTANT,
            MessageKind::Notice => continue,
        };
        let mut said = ask::plain(&m.content);
        if m.kind == MessageKind::Assistant {
            said = readable(&said);
        }
        out.push_str(&format!("**{who}:**\n\n{said}\n\n"));
    }
    out
}

fn json(chat: &Chat, messages: &[Message]) -> String {
    let rows: Vec<_> = messages
        .iter()
        .filter_map(|m| {
            let role = role(m.kind)?;
            let mut row = json!({ "role": role, "content": m.content, "created_at": m.created_at });
            if !m.reasoning.is_empty() {
                row["reasoning"] = json!(m.reasoning);
            }
            Some(row)
        })
        .collect();
    let doc = json!({
        "format": JSON_FORMAT,
        "version": JSON_VERSION,
        "title": chat.title,
        "created_at": chat.created_at,
        "updated_at": chat.updated_at,
        "messages": rows,
    });
    serde_json::to_string_pretty(&doc).unwrap_or_default()
}

/// Renders one chat. Notices are left out.
pub fn render(chat: &Chat, messages: &[Message], format: ChatFormat) -> String {
    match format {
        ChatFormat::Markdown => markdown(chat, messages),
        ChatFormat::Json => json(chat, messages),
    }
}

/// A safe file name derived from the chat title.
pub fn file_name(chat: &Chat, format: ChatFormat) -> String {
    let mut stem = String::new();
    for c in chat.title.chars().take(MAX_NAME_CHARS) {
        if c.is_alphanumeric() {
            stem.push(c);
        } else if !stem.ends_with('-') {
            stem.push('-');
        }
    }
    let stem = stem.trim_matches('-');
    let stem = if stem.is_empty() { FALLBACK_NAME } else { stem };
    format!("{stem}.{}", format.extension())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(title: &str) -> Chat {
        Chat {
            id: "c".into(),
            title: title.into(),
            pinned: false,
            profile_id: None,
            summary: None,
            summary_upto: None,
            instructions: None,
            origin_chat_id: None,
            created_at: 1,
            updated_at: 2,
        }
    }

    fn msg(kind: MessageKind, text: &str) -> Message {
        Message {
            id: text.into(),
            chat_id: "c".into(),
            parent_id: None,
            kind,
            content: text.into(),
            reasoning: String::new(),
            profile_id: Some("secret-profile".into()),
            tokens_in: None,
            tokens_out: None,
            interrupted: false,
            created_at: 3,
            first_token_ms: None,
            total_ms: None,
            truncated: false,
        }
    }

    #[test]
    fn markdown_skips_notices() {
        let msgs = [
            msg(MessageKind::User, "q"),
            msg(MessageKind::Notice, "n"),
            msg(MessageKind::Assistant, "a"),
        ];
        let md = render(&chat("T"), &msgs, ChatFormat::Markdown);
        assert_eq!(md, "# T\n\n**You:**\n\nq\n\n**Aureo:**\n\na\n\n");
    }

    #[test]
    fn json_is_valid_and_has_no_internal_ids() {
        let msgs = [msg(MessageKind::User, "q"), msg(MessageKind::Notice, "n")];
        let text = render(&chat("T"), &msgs, ChatFormat::Json);
        let v: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert_eq!(v["messages"].as_array().map(Vec::len), Some(1));
        assert!(!text.contains("secret-profile"));
    }

    #[test]
    fn file_names_are_sanitised() {
        assert_eq!(
            file_name(&chat("a/b: c?"), ChatFormat::Markdown),
            "a-b-c.md"
        );
        assert_eq!(file_name(&chat("///"), ChatFormat::Json), "chat.json");
    }
}
