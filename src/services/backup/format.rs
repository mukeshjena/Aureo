//! The backup file format: build and defensively parse. No key material is ever part of it.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;

use crate::domain::{Chat, Message, MessageKind};

/// Marker value of the `format` field.
pub const FORMAT: &str = "aureo-backup";
/// The same, in files from when the app was called NyxAI.
const OLD_FORMAT: &str = "nyxai-backup";
/// Current file version; newer files are refused.
pub const VERSION: u32 = 1;
/// Largest backup text that will be parsed.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_CHATS: usize = 50_000;
const MAX_MESSAGES: usize = 500_000;
const MAX_FACTS: usize = 10_000;
const MAX_ID_LEN: usize = 128;
const MAX_SETTING_BYTES: usize = 1024 * 1024;

/// The only settings a backup carries. Selection screens, the last-used profile and whatever
/// lets something happen without asking are left out.
pub const SETTING_KEYS: [&str; 18] = [
    "memory.enabled",
    "instructions.global",
    "profile.name",
    "profile.photo",
    "ui.theme",
    "ui.accent",
    "ui.show_thinking",
    "ui.show_stats",
    "ui.show_estimate",
    "voice.name",
    "voice.speed",
    "voice.tone",
    "pilot.speak",
    "pilot.follow_up",
    "chat.prompts",
    "chat.next",
    "code.skills.off",
    "code.autopreview",
];

/// Why a backup could not be created or restored.
#[derive(Debug, Error)]
pub enum BackupError {
    #[error("backup is too large")]
    TooLarge,
    #[error("not an Aureo backup")]
    NotBackup,
    #[error("backup was made by a newer version")]
    Unsupported,
    #[error("backup could not be read")]
    Malformed,
    #[error("storage error: {0}")]
    Storage(#[from] crate::storage::StorageError),
}

/// Everything a backup holds, as domain values.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BackupData {
    pub chats: Vec<Chat>,
    pub messages: Vec<Message>,
    pub facts: Vec<String>,
    pub settings: Vec<(String, String)>,
    /// Code projects, Pilot history, routines and the archive.
    pub work: Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
struct ChatDto {
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    pinned: bool,
    profile_id: Option<String>,
    summary: Option<String>,
    summary_upto: Option<String>,
    instructions: Option<String>,
    origin_chat_id: Option<String>,
    #[serde(default)]
    created_at: i64,
    #[serde(default)]
    updated_at: i64,
}

#[derive(Serialize, Deserialize)]
struct MessageDto {
    id: String,
    chat_id: String,
    parent_id: Option<String>,
    kind: String,
    #[serde(default)]
    content: String,
    #[serde(default)]
    reasoning: String,
    profile_id: Option<String>,
    tokens_in: Option<u32>,
    tokens_out: Option<u32>,
    #[serde(default)]
    interrupted: bool,
    #[serde(default)]
    created_at: i64,
    first_token_ms: Option<u32>,
    total_ms: Option<u32>,
    #[serde(default)]
    truncated: bool,
}

fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_ID_LEN && !s.chars().any(char::is_control)
}

impl ChatDto {
    fn from_domain(c: &Chat) -> Self {
        Self {
            id: c.id.clone(),
            title: c.title.clone(),
            pinned: c.pinned,
            profile_id: c.profile_id.clone(),
            summary: c.summary.clone(),
            summary_upto: c.summary_upto.clone(),
            instructions: c.instructions.clone(),
            origin_chat_id: c.origin_chat_id.clone(),
            created_at: c.created_at,
            updated_at: c.updated_at,
        }
    }

