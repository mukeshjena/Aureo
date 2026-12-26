//! Folders of chats. A chat lies in one at most, and a folder is there as long as it holds one.

use std::collections::HashMap;

use rusqlite::params;

use crate::storage::{Db, StorageError};

/// Longest name.
const LONG: usize = 40;

/// Puts a chat into a folder; an empty name takes it out.
pub fn put(db: &Db, owner: &str, chat: &str, folder: &str) -> Result<(), StorageError> {
    let name: String = folder.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.chars().take(LONG).collect();
    let conn = db.lock()?;
    if name.is_empty() {
        conn.execute(
            "DELETE FROM chat_folders WHERE owner_id = ?1 AND chat_id = ?2",
            params![owner, chat],
        )?;
    } else {
        conn.execute(
            "INSERT INTO chat_folders (chat_id, owner_id, folder) VALUES (?1, ?2, ?3)
             ON CONFLICT(chat_id) DO UPDATE SET folder = ?3 WHERE owner_id = ?2",
            params![chat, owner, name],
        )?;
    }
    Ok(())
}

/// The folder of each chat that lies in one.
pub fn of_all(db: &Db, owner: &str) -> Result<HashMap<String, String>, StorageError> {
    let conn = db.lock()?;
    let mut stmt =
        conn.prepare_cached("SELECT chat_id, folder FROM chat_folders WHERE owner_id = ?1")?;
    let rows = stmt.query_map(params![owner], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// All names, in order.
pub fn names(all: &HashMap<String, String>) -> Vec<String> {
    let mut names: Vec<String> = all.values().cloned().collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Chat;
    use crate::storage::repos::{chats, owners};

    #[test]
    fn a_chat_lies_in_one_folder_and_leaves_with_it() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "o", "h", 1).expect("owner");
        for id in ["a", "b"] {
            let chat = Chat {
                id: id.into(),
                title: id.into(),
                pinned: false,
                profile_id: None,
                summary: None,
                summary_upto: None,
                instructions: None,
                origin_chat_id: None,
                created_at: 1,
                updated_at: 1,
            };
            chats::insert(&db, "o", &chat).expect("chat");
        }
        put(&db, "o", "a", "  Work   things ").expect("put");
        put(&db, "o", "a", "Travel").expect("moved");
        put(&db, "o", "b", "art").expect("put");
        let all = of_all(&db, "o").expect("all");
        assert_eq!(all["a"], "Travel");
        assert_eq!(names(&all), ["art", "Travel"]);
        chats::delete(&db, "o", "b").expect("gone");
        put(&db, "nobody", "a", "").expect("not theirs");
        let all = of_all(&db, "o").expect("all");
        assert_eq!((all.len(), all["a"].as_str()), (1, "Travel"));
        put(&db, "o", "a", "").expect("out");
        assert!(of_all(&db, "o").expect("all").is_empty());
    }
}
