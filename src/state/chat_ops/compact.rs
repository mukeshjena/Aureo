//! Compact and New-chat-from-summary: one model call returns the summary and facts.

use uuid::Uuid;

use crate::domain::{Chat, Message, MessageKind};
use crate::failover::chain::Triggers;
use crate::providers::client::ClientError;
use crate::services::summarizer::{parse_reply, transcript, Summary, SUMMARY_INSTRUCTION};
use crate::state::stream::{run_with_failover, Route};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::chats;

/// Asks the model for a summary of `messages` (and of `earlier` when given).
pub async fn summarize(
    ctx: &Ctx,
    routes: Vec<Route>,
    messages: &[&Message],
    earlier: Option<&str>,
) -> Result<Summary, ClientError> {
    let mut body = String::new();
    if let Some(e) = earlier.filter(|e| !e.trim().is_empty()) {
        body.push_str(&format!("Earlier summary:\n{e}\n\n"));
    }
    body.push_str(&transcript(messages));
    body.push_str("\n\n");
    body.push_str(SUMMARY_INSTRUCTION);
    let ask = Message {
        id: Uuid::new_v4().to_string(),
        chat_id: String::new(),
        parent_id: None,
        kind: MessageKind::User,
        content: body,
        reasoning: String::new(),
        profile_id: None,
        tokens_in: None,
        tokens_out: None,
        interrupted: false,
        truncated: false,
        created_at: now_secs(),
        first_token_ms: None,
        total_ms: None,
    };
    match run_with_failover(ctx, routes, &[ask], None, Triggers::default(), |_| {}).await {
        Ok(o) => Ok(parse_reply(&o.result.text)),
        Err(f) => Err(f.error),
    }
}

/// Creates a chat seeded with `summary`, linked to `origin`.
pub fn continue_chat(ctx: &Ctx, origin: &Chat, summary: &str, profile_id: Option<String>) -> Chat {
    let now = now_secs();
    let chat = Chat {
        id: Uuid::new_v4().to_string(),
        title: format!(
            "{} {}",
            crate::config::strings::CONTINUED_FROM,
            origin.title
        ),
        pinned: false,
        profile_id,
        summary: Some(summary.to_string()),
        summary_upto: None,
        instructions: origin.instructions.clone(),
        origin_chat_id: Some(origin.id.clone()),
        created_at: now,
        updated_at: now,
    };
    let _ = chats::insert(&ctx.db, &ctx.owner_id, &chat);
    chat
}
