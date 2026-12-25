//! What the model is told and how much of the history fits in its context window.

pub mod helpers;
pub mod prompt;
pub mod skills;
mod texts;
pub mod thrift;

use crate::domain::{Message, MessageKind, Profile};
use crate::providers::effort::catalog;
use crate::services::metrics::estimate_tokens;
use crate::services::profile_cfg;
use crate::state::Ctx;
use crate::storage::repos::code::{Entry, Kind};
use crate::storage::repos::settings;
use thrift::{as_sent, short_until, useful};

/// Window sizes offered when the provider's real one is unknown.
pub const WINDOW_CHOICES: [u32; 6] = [8_192, 16_384, 32_768, 65_536, 131_072, 200_000];
/// Below this, coding across several files is unreliable.
pub const SMALL_WINDOW: u32 = 16_000;
/// Share of the window at which history is condensed.
const COMPACT_AT_PCT: u64 = 70;

pub fn window_key(profile_id: &str) -> String {
    format!("ctxwin.{profile_id}")
}

/// What the service or the public list says the model can read, as far as it is worth using.
fn listed_window(ctx: &Ctx, p: &Profile) -> Option<u32> {
    let told = profile_cfg::store::load(&ctx.db, &ctx.owner_id, &p.id).window;
    let hosted = ctx.presets.get(&p.preset_id).is_some_and(|x| x.hosted);
    let listed = || catalog::current().with(|list| list.find(&p.model_id, hosted)?.window);
    let most = ctx.cfg.limits.context_most_tokens;
    told.or_else(listed).map(|n| n.min(most))
}

/// Context window of a model: the person's choice, then the preset, then the lists
/// of models, then the app default.
pub fn window_for(ctx: &Ctx, p: &Profile) -> u32 {
    settings::get(&ctx.db, &ctx.owner_id, &window_key(&p.id))
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .or_else(|| ctx.presets.get(&p.preset_id).and_then(|x| x.context_window))
        .or_else(|| listed_window(ctx, p))
        .unwrap_or(ctx.cfg.limits.context_default_tokens)
}

