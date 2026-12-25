//! The conversations of a project and what was said in them.

use rusqlite::{params, Connection};

use super::{Entry, Kind, Place, Talk};
use crate::storage::{Db, StorageError};

/// Adds to a conversation; returns the new entry's id.
pub fn append(
    db: &Db,
    owner: &str,
    at: &Place,
    kind: Kind,
    content: &str,
    meta: &str,
    now: i64,
) -> Result<i64, StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "INSERT INTO code_entries (owner_id, project_id, kind, content, meta, created_at, session)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            owner,
            at.project,
            kind.code(),
            content,
            meta,
            now,
            at.session
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// History of a conversation, oldest first.
pub fn entries(db: &Db, owner: &str, at: &Place) -> Result<Vec<Entry>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(
        "SELECT id, kind, content, meta, compacted, created_at FROM code_entries
         WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3 ORDER BY id",
    )?;
    let rows = stmt.query_map(params![owner, at.project, at.session], |r| {
        Ok(Entry {
            id: r.get(0)?,
            kind: Kind::from_code(&r.get::<_, String>(1)?),
            content: r.get(2)?,
            meta: r.get(3)?,
            compacted: r.get(4)?,
            at: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Marks everything up to and including `upto` as covered by a summary.
pub fn compact(db: &Db, owner: &str, at: &Place, upto: i64) -> Result<(), StorageError> {
    db.lock()?.execute(
        "UPDATE code_entries SET compacted = 1
         WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3 AND id <= ?4",
        params![owner, at.project, at.session, upto],
    )?;
    Ok(())
}

/// Conversations of a project, newest first.
pub fn talks(db: &Db, owner: &str, project_id: &str) -> Result<Vec<Talk>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(
        // Copied entries all carry the moment of the copy, and an older one starts alike.
        "SELECT t.session, t.newest, t.title,
                EXISTS (SELECT 1 FROM code_entries o WHERE o.project_id = ?2
                   AND o.session < t.session AND o.kind = 'user' AND o.content = t.title)
                AND 1 < (SELECT COUNT(*) FROM code_entries c WHERE c.project_id = ?2
                   AND c.session = t.session AND c.created_at = t.oldest),
                (SELECT title FROM code_titles n WHERE n.owner_id = ?1 AND n.project_id = ?2
                   AND n.session = t.session)
         FROM (SELECT session, MAX(created_at) AS newest, MIN(created_at) AS oldest,
                      MAX(id) AS last,
                      (SELECT content FROM code_entries f WHERE f.project_id = e.project_id
                         AND f.session = e.session AND f.kind = 'user' ORDER BY f.id LIMIT 1)
                         AS title
               FROM code_entries e WHERE owner_id = ?1 AND project_id = ?2 AND session >= 0
               GROUP BY session) t
         ORDER BY t.last DESC",
    )?;
    let rows = stmt.query_map(params![owner, project_id], |r| {
        Ok(Talk {
            session: r.get(0)?,
            updated_at: r.get(1)?,
            title: match r.get::<_, Option<String>>(4)? {
                Some(named) => named,
                None => r.get::<_, Option<String>>(2)?.unwrap_or_default(),
            },
            forked: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Names a conversation; no name brings back its first request.
pub fn rename(db: &Db, owner: &str, at: &Place, title: &str) -> Result<(), StorageError> {
    let title = title.trim();
    let conn = db.lock()?;
    if title.is_empty() {
        conn.execute(
            "DELETE FROM code_titles WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3",
            params![owner, at.project, at.session],
        )?;
    } else {
        conn.execute(
            "INSERT OR REPLACE INTO code_titles (owner_id, project_id, session, title)
             VALUES (?1, ?2, ?3, ?4)",
            params![owner, at.project, at.session, title],
        )?;
    }
    Ok(())
}

/// A number no conversation of the project has.
fn next_session(conn: &Connection, project: &str) -> rusqlite::Result<i64> {
    conn.query_row(
        // One set aside keeps its number, so that it can come back.
        "SELECT MAX(COALESCE((SELECT MAX(MAX(session), -1 - MIN(session)) FROM code_entries
                              WHERE project_id = ?1), 0),
                    COALESCE((SELECT MAX(session) FROM code_titles WHERE project_id = ?1), 0),
                    COALESCE((SELECT session FROM code_projects WHERE id = ?1), 0)) + 1",
        params![project],
        |r| r.get(0),
    )
}

/// The number for a new conversation.
pub fn fresh(db: &Db, project: &str) -> Result<i64, StorageError> {
    let conn = db.lock()?;
    Ok(next_session(&conn, project)?)
}

/// Deletes entry `from` and everything after it in a conversation.
pub fn cut_talk(db: &Db, owner: &str, at: &Place, from: i64) -> Result<(), StorageError> {
    db.lock()?.execute(
        "DELETE FROM code_entries
         WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3 AND id >= ?4",
        params![owner, at.project, at.session, from],
    )?;
    Ok(())
}

/// Copies a conversation, without entry `before` and what follows it, into a new one, opens that
/// and returns its number. The changes made so far can be undone from the copy as well.
pub fn fork_talk(
    db: &Db,
    owner: &str,
    at: &Place,
    before: i64,
    now: i64,
) -> Result<i64, StorageError> {
    let mut conn = db.lock()?;
    let work = conn.transaction()?;
    let next = next_session(&work, &at.project)?;
    work.execute(
        "INSERT INTO code_entries
           (owner_id, project_id, kind, content, meta, created_at, session, compacted)
         SELECT owner_id, project_id, kind, content, meta, ?6, ?5, compacted FROM code_entries
         WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3 AND id < ?4 ORDER BY id",
        params![owner, at.project, at.session, before, next, now],
    )?;
    work.execute(
        "INSERT INTO code_snapshots (owner_id, project_id, session, turn, path, before)
         SELECT owner_id, project_id, ?5, turn, path, before FROM code_snapshots
         WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3 AND turn < ?4 ORDER BY id",
        params![owner, at.project, at.session, before, next],
    )?;
    work.execute(
        "UPDATE code_projects SET session = ?3 WHERE owner_id = ?1 AND id = ?2",
        params![owner, at.project, next],
    )?;
    work.commit()?;
    Ok(next)
}

const TABLES: [&str; 3] = ["code_entries", "code_snapshots", "code_titles"];

/// Moves a conversation from one number to another.
fn renumber(db: &Db, owner: &str, project: &str, from: i64, to: i64) -> Result<(), StorageError> {
    let mut conn = db.lock()?;
    let work = conn.transaction()?;
    for table in TABLES {
        work.execute(
            &format!(
                "UPDATE {table} SET session = ?4
                 WHERE owner_id = ?1 AND project_id = ?2 AND session = ?3"
            ),
            params![owner, project, from, to],
        )?;
    }
    work.commit()?;
    Ok(())
}

/// Hides a conversation that is about to be deleted: it gets a number below zero.
pub fn set_aside(db: &Db, owner: &str, at: &Place) -> Result<(), StorageError> {
    renumber(db, owner, &at.project, at.session, -1 - at.session)
}

/// Shows it again.
pub fn bring_back(db: &Db, owner: &str, at: &Place) -> Result<(), StorageError> {
    renumber(db, owner, &at.project, -1 - at.session, at.session)
}

/// Deletes a conversation that was set aside, or all of them. Tells whether there was one.
/// The files it changed stay as they are.
pub fn drop_aside(db: &Db, owner: &str, at: Option<&Place>) -> Result<bool, StorageError> {
    let mut conn = db.lock()?;
    let work = conn.transaction()?;
    let mut found = 0;
    for table in TABLES {
        found += work.execute(
            &format!(
                "DELETE FROM {table} WHERE owner_id = ?1 AND session < 0
                   AND (?2 IS NULL OR (project_id = ?2 AND session = ?3))"
            ),
            params![owner, at.map(|a| &a.project), at.map(|a| -1 - a.session)],
        )?;
    }
    work.commit()?;
    Ok(found > 0)
}
