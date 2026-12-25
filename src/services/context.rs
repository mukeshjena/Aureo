//! Builds the message list sent to a model from provider-neutral history.

use crate::domain::{Message, MessageKind};
use crate::online::content::split_pictures;
use crate::online::ran;
use crate::services::metrics::estimate_tokens;

/// Token budget for one request.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Budget {
    pub context_window: u32,
    pub reply_reserve: u32,
    pub memory_cap: u32,
    pub chars_per_token: f64,
}

impl Budget {
    /// Tokens available for history after reserves.
    pub fn history_tokens(&self) -> u32 {
        self.context_window
            .saturating_sub(self.reply_reserve + self.memory_cap)
    }
}

/// What a picture sent along costs, whatever its size in bytes.
const PICTURE_TOKENS: u32 = 1200;

fn cost(content: &str, chars_per_token: f64) -> u32 {
    let (words, pictures) = split_pictures(content);
    let pictures = u32::try_from(pictures.len()).unwrap_or(0);
    estimate_tokens(&words, chars_per_token).saturating_add(pictures * PICTURE_TOKENS)
}

/// Keeps the newest non-notice messages that fit in `budget`, oldest first.
/// Notices and reasoning are never included. Reports whether older messages were dropped.
pub fn fit_history<'a>(path: &'a [Message], budget: &Budget) -> (Vec<&'a Message>, bool) {
    let mut used = 0u32;
    let mut kept: Vec<&Message> = Vec::new();
    for m in path.iter().rev().filter(|m| m.kind != MessageKind::Notice) {
        let cost = cost(&m.content, budget.chars_per_token);
        if used + cost > budget.history_tokens() && !kept.is_empty() {
            return (kept.into_iter().rev().collect(), true);
        }
        used += cost;
        kept.push(m);
    }
    (kept.into_iter().rev().collect(), false)
}

/// What a stored message costs when it is sent again: of the pages a search read, only a few
/// words go along.
fn resent(m: &Message, chars_per_token: f64) -> u32 {
    if !ran::has(&m.content) {
        return cost(&m.content, chars_per_token);
    }
    let parts = ran::spread(vec![m.clone()], false);
    let parts = parts.iter().map(|p| cost(&p.content, chars_per_token));
    parts.sum()
}

/// Tokens of the messages that go along with the next request.
pub fn history_cost(path: &[Message], chars_per_token: f64) -> u32 {
    path.iter()
        .filter(|m| m.kind != MessageKind::Notice)
        .map(|m| resent(m, chars_per_token))
        .sum()
}

/// Percentage of the history budget used by `path`, capped at 100.
pub fn usage_percent(path: &[Message], budget: &Budget) -> u32 {
    let total = history_cost(path, budget.chars_per_token);
    let cap = budget.history_tokens().max(1);
    ((u64::from(total) * 100 / u64::from(cap)) as u32).min(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, kind: MessageKind, text: &str) -> Message {
        Message {
            id: id.into(),
            chat_id: "c".into(),
            parent_id: None,
            kind,
            content: text.into(),
            reasoning: "secret thoughts".into(),
            profile_id: None,
            tokens_in: None,
            tokens_out: None,
            interrupted: false,
            truncated: false,
            created_at: 0,
            first_token_ms: None,
            total_ms: None,
        }
    }

    fn budget(window: u32) -> Budget {
        Budget {
            context_window: window,
            reply_reserve: 0,
            memory_cap: 0,
            chars_per_token: 1.0,
        }
    }

    #[test]
    fn drops_oldest_first_and_skips_notices() {
        let path = vec![
            m("1", MessageKind::User, "aaaa"),
            m("n", MessageKind::Notice, "switched"),
            m("2", MessageKind::Assistant, "bbbb"),
            m("3", MessageKind::User, "cccc"),
        ];
        let (kept, dropped) = fit_history(&path, &budget(8));
        let ids: Vec<_> = kept.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["2", "3"]);
        assert!(dropped);
    }

    #[test]
    fn newest_message_is_kept_even_if_oversized() {
        let path = vec![m("1", MessageKind::User, "way too long for the budget")];
        let (kept, _) = fit_history(&path, &budget(3));
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn usage_percent_is_capped() {
        let path = vec![m("1", MessageKind::User, "0123456789")];
        assert_eq!(usage_percent(&path, &budget(5)), 100);
        assert_eq!(usage_percent(&path, &budget(20)), 50);
    }
}
