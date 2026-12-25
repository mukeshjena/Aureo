//! Usage log and per-profile totals.

use rusqlite::params;

use crate::storage::{Db, StorageError};

/// Totals for one profile over a period.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageRow {
    pub profile_name: String,
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub cost: Option<f64>,
}

/// Records one completed request.
#[allow(clippy::too_many_arguments)]
pub fn log(
    db: &Db,
    owner: &str,
    profile_id: &str,
    profile_name: &str,
    ts: i64,
    tin: u32,
    tout: u32,
    cost: Option<f64>,
) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "INSERT INTO usage_log (owner_id, profile_id, profile_name, ts, tokens_in, tokens_out, cost) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![owner, profile_id, profile_name, ts, tin, tout, cost],
    )?;
    Ok(())
}

/// Totals per profile since `since` (Unix seconds).
pub fn totals_since(db: &Db, owner: &str, since: i64) -> Result<Vec<UsageRow>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(
        "SELECT profile_name, SUM(tokens_in), SUM(tokens_out), SUM(cost) FROM usage_log
         WHERE owner_id = ?1 AND ts >= ?2 GROUP BY profile_id ORDER BY SUM(tokens_in + tokens_out) DESC",
    )?;
    let rows = stmt.query_map(params![owner, since], |r| {
        Ok(UsageRow {
            profile_name: r.get(0)?,
            tokens_in: r.get(1)?,
            tokens_out: r.get(2)?,
            cost: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Tokens (in + out) used by a profile since `since`; used for spend and token caps.
pub fn tokens_since(
    db: &Db,
    owner: &str,
    profile_id: &str,
    since: i64,
) -> Result<i64, StorageError> {
    let conn = db.lock()?;
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(tokens_in + tokens_out), 0) FROM usage_log WHERE owner_id=?1 AND profile_id=?2 AND ts >= ?3",
        params![owner, profile_id, since],
        |r| r.get(0),
    )?)
}

/// Money recorded for a profile since `since`; requests logged without a cost count as zero.
pub fn cost_since(db: &Db, owner: &str, profile_id: &str, since: i64) -> Result<f64, StorageError> {
    let conn = db.lock()?;
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(cost), 0) FROM usage_log WHERE owner_id=?1 AND profile_id=?2 AND ts >= ?3",
        params![owner, profile_id, since],
        |r| r.get(0),
    )?)
}

/// Tokens of stored replies per chat and profile, for per-chat cost.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatTokens {
    pub chat_title: String,
    pub profile_id: String,
    pub tokens_in: i64,
    pub tokens_out: i64,
}

/// Per chat and profile token sums over assistant replies, most recently active chats first.
pub fn chat_tokens(db: &Db, owner: &str, limit: i64) -> Result<Vec<ChatTokens>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(
        "SELECT c.title, m.profile_id, SUM(COALESCE(m.tokens_in, 0)), SUM(COALESCE(m.tokens_out, 0))
         FROM messages m JOIN chats c ON c.id = m.chat_id
         WHERE m.owner_id = ?1 AND m.kind = 'assistant' AND m.profile_id IS NOT NULL
         GROUP BY m.chat_id, m.profile_id ORDER BY MAX(c.updated_at) DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![owner, limit], |r| {
        Ok(ChatTokens {
            chat_title: r.get(0)?,
            profile_id: r.get(1)?,
            tokens_in: r.get(2)?,
            tokens_out: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::owners;

    #[test]
    fn totals_group_by_profile_and_respect_period() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        log(&db, "a", "p1", "One", 100, 10, 20, Some(0.5)).expect("log");
        log(&db, "a", "p1", "One", 200, 5, 5, None).expect("log");
        log(&db, "a", "p2", "Two", 10, 1, 1, None).expect("old");
        let rows = totals_since(&db, "a", 50).expect("totals");
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].tokens_in, rows[0].tokens_out), (15, 25));
        assert_eq!(tokens_since(&db, "a", "p1", 150).expect("since"), 10);
        assert!((cost_since(&db, "a", "p1", 0).expect("cost") - 0.5).abs() < 1e-9);
    }
}
