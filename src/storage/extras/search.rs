//! Full-text search across chats (SQLite FTS5).

use rusqlite::params;

use crate::storage::{Db, StorageError};

/// Markers wrapped around matched words in a snippet (control characters, never user text).
pub const HL_START: &str = "\u{1}";
pub const HL_END: &str = "\u{2}";
const SNIPPET_TOKENS: i32 = 14;
const MAX_HITS: i64 = 50;

/// One match.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub chat_id: String,
    pub message_id: String,
    pub chat_title: String,
    pub snippet: String,
}

/// Turns user text into a safe FTS5 query: each word quoted, the last one as a prefix.
pub fn fts_query(input: &str) -> Option<String> {
    let words: Vec<String> = input
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .collect();
    let last = words.len().checked_sub(1)?;
    Some(
        words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                if i == last {
                    format!("\"{w}\"*")
                } else {
                    format!("\"{w}\"")
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// A snippet without the marks of roadmaps, questions and suggestions, whole or cut off.
fn tidy(snippet: &str) -> String {
    let mut out = String::with_capacity(snippet.len());
    let mut rest = snippet;
    while let Some(at) = rest
        .find("<aureo:")
        .into_iter()
        .chain(rest.find("</aureo:"))
        .min()
    {
        out.push_str(&rest[..at]);
        let tag = &rest[at..];
        // Of an opening tag its quoted words are worth reading: the title and the name.
        let end = tag.find('>').unwrap_or(tag.len());
        let words: Vec<&str> = tag[..end].split('"').skip(1).step_by(2).collect();
        let told = words.iter().filter(|w| w.chars().any(char::is_alphabetic));
        out.push_str(&told.copied().collect::<Vec<_>>().join(" \u{b7} "));
        rest = &tag[(end + 1).min(tag.len())..];
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// Searches the owner's messages.
pub fn search(db: &Db, owner: &str, input: &str) -> Result<Vec<Hit>, StorageError> {
    let Some(q) = fts_query(input) else {
        return Ok(Vec::new());
    };
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(
        "SELECT f.message_id, f.chat_id, c.title, snippet(messages_fts, 0, ?5, ?6, '…', ?3)
         FROM messages_fts f JOIN chats c ON c.id = f.chat_id
         WHERE messages_fts MATCH ?1 AND f.owner_id = ?2 AND c.owner_id = ?2
         ORDER BY rank LIMIT ?4",
    )?;
    let rows = stmt.query_map(
        params![q, owner, SNIPPET_TOKENS, MAX_HITS, HL_START, HL_END],
        |r| {
            Ok(Hit {
                message_id: r.get(0)?,
                chat_id: r.get(1)?,
                chat_title: r.get(2)?,
                snippet: tidy(&r.get::<_, String>(3)?),
            })
        },
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Chat, Message, MessageKind};
    use crate::storage::repos::{chats, messages, owners};

    fn setup() -> Db {
        let db = Db::open_in_memory().expect("db");
        for (o, h) in [("a", "ha"), ("b", "hb")] {
            owners::create(&db, o, h, 1).expect("owner");
        }
        let chat = Chat {
            id: "c1".into(),
            title: "Rust talk".into(),
            pinned: false,
            profile_id: None,
            summary: None,
            summary_upto: None,
            instructions: None,
            origin_chat_id: None,
            created_at: 1,
            updated_at: 1,
        };
        chats::insert(&db, "a", &chat).expect("chat");
        let m = |id: &str, text: &str, kind| Message {
            id: id.into(),
            chat_id: "c1".into(),
            parent_id: None,
            kind,
            content: text.into(),
            reasoning: String::new(),
            profile_id: None,
            tokens_in: None,
            tokens_out: None,
            interrupted: false,
            truncated: false,
            created_at: 1,
            first_token_ms: None,
            total_ms: None,
        };
        messages::insert(
            &db,
            "a",
            &m("m1", "How do lifetimes work in Rust?", MessageKind::User),
        )
        .expect("m1");
        messages::insert(
            &db,
            "a",
            &m("m2", "Switched from A to B", MessageKind::Notice),
        )
        .expect("m2");
        db
    }

    #[test]
    fn finds_prefix_matches_and_ignores_notices_and_other_owners() {
        let db = setup();
        let hits = search(&db, "a", "lifet").expect("search");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            (hits[0].message_id.as_str(), hits[0].chat_title.as_str()),
            ("m1", "Rust talk")
        );
        assert!(search(&db, "a", "switched").expect("notice").is_empty());
        assert!(search(&db, "b", "lifetimes")
            .expect("other owner")
            .is_empty());
    }

    #[test]
    fn tags_do_not_show_in_a_snippet() {
        let road = "Go.\n<aureo:roadmap title=\"\u{1}Rust\u{2}\" phase=\"1\" name=\"Basics\">\n# A";
        assert_eq!(tidy(road), "Go.\n\u{1}Rust\u{2} \u{b7} Basics\n# A");
        assert_eq!(tidy("- b\n</aureo:next>"), "- b");
        assert_eq!(tidy("a <b> c \n<aureo:next"), "a <b> c");
    }

    #[test]
    fn query_sanitising_blocks_operators() {
        assert_eq!(
            fts_query("foo AND \"bar\" *").as_deref(),
            Some("\"foo\" \"AND\" \"bar\"*")
        );
        assert_eq!(fts_query("  ").as_deref(), None);
    }

    #[test]
    fn deleting_messages_and_chats_removes_search_rows() {
        let db = setup();
        messages::delete(&db, "a", "m1").expect("delete");
        assert!(search(&db, "a", "lifetimes").expect("search").is_empty());
        let again = Message {
            id: "m3".into(),
            chat_id: "c1".into(),
            parent_id: None,
            kind: MessageKind::User,
            content: "second question about borrowing".into(),
            reasoning: String::new(),
            profile_id: None,
            tokens_in: None,
            tokens_out: None,
            interrupted: false,
            truncated: false,
            created_at: 2,
            first_token_ms: None,
            total_ms: None,
        };
        messages::insert(&db, "a", &again).expect("m3");
        assert_eq!(search(&db, "a", "borrow").expect("hit").len(), 1);
        chats::delete(&db, "a", "c1").expect("chat delete");
        assert!(search(&db, "a", "borrow").expect("gone").is_empty());
    }
}
