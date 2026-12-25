//! Chat entity.

/// A conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub pinned: bool,
    pub profile_id: Option<String>,
    pub summary: Option<String>,
    /// Id of the last message folded into `summary`.
    pub summary_upto: Option<String>,
    /// Per-chat custom instructions.
    pub instructions: Option<String>,
    /// Chat this one was continued from.
    pub origin_chat_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Derives a title locally from the first user message.
pub fn title_from_text(text: &str, max_chars: usize) -> String {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let mut out: String = line.trim().chars().take(max_chars).collect();
    if line.trim().chars().count() > max_chars {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_truncates_and_skips_blank_lines() {
        assert_eq!(title_from_text("\n\nHello world", 5), "Hello…");
        assert_eq!(title_from_text("Hi", 5), "Hi");
    }
}
