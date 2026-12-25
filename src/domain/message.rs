//! Message entity. Messages form a tree through `parent_id`.

/// Role of a stored message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    User,
    Assistant,
    /// Inline notice; never sent to a model.
    Notice,
}

impl MessageKind {
    /// Database representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
            Self::Notice => "notice",
        }
    }

    /// Parses the database representation.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "user" => Some(Self::User),
            "assistant" => Some(Self::Assistant),
            "notice" => Some(Self::Notice),
            _ => None,
        }
    }
}

/// One message node.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub id: String,
    pub chat_id: String,
    pub parent_id: Option<String>,
    pub kind: MessageKind,
    pub content: String,
    pub reasoning: String,
    pub profile_id: Option<String>,
    pub tokens_in: Option<u32>,
    pub tokens_out: Option<u32>,
    pub interrupted: bool,
    pub created_at: i64,
    /// Milliseconds to the first streamed token.
    pub first_token_ms: Option<u32>,
    /// Total request time in milliseconds.
    pub total_ms: Option<u32>,
    /// The reply stopped because it hit the max-token limit, so it can be continued.
    pub truncated: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_round_trips() {
        for k in [
            MessageKind::User,
            MessageKind::Assistant,
            MessageKind::Notice,
        ] {
            assert_eq!(MessageKind::parse(k.as_str()), Some(k));
        }
        assert_eq!(MessageKind::parse("x"), None);
    }
}
