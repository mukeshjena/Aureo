//! What the person ticked and answered in messages: check boxes, topics and quiz answers.
//! Every method takes the owner id.

use std::collections::HashMap;

use rusqlite::params;

use crate::learn::marks::Marks;
use crate::storage::{Db, StorageError};

/// The marks of a chat by message id.
pub fn of_chat(db: &Db, owner: &str, chat: &str) -> Result<HashMap<String, Marks>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(
        "SELECT message_id, slot, value FROM message_marks WHERE owner_id = ?1 AND chat_id = ?2",
    )?;
    let rows = stmt.query_map(params![owner, chat], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })?;
    let mut out: HashMap<String, Marks> = HashMap::new();
    for row in rows {
        let (message, slot, value): (String, String, String) = row?;
        out.entry(message).or_default().insert(slot, value);
    }
    Ok(out)
}

/// Keeps one mark, or takes it away without a value. Messages of other owners are ignored.
pub fn set(
    db: &Db,
    owner: &str,
    message: &str,
    slot: &str,
    value: Option<&str>,
) -> Result<(), StorageError> {
    let conn = db.lock()?;
    match value {
        Some(value) => conn.execute(
            "INSERT INTO message_marks (message_id, chat_id, owner_id, slot, value)
             SELECT id, chat_id, owner_id, ?3, ?4 FROM messages WHERE owner_id = ?1 AND id = ?2
             ON CONFLICT (message_id, slot) DO UPDATE SET value = excluded.value",
            params![owner, message, slot, value],
        )?,
        None => conn.execute(
            "DELETE FROM message_marks WHERE owner_id = ?1 AND message_id = ?2 AND slot = ?3",
            params![owner, message, slot],
        )?,
    };
    Ok(())
}

/// Gives the message `to` the marks of `from`, of which it is a copy.
pub fn copy(db: &Db, owner: &str, from: &str, to: &str) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "INSERT OR IGNORE INTO message_marks (message_id, chat_id, owner_id, slot, value)
         SELECT m.id, m.chat_id, m.owner_id, k.slot, k.value FROM message_marks k
         JOIN messages m ON m.id = ?3 AND m.owner_id = ?1
         WHERE k.owner_id = ?1 AND k.message_id = ?2",
        params![owner, from, to],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Chat, Message, MessageKind};
    use crate::storage::repos::{chats, messages, owners};

    fn chat(db: &Db, id: &str) {
        let chat = Chat {
            id: id.into(),
            title: String::new(),
            pinned: false,
            profile_id: None,
            summary: None,
            summary_upto: None,
            instructions: None,
            origin_chat_id: None,
            created_at: 1,
            updated_at: 1,
        };
        chats::insert(db, "a", &chat).expect("chat");
    }

    fn message(db: &Db, id: &str, chat: &str) {
        let made = crate::agent::context::message(MessageKind::Assistant, "- [ ] x".into());
        let m = Message {
            id: id.into(),
            chat_id: chat.into(),
            ..made
        };
        messages::insert(db, "a", &m).expect("message");
    }

    #[test]
    fn marks_belong_to_their_message_and_go_with_the_chat() {
        let db = Db::open_in_memory().expect("db");
        for (o, h) in [("a", "ha"), ("b", "hb")] {
            owners::create(&db, o, h, 1).expect("owner");
        }
        chat(&db, "c1");
        chat(&db, "c2");
        message(&db, "m1", "c1");
        message(&db, "m2", "c2");
        set(&db, "a", "m1", "w0/0.0", Some("0")).expect("set");
        set(&db, "a", "m1", "w0/0.0", Some("1")).expect("again");
        set(&db, "a", "m1", "r1.t0", Some("1")).expect("topic");
        set(&db, "b", "m1", "r1.t1", Some("1")).expect("other owner");
        set(&db, "a", "gone", "x", Some("1")).expect("no such message");
        let all = of_chat(&db, "a", "c1").expect("list");
        assert_eq!(all.len(), 1);
        assert_eq!(all["m1"].len(), 2);
        assert_eq!(all["m1"]["w0/0.0"], "1");
        assert!(of_chat(&db, "b", "c1").expect("other").is_empty());
        copy(&db, "a", "m1", "m2").expect("copy");
        set(&db, "a", "m1", "r1.t0", None).expect("untick");
        assert_eq!(of_chat(&db, "a", "c1").expect("list")["m1"].len(), 1);
        assert_eq!(of_chat(&db, "a", "c2").expect("copy")["m2"].len(), 2);
        chats::delete(&db, "a", "c1").expect("delete");
        assert!(of_chat(&db, "a", "c1").expect("gone").is_empty());
        assert_eq!(of_chat(&db, "a", "c2").expect("kept").len(), 1);
    }
}
