//! The text files had before a request changed them, so it can be undone.

use rusqlite::params;

use super::Place;
use crate::storage::{Db, StorageError};

/// Keeps the text a file had before request `turn` first changed it; `None` when there was
/// no file. Later changes by the same request leave the first text in place.
pub fn keep_before(
    db: &Db,
    owner: &str,
    at: &Place,
    turn: i64,
    path: &str,
    before: Option<&str>,
) -> Result<(), StorageError> {
    db.lock()?.execute(
        "INSERT OR IGNORE INTO code_snapshots (owner_id, project_id, session, turn, path, before)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![owner, at.project, at.session, turn, path, before],
    )?;
    Ok(())
}

/// What every file changed by a conversation since request `turn` held before it, in the order
/// first changed.
pub fn before(
    db: &Db,
    owner: &str,
    at: &Place,
    turn: i64,
) -> Result<Vec<(String, Option<String>)>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(
        "SELECT path, before FROM code_snapshots
         WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3 AND turn >= ?4
         ORDER BY turn, id",
    )?;
    let rows = stmt.query_map(params![owner, at.project, at.session, turn], |r| {
        Ok((r.get::<_, String>(0)?, r.get(1)?))
    })?;
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    for row in rows {
        let (path, text) = row?;
        if !out.iter().any(|(p, _)| *p == path) {
            out.push((path, text));
        }
    }
    Ok(out)
}

/// Forgets the snapshots from request `turn` on, once they were restored.
pub fn forget_before(db: &Db, owner: &str, at: &Place, turn: i64) -> Result<(), StorageError> {
    db.lock()?.execute(
        "DELETE FROM code_snapshots
         WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3 AND turn >= ?4",
        params![owner, at.project, at.session, turn],
    )?;
    Ok(())
}

/// Forgets one file's snapshots from request `turn` on, once it was put back.
pub fn forget_file(
    db: &Db,
    owner: &str,
    at: &Place,
    turn: i64,
    path: &str,
) -> Result<(), StorageError> {
    db.lock()?.execute(
        "DELETE FROM code_snapshots
         WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3 AND turn >= ?4 AND path = ?5",
        params![owner, at.project, at.session, turn, path],
    )?;
    Ok(())
}

/// Keeps the snapshots of the newest `keep` requests only, so old file texts do not pile up.
pub fn trim_before(db: &Db, owner: &str, at: &Place, keep: u32) -> Result<(), StorageError> {
    db.lock()?.execute(
        "DELETE FROM code_snapshots WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3
           AND turn NOT IN
           (SELECT DISTINCT turn FROM code_snapshots WHERE project_id = ?2 AND session = ?3
            ORDER BY turn DESC LIMIT ?4)",
        params![owner, at.project, at.session, keep],
    )?;
    Ok(())
}