pub fn message(kind: MessageKind, content: String) -> Message {
    Message {
        id: String::new(),
        chat_id: String::new(),
        parent_id: None,
        kind,
        content,
        reasoning: String::new(),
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

/// Old entries in short form: replies without file bodies, results as status lines.
fn condensed(e: &Entry) -> String {
    match e.kind {
        Kind::Assistant => {
            let prose = super::protocol::parse(&e.content).prose;
            if prose.is_empty() {
                "(used the file tools)".to_string()
            } else {
                prose
            }
        }
        Kind::Result if skills::is_handed(e) => e.content.clone(),
        Kind::Result => {
            let lines: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(&e.meta)
                .unwrap_or_default()
                .iter()
                .filter_map(|v| v.get("note").and_then(|n| n.as_str()).map(str::to_string))
                .collect();
            format!(
                "Tool results (older output removed; read files again if needed):\n{}",
                lines.join("\n")
            )
        }
        _ => e.content.clone(),
    }
}

/// Entries still in play, the newest summary first.
fn live(entries: &[Entry]) -> Vec<&Entry> {
    let summary = entries
        .iter()
        .rev()
        .find(|e| e.kind == Kind::Summary && !e.compacted);
    summary
        .into_iter()
        .chain(
            entries.iter().filter(|e| {
                !e.compacted && !matches!(e.kind, Kind::Note | Kind::Summary | Kind::Done)
            }),
        )
        .collect()
}

/// Estimated tokens of the history as it stands.
pub fn tokens(entries: &[Entry], chars_per_token: f64) -> u64 {
    as_sent(&live(entries))
        .iter()
        .map(|s| u64::from(estimate_tokens(s, chars_per_token)))
        .sum()
}

/// Told to the model when the app was closed before its last reply was carried out.
const LOST: &str = "(The app was closed before your last reply was carried out: \
nothing it asked for has been done, and there is no result.)";

/// True when the reply before the message `id` asked for something that never got an answer.
fn was_lost(entries: &[Entry], id: i64) -> bool {
    let at = entries.iter().position(|e| e.id == id).unwrap_or(0);
    let before = entries[..at].iter().rev().find(|e| e.kind != Kind::Note);
    before.is_some_and(|e| {
        e.kind == Kind::Assistant && !super::protocol::parse(&e.content).actions.is_empty()
    })
}

/// The history as alternating user and assistant messages.
pub fn messages(entries: &[Entry], window: u32, chars_per_token: f64) -> Vec<Message> {
    let list = live(entries);
    let sent = as_sent(&list);
    let short = short_until(&list, &sent, window, chars_per_token);
    let mut texts: Vec<(MessageKind, String)> = Vec::with_capacity(list.len());
    for (i, (e, sent)) in list.iter().zip(sent).enumerate() {
        let kind = match e.kind {
            Kind::Assistant => MessageKind::Assistant,
            _ => MessageKind::User,
        };
        let text = match e.kind {
            Kind::Summary => format!("Summary of the work so far:\n{}", e.content),
            _ if i < short => condensed(e),
            Kind::User if was_lost(entries, e.id) => format!("{LOST}\n\n{}", e.content),
            _ => sent.into_owned(),
        };
        texts.push((kind, text));
    }
    let mut out: Vec<Message> = Vec::new();
    for (kind, text) in texts {
        match out.last_mut() {
            Some(last) if last.kind == kind => {
                last.content.push_str("\n\n");
                last.content.push_str(&text);
            }
            _ => out.push(message(kind, text)),
        }
    }
    out
}

/// Whether the history plus the system prompt is close to filling the window.
pub fn needs_compact(history: u64, system: u64, window: u32) -> bool {
    (history + system) * 100 > u64::from(useful(window)) * COMPACT_AT_PCT
}

/// The newest entry to fold into the summary: everything after it is small enough to keep.
/// `None` when there is too little to condense.
pub fn compact_upto(entries: &[Entry], window: u32, chars_per_token: f64) -> Option<i64> {
    let open: Vec<&Entry> = entries
        .iter()
        .filter(|e| !e.compacted && !matches!(e.kind, Kind::Note | Kind::Summary | Kind::Done))
        .collect();
    let room = u64::from(useful(window)) / 5;
    let mut used = 0;
    let mut keep_from = open.len();
    for (i, e) in open.iter().enumerate().rev() {
        used += u64::from(estimate_tokens(&e.content, chars_per_token));
        if used > room {
            break;
        }
        keep_from = i;
    }
    // Keep the last exchange whenever something older remains to summarise.
    let keep_from = keep_from.min(open.len().saturating_sub(1));
    (keep_from > 0).then(|| open[keep_from - 1].id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(id: i64, kind: Kind, content: &str) -> Entry {
        Entry {
            id,
            kind,
            content: content.into(),
            meta: r#"[{"note":"wrote a"}]"#.into(),
            compacted: false,
            at: 0,
        }
    }

    #[test]
    fn merges_roles_and_hides_notes() {
        let list = [
            e(1, Kind::User, "a"),
            e(2, Kind::Note, "hidden"),
            e(3, Kind::Assistant, "b"),
            e(4, Kind::Result, "r"),
            e(5, Kind::User, "c"),
        ];
        let m = messages(&list, 100_000, 4.0);
        assert_eq!(m.len(), 3);
        assert_eq!(m[2].content, "r\n\nc");
    }

    #[test]
    fn a_request_lost_with_the_app_is_told_to_the_model() {
        let list = |third: Kind| {
            [
                e(1, Kind::User, "a"),
                e(2, Kind::Assistant, "<aureo:list path=\"\"/>"),
                e(3, third, "x"),
                e(4, Kind::User, "go on"),
            ]
        };
        let last = |l: &[Entry]| messages(l, 100_000, 4.0).pop().map(|m| m.content);
        assert_eq!(last(&list(Kind::Note)), Some(format!("{LOST}\n\ngo on")));
        assert_eq!(last(&list(Kind::Result)), Some("x\n\ngo on".into()));
        assert_eq!(last(&list(Kind::Done)), Some("go on".into()));
    }

    #[test]
    fn old_file_bodies_are_dropped_when_space_is_short() {
        let big = "<aureo:write path=\"a\">\nBODYBODYBODY\n</aureo:write>";
        let list: Vec<Entry> = (0..24)
            .map(|i| {
                e(
                    i,
                    if i % 2 == 0 {
                        Kind::Assistant
                    } else {
                        Kind::Result
                    },
                    big,
                )
            })
            .collect();
        let m = messages(&list, 200, 4.0);
        assert!(!m[0].content.contains("BODY"));
        assert!(m.last().is_some_and(|x| x.content.contains("BODY")));
        assert!(messages(&list, 1_000_000, 4.0)[0].content.contains("BODY"));
    }

    #[test]
    fn compaction_keeps_the_recent_tail() {
        let list: Vec<Entry> = (1..=6)
            .map(|i| e(i, Kind::User, &"x".repeat(400)))
            .collect();
        assert_eq!(compact_upto(&list, 1000, 4.0), Some(4));
        assert_eq!(compact_upto(&list, 100, 4.0), Some(5));
        assert_eq!(compact_upto(&list[..1], 100, 4.0), None);
        assert!(needs_compact(800, 0, 1000) && !needs_compact(500, 100, 1000));
    }

    #[test]
    fn the_newest_summary_leads() {
        let mut list = vec![
            e(1, Kind::User, "old"),
            e(2, Kind::User, "kept"),
            e(3, Kind::Summary, "S"),
        ];
        list[0].compacted = true;
        let m = messages(&list, 100_000, 4.0);
        assert!(m[0].content.starts_with("Summary of the work so far:\nS"));
        assert!(m[0].content.ends_with("kept") && !m[0].content.contains("old"));
    }
}
