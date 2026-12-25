//! Message repository. Every method takes the owner id.

use rusqlite::{params, Row};

use crate::domain::{Message, MessageKind};
use crate::storage::{Db, StorageError};

const COLUMNS: &str =
    "id, chat_id, parent_id, kind, content, reasoning, profile_id, tokens_in, tokens_out, interrupted, created_at, first_token_ms, total_ms, truncated";

fn from_row(r: &Row<'_>) -> rusqlite::Result<Message> {
    let kind: String = r.get(3)?;
    Ok(Message {
        id: r.get(0)?,
        chat_id: r.get(1)?,
        parent_id: r.get(2)?,
        kind: MessageKind::parse(&kind).unwrap_or(MessageKind::Notice),
        content: r.get(4)?,
        reasoning: r.get(5)?,
        profile_id: r.get(6)?,
        tokens_in: r.get(7)?,
        tokens_out: r.get(8)?,
        interrupted: r.get::<_, i64>(9)? != 0,
        created_at: r.get(10)?,
        first_token_ms: r.get(11)?,
        total_ms: r.get(12)?,
        truncated: r.get::<_, i64>(13)? != 0,
    })
}

/// Inserts a message.
pub fn insert(db: &Db, owner: &str, m: &Message) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        &format!("INSERT INTO messages (owner_id, {COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)"),
        params![owner, m.id, m.chat_id, m.parent_id, m.kind.as_str(), m.content, m.reasoning, m.profile_id, m.tokens_in, m.tokens_out, m.interrupted, m.created_at, m.first_token_ms, m.total_ms, m.truncated],
    )?;
    Ok(())
}

/// Replaces the text of one message.
pub fn set_content(db: &Db, owner: &str, id: &str, content: &str) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE messages SET content = ?3 WHERE owner_id = ?1 AND id = ?2",
        params![owner, id, content],
    )?;
    Ok(())
}

/// Deletes one message (tests only; the app keeps every version).
#[cfg(test)]
pub fn delete(db: &Db, owner: &str, id: &str) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "DELETE FROM messages WHERE owner_id = ?1 AND id = ?2",
        params![owner, id],
    )?;
    Ok(())
}

/// Lists the messages of a chat, oldest first.
pub fn list(db: &Db, owner: &str, chat_id: &str) -> Result<Vec<Message>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM messages WHERE owner_id = ?1 AND chat_id = ?2 ORDER BY created_at, rowid"
    ))?;
    let rows = stmt.query_map(params![owner, chat_id], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Chat;
    use crate::storage::repos::{chats, owners};

    fn chat(id: &str) -> Chat {
        Chat {
            id: id.into(),
            title: "t".into(),
            pinned: false,
            profile_id: None,
            summary: None,
            summary_upto: None,
            instructions: None,
            origin_chat_id: None,
            created_at: 1,
            updated_at: 1,
        }
    }

    fn msg(id: &str, chat_id: &str) -> Message {
        Message {
            id: id.into(),
            chat_id: chat_id.into(),
            parent_id: None,
            kind: MessageKind::User,
            content: "hi".into(),
            reasoning: String::new(),
            profile_id: None,
            tokens_in: None,
            tokens_out: None,
            interrupted: false,
            created_at: 1,
            first_token_ms: None,
            total_ms: None,
            truncated: false,
        }
    }

    #[test]
    fn owners_cannot_read_each_other() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "ha", 1).expect("owner a");
        owners::create(&db, "b", "hb", 1).expect("owner b");
        chats::insert(&db, "a", &chat("c1")).expect("chat");
        insert(&db, "a", &msg("m1", "c1")).expect("msg");
        assert_eq!(list(&db, "a", "c1").expect("a").len(), 1);
        assert!(list(&db, "b", "c1").expect("b").is_empty());
        assert!(chats::list(&db, "b").expect("b chats").is_empty());
        chats::delete(&db, "b", "c1").expect("delete as b");
        assert_eq!(chats::list(&db, "a").expect("a chats").len(), 1);
    }

    #[test]
    fn deleting_chat_cascades() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "ha", 1).expect("owner");
        chats::insert(&db, "a", &chat("c1")).expect("chat");
        insert(&db, "a", &msg("m1", "c1")).expect("msg");
        chats::delete(&db, "a", "c1").expect("delete");
        assert!(list(&db, "a", "c1").expect("list").is_empty());
    }
}
