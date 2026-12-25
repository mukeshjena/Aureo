//! Per-owner key/value settings.

use rusqlite::{params, OptionalExtension};

use crate::storage::{Db, StorageError};

/// Reads a setting.
pub fn get(db: &Db, owner: &str, key: &str) -> Result<Option<String>, StorageError> {
    let conn = db.lock()?;
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE owner_id = ?1 AND key = ?2",
            params![owner, key],
            |r| r.get(0),
        )
        .optional()?)
}

/// Writes a setting.
pub fn set(db: &Db, owner: &str, key: &str, value: &str) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "INSERT INTO settings (owner_id, key, value) VALUES (?1, ?2, ?3)
         ON CONFLICT(owner_id, key) DO UPDATE SET value = excluded.value",
        params![owner, key, value],
    )?;
    Ok(())
}

/// Removes every setting of the owner.
pub fn clear(db: &Db, owner: &str) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute("DELETE FROM settings WHERE owner_id = ?1", params![owner])?;
    Ok(())
}

/// Reads a boolean setting with a default.
pub fn get_bool(db: &Db, owner: &str, key: &str, default: bool) -> bool {
    get(db, owner, key)
        .ok()
        .flatten()
        .map_or(default, |v| v == "1")
}

/// Writes a boolean setting.
pub fn set_bool(db: &Db, owner: &str, key: &str, value: bool) -> Result<(), StorageError> {
    set(db, owner, key, if value { "1" } else { "0" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::owners;

    #[test]
    fn set_get_and_default() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        assert!(get_bool(&db, "a", "k", true));
        set_bool(&db, "a", "k", false).expect("set");
        assert!(!get_bool(&db, "a", "k", true));
        set(&db, "a", "x", "1").expect("set");
        set(&db, "a", "x", "2").expect("upsert");
        assert_eq!(get(&db, "a", "x").expect("get").as_deref(), Some("2"));
    }
}
