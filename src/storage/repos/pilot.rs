//! What Pilot was asked to do, and how it went. Never screen contents, pictures or secrets.

use rusqlite::params;

use crate::storage::{Db, StorageError};

/// Tasks kept per owner.
const KEPT: i64 = 200;

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub id: String,
    pub request: String,
    pub outcome: String,
    pub ok: bool,
    /// JSON: `[{"text":"Opened Maps","ok":true}]`.
    pub steps: String,
    pub created_at: i64,
}

/// A task to be stored.
pub struct New<'a> {
    pub request: &'a str,
    pub outcome: &'a str,
    pub ok: bool,
    pub steps: &'a str,
}

/// Stores a task and drops the oldest beyond the limit.
pub fn add(db: &Db, owner: &str, t: &New<'_>, now: i64) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "INSERT INTO pilot_tasks (id, owner_id, request, outcome, ok, steps, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            uuid::Uuid::new_v4().to_string(),
            owner,
            t.request,
            t.outcome,
            t.ok,
            t.steps,
            now
        ],
    )?;
    conn.execute(
        "DELETE FROM pilot_tasks WHERE owner_id = ?1 AND rowid NOT IN
         (SELECT rowid FROM pilot_tasks WHERE owner_id = ?1
          ORDER BY created_at DESC, rowid DESC LIMIT ?2)",
        params![owner, KEPT],
    )?;
    Ok(())
}

/// Newest first.
#[allow(dead_code)] // For the Pilot page.
pub fn list(db: &Db, owner: &str, limit: usize) -> Result<Vec<Task>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(
        "SELECT id, request, outcome, ok, steps, created_at FROM pilot_tasks
         WHERE owner_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT ?2",
    )?;
    let limit = i64::try_from(limit).unwrap_or(KEPT);
    let rows = stmt.query_map(params![owner, limit], |r| {
        Ok(Task {
            id: r.get(0)?,
            request: r.get(1)?,
            outcome: r.get(2)?,
            ok: r.get(3)?,
            steps: r.get(4)?,
            created_at: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[allow(dead_code)] // For the Pilot page.
pub fn delete(db: &Db, owner: &str, id: &str) -> Result<(), StorageError> {
    db.lock()?.execute(
        "DELETE FROM pilot_tasks WHERE owner_id = ?1 AND id = ?2",
        params![owner, id],
    )?;
    Ok(())
}

pub fn clear(db: &Db, owner: &str) -> Result<(), StorageError> {
    db.lock()?.execute(
        "DELETE FROM pilot_tasks WHERE owner_id = ?1",
        params![owner],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::owners;

    #[test]
    fn the_newest_are_kept_and_can_be_removed() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        owners::create(&db, "b", "h", 1).expect("owner");
        let t = |request| New {
            request,
            outcome: "ok",
            ok: true,
            steps: "[]",
        };
        for i in 0..205 {
            add(&db, "a", &t("go"), i).expect("add");
        }
        add(&db, "b", &t("other"), 1).expect("add");
        let all = list(&db, "a", 500).expect("list");
        assert_eq!(
            (all.len(), all[0].created_at, all[199].created_at),
            (200, 204, 5)
        );
        assert_eq!(list(&db, "a", 2).expect("list").len(), 2);
        delete(&db, "b", &all[0].id).expect("not theirs");
        delete(&db, "a", &all[0].id).expect("delete");
        assert_eq!(list(&db, "a", 500).expect("list").len(), 199);
        clear(&db, "a").expect("clear");
        assert!(list(&db, "a", 500).expect("list").is_empty());
        assert_eq!(list(&db, "b", 9).expect("list").len(), 1);
    }
}
