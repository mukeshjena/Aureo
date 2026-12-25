//! Chat repository. Every method takes the owner id.

use rusqlite::{params, Row};

use crate::domain::Chat;
use crate::storage::{Db, StorageError};

fn from_row(r: &Row<'_>) -> rusqlite::Result<Chat> {
    Ok(Chat {
        id: r.get(0)?,
        title: r.get(1)?,
        pinned: r.get::<_, i64>(2)? != 0,
        profile_id: r.get(3)?,
        summary: r.get(4)?,
        created_at: r.get(5)?,
        updated_at: r.get(6)?,
        summary_upto: r.get(7)?,
        instructions: r.get(8)?,
        origin_chat_id: r.get(9)?,
    })
}

const COLUMNS: &str = "id, title, pinned, profile_id, summary, created_at, updated_at, summary_upto, instructions, origin_chat_id";

/// Inserts a chat.
pub fn insert(db: &Db, owner: &str, chat: &Chat) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "INSERT INTO chats (id, owner_id, title, pinned, profile_id, summary, created_at, updated_at, summary_upto, instructions, origin_chat_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![chat.id, owner, chat.title, chat.pinned, chat.profile_id, chat.summary, chat.created_at, chat.updated_at, chat.summary_upto, chat.instructions, chat.origin_chat_id],
    )?;
    Ok(())
}

/// Lists chats, newest first.
pub fn list(db: &Db, owner: &str) -> Result<Vec<Chat>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM chats WHERE owner_id = ?1 ORDER BY updated_at DESC"
    ))?;
    let rows = stmt.query_map(params![owner], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Seconds the local clock is ahead of UTC at that moment.
pub fn local_offset(db: &Db, at: i64) -> i64 {
    let ask = "SELECT CAST(strftime('%s', ?1, 'unixepoch', 'localtime') AS INTEGER) - ?1";
    let found = db.lock().ok();
    found
        .and_then(|conn| conn.query_row(ask, params![at], |r| r.get(0)).ok())
        .unwrap_or(0)
}

/// Ids of archived chats.
pub fn archived(db: &Db, owner: &str) -> Result<std::collections::HashSet<String>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached("SELECT chat_id FROM archived_chats WHERE owner_id = ?1")?;
    let rows = stmt.query_map(params![owner], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Moves a chat into or out of the archive. Ignores chats of other owners.
pub fn set_archived(db: &Db, owner: &str, id: &str, archived: bool) -> Result<(), StorageError> {
    let conn = db.lock()?;
    if archived {
        conn.execute(
            "INSERT OR IGNORE INTO archived_chats (chat_id, owner_id)
             SELECT id, owner_id FROM chats WHERE owner_id = ?1 AND id = ?2",
            params![owner, id],
        )?;
    } else {
        conn.execute(
            "DELETE FROM archived_chats WHERE owner_id = ?1 AND chat_id = ?2",
            params![owner, id],
        )?;
    }
    Ok(())
}

/// Renames a chat.
pub fn rename(db: &Db, owner: &str, id: &str, title: &str) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE chats SET title = ?3 WHERE owner_id = ?1 AND id = ?2",
        params![owner, id, title],
    )?;
    Ok(())
}

/// Deletes a chat, its messages (by cascade) and its saved branch pointer (`chat.leaf.<id>`).
pub fn delete(db: &Db, owner: &str, id: &str) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "DELETE FROM chats WHERE owner_id = ?1 AND id = ?2",
        params![owner, id],
    )?;
    conn.execute(
        "DELETE FROM settings WHERE owner_id = ?1 AND key = ?2",
        params![owner, format!("chat.leaf.{id}")],
    )?;
    Ok(())
}

/// Deletes every chat of the owner (messages go by cascade).
pub fn delete_all(db: &Db, owner: &str) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute("DELETE FROM chats WHERE owner_id = ?1", params![owner])?;
    Ok(())
}

/// Sets the profile chosen for a chat.
pub fn set_profile(
    db: &Db,
    owner: &str,
    id: &str,
    profile_id: Option<&str>,
) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE chats SET profile_id = ?3 WHERE owner_id = ?1 AND id = ?2",
        params![owner, id, profile_id],
    )?;
    Ok(())
}

/// Touches a chat so it sorts first in the list.
pub fn touch(db: &Db, owner: &str, id: &str, now: i64) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE chats SET updated_at = ?3 WHERE owner_id = ?1 AND id = ?2",
        params![owner, id, now],
    )?;
    Ok(())
}

/// Stores the rolling summary and the message it runs up to.
pub fn set_summary(
    db: &Db,
    owner: &str,
    id: &str,
    summary: &str,
    upto: &str,
) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE chats SET summary = ?3, summary_upto = ?4 WHERE owner_id = ?1 AND id = ?2",
        params![owner, id, summary, upto],
    )?;
    Ok(())
}

/// Sets the per-chat instructions override.
pub fn set_instructions(
    db: &Db,
    owner: &str,
    id: &str,
    text: Option<&str>,
) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE chats SET instructions = ?3 WHERE owner_id = ?1 AND id = ?2",
        params![owner, id, text],
    )?;
    Ok(())
}

/// Pins or unpins a chat.
pub fn set_pinned(db: &Db, owner: &str, id: &str, pinned: bool) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE chats SET pinned = ?3 WHERE owner_id = ?1 AND id = ?2",
        params![owner, id, pinned],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::{owners, settings};

    #[test]
    fn archive_is_owner_scoped_and_follows_deletion() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h1", 1).expect("a");
        owners::create(&db, "b", "h2", 1).expect("b");
        let chat = Chat {
            id: "c1".into(),
            title: "t".into(),
            pinned: false,
            profile_id: None,
            summary: None,
            summary_upto: None,
            instructions: None,
            origin_chat_id: None,
            created_at: 1,
            updated_at: 1,
        };
        insert(&db, "a", &chat).expect("insert");
        set_archived(&db, "b", "c1", true).expect("other owner");
        assert!(archived(&db, "a").expect("list").is_empty());
        set_archived(&db, "a", "c1", true).expect("archive");
        assert!(archived(&db, "a").expect("list").contains("c1"));
        delete(&db, "a", "c1").expect("delete");
        assert!(archived(&db, "a").expect("list").is_empty());
    }

    #[test]
    fn the_local_clock_is_a_whole_number_of_quarters_away() {
        let db = Db::open_in_memory().expect("db");
        let away = local_offset(&db, 1_760_000_000);
        assert!(away.abs() <= 14 * 3600 && away % 900 == 0, "{away}");
    }

    #[test]
    fn delete_removes_leaf_setting() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        let chat = Chat {
            id: "c1".into(),
            title: "t".into(),
            pinned: false,
            profile_id: None,
            summary: None,
            summary_upto: None,
            instructions: None,
            origin_chat_id: None,
            created_at: 1,
            updated_at: 1,
        };
        insert(&db, "a", &chat).expect("insert");
        settings::set(&db, "a", "chat.leaf.c1", "m1").expect("set");
        settings::set(&db, "a", "chat.leaf.c2", "m2").expect("set");
        delete(&db, "a", "c1").expect("delete");
        assert_eq!(settings::get(&db, "a", "chat.leaf.c1").expect("get"), None);
        assert!(settings::get(&db, "a", "chat.leaf.c2")
            .expect("get")
            .is_some());
    }
}
