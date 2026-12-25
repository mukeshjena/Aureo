//! Owner identity rows.

use rusqlite::{params, OptionalExtension};

use crate::storage::{Db, StorageError};

/// Finds the owner bound to `owner_hash`, if any.
pub fn find_by_hash(db: &Db, owner_hash: &str) -> Result<Option<String>, StorageError> {
    let conn = db.lock()?;
    Ok(conn
        .query_row(
            "SELECT owner_id FROM owners WHERE owner_hash = ?1",
            params![owner_hash],
            |r| r.get(0),
        )
        .optional()?)
}

/// Creates an owner and returns its id.
pub fn create(db: &Db, owner_id: &str, owner_hash: &str, now: i64) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "INSERT INTO owners (owner_id, owner_hash, created_at) VALUES (?1, ?2, ?3)",
        params![owner_id, owner_hash, now],
    )?;
    Ok(())
}