    fn into_domain(self) -> Option<Chat> {
        valid_id(&self.id).then_some(Chat {
            id: self.id,
            title: self.title,
            pinned: self.pinned,
            profile_id: self.profile_id.filter(|p| valid_id(p)),
            summary: self.summary,
            summary_upto: self.summary_upto,
            instructions: self.instructions,
            origin_chat_id: self.origin_chat_id,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

impl MessageDto {
    fn from_domain(m: &Message) -> Self {
        Self {
            id: m.id.clone(),
            chat_id: m.chat_id.clone(),
            parent_id: m.parent_id.clone(),
            kind: m.kind.as_str().to_string(),
            content: m.content.clone(),
            reasoning: m.reasoning.clone(),
            profile_id: m.profile_id.clone(),
            tokens_in: m.tokens_in,
            tokens_out: m.tokens_out,
            interrupted: m.interrupted,
            created_at: m.created_at,
            first_token_ms: m.first_token_ms,
            total_ms: m.total_ms,
            truncated: m.truncated,
        }
    }

    fn into_domain(self) -> Option<Message> {
        let kind = MessageKind::parse(&self.kind)?;
        (valid_id(&self.id) && valid_id(&self.chat_id)).then_some(Message {
            id: self.id,
            chat_id: self.chat_id,
            parent_id: self.parent_id.filter(|p| valid_id(p)),
            kind,
            content: self.content,
            reasoning: self.reasoning,
            profile_id: self.profile_id.filter(|p| valid_id(p)),
            tokens_in: self.tokens_in,
            tokens_out: self.tokens_out,
            interrupted: self.interrupted,
            created_at: self.created_at,
            first_token_ms: self.first_token_ms,
            total_ms: self.total_ms,
            truncated: self.truncated,
        })
    }
}

/// Serialises a backup. Only the fields above are written: no owner id, device hash or keys.
pub fn to_json(data: &BackupData, created_at: i64) -> Result<String, BackupError> {
    let settings: Map<String, Value> = data
        .settings
        .iter()
        .filter(|(k, _)| SETTING_KEYS.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    let doc = serde_json::json!({
        "format": FORMAT,
        "version": VERSION,
        "created_at": created_at,
        "chats": data.chats.iter().map(ChatDto::from_domain).collect::<Vec<_>>(),
        "messages": data.messages.iter().map(MessageDto::from_domain).collect::<Vec<_>>(),
        "memory": data.facts,
        "settings": settings,
        "work": data.work,
    });
    serde_json::to_string(&doc).map_err(|_| BackupError::Malformed)
}

/// Deserialises the items of an array one by one, dropping any that do not fit.
fn items<'a, T: Deserialize<'a>>(obj: &'a Map<String, Value>, key: &str, max: usize) -> Vec<T> {
    obj.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .take(max)
                .filter_map(|v| T::deserialize(v).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn facts(obj: &Map<String, Value>) -> Vec<String> {
    obj.get("memory")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .take(MAX_FACTS)
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn settings(obj: &Map<String, Value>) -> Vec<(String, String)> {
    let Some(map) = obj.get("settings").and_then(Value::as_object) else {
        return Vec::new();
    };
    SETTING_KEYS
        .iter()
        .filter_map(|k| {
            let v = map.get(*k)?.as_str()?;
            (v.len() <= MAX_SETTING_BYTES).then(|| ((*k).to_string(), v.to_string()))
        })
        .collect()
}

/// Gives the tags in the texts of an old file the name of today.
fn rename(v: &mut Value) {
    match v {
        Value::String(s) if s.contains("nyx") => {
            *s = s
                .replace("<nyx:", "<aureo:")
                .replace("</nyx:", "</aureo:")
                .replace("](nyx-img:", "](aureo-img:")
                .replace(">nyx look ", ">aureo look ")
                .replace("\nnyx look ", "\naureo look ");
        }
        Value::Array(all) => all.iter_mut().for_each(rename),
        Value::Object(all) => all.values_mut().for_each(rename),
        _ => {}
    }
}

/// Parses a backup. Oversized, non-backup, newer or unreadable input is refused; individual
/// malformed chats, messages or facts are skipped instead of failing the whole restore.
pub fn from_json(text: &str) -> Result<BackupData, BackupError> {
    if text.len() > MAX_BYTES {
        return Err(BackupError::TooLarge);
    }
    let mut root: Value = serde_json::from_str(text).map_err(|_| BackupError::Malformed)?;
    if root.get("format").and_then(Value::as_str) == Some(OLD_FORMAT) {
        rename(&mut root);
        root["format"] = FORMAT.into();
    }
    let obj = root.as_object().ok_or(BackupError::NotBackup)?;
    if obj.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(BackupError::NotBackup);
    }
    match obj.get("version").and_then(Value::as_u64) {
        Some(v) if v <= u64::from(VERSION) => {}
        Some(_) => return Err(BackupError::Unsupported),
        None => return Err(BackupError::NotBackup),
    }
    Ok(BackupData {
        chats: items::<ChatDto>(obj, "chats", MAX_CHATS)
            .into_iter()
            .filter_map(ChatDto::into_domain)
            .collect(),
        messages: items::<MessageDto>(obj, "messages", MAX_MESSAGES)
            .into_iter()
            .filter_map(MessageDto::into_domain)
            .collect(),
        facts: facts(obj),
        settings: settings(obj),
        work: obj
            .get("work")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> BackupData {
        let chat = Chat {
            id: "c1".into(),
            title: "Hello".into(),
            pinned: true,
            profile_id: None,
            summary: Some("s".into()),
            summary_upto: None,
            instructions: None,
            origin_chat_id: None,
            created_at: 1,
            updated_at: 2,
        };
        let msg = Message {
            id: "m1".into(),
            chat_id: "c1".into(),
            parent_id: None,
            kind: MessageKind::User,
            content: "hi \"there\"\n".into(),
            reasoning: String::new(),
            profile_id: None,
            tokens_in: Some(3),
            tokens_out: None,
            interrupted: false,
            created_at: 1,
            first_token_ms: None,
            total_ms: None,
            truncated: false,
        };
        BackupData {
            work: Map::new(),
            chats: vec![chat],
            messages: vec![msg],
            facts: vec!["Likes Rust".into()],
            settings: vec![
                ("ui.theme".into(), "dark".into()),
                ("secret.key".into(), "sk-live-123".into()),
            ],
        }
    }

    #[test]
    fn round_trips_and_drops_unknown_settings() {
        let json = to_json(&sample(), 5).expect("json");
        let back = from_json(&json).expect("parse");
        assert_eq!(back.chats, sample().chats);
        assert_eq!(back.messages, sample().messages);
        assert_eq!(back.facts, sample().facts);
        assert_eq!(back.settings, vec![("ui.theme".into(), "dark".into())]);
    }

    #[test]
    fn carries_no_key_or_identity_material() {
        let json = to_json(&sample(), 5).expect("json").to_lowercase();
        for banned in [
            "sk-live",
            "secret",
            "owner",
            "api_key",
            "authorization",
            "device",
        ] {
            assert!(!json.contains(banned), "found {banned}");
        }
    }

    #[test]
    fn refuses_bad_input() {
        assert!(matches!(from_json("not json"), Err(BackupError::Malformed)));
        assert!(matches!(from_json("[]"), Err(BackupError::NotBackup)));
        assert!(matches!(from_json("{}"), Err(BackupError::NotBackup)));
        assert!(matches!(
            from_json(r#"{"format":"aureo-backup","version":99}"#),
            Err(BackupError::Unsupported)
        ));
        let big = " ".repeat(MAX_BYTES + 1);
        assert!(matches!(from_json(&big), Err(BackupError::TooLarge)));
    }

    #[test]
    fn skips_malformed_items() {
        let json = r#"{"format":"aureo-backup","version":1,
            "chats":[{"id":"ok"},{"id":""},{"title":"no id"},42,{"id":"a\u0000b"}],
            "messages":[{"id":"m","chat_id":"ok","kind":"user"},{"id":"m2","chat_id":"ok","kind":"weird"},
                        {"id":"m3","chat_id":"ok","kind":"user","tokens_in":"x"}],
            "memory":["a"," ",5,"b"],
            "settings":{"ui.theme":"dark","ui.accent":7,"evil":"x"}}"#;
        let d = from_json(json).expect("parse");
        assert_eq!(d.chats.len(), 1);
        assert_eq!(d.messages.len(), 1);
        assert_eq!(d.facts, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(d.settings, vec![("ui.theme".into(), "dark".into())]);
    }
}
