//! Transactional bulk import used by "Restore from backup".

use std::collections::HashSet;

use rusqlite::{params, OptionalExtension, Transaction};

use crate::domain::{Chat, Message};
use crate::storage::extras::backup_work;
use crate::storage::{Db, StorageError};

/// What a restore added.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Imported {
    pub chats: usize,
    pub messages: usize,
    pub facts: usize,
    pub settings: usize,
    pub projects: usize,
    pub routines: usize,
    /// Entries of the Pilot history.
    pub tasks: usize,
}

/// Returns `id` only when that profile exists for the owner, so restored rows never dangle.
fn known_profile(
    tx: &Transaction<'_>,
    owner: &str,
    id: Option<&str>,
) -> Result<Option<String>, StorageError> {
    let Some(id) = id else { return Ok(None) };
    let found: Option<i64> = tx
        .query_row(
            "SELECT 1 FROM profiles WHERE owner_id = ?1 AND id = ?2",
            params![owner, id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(found.map(|_| id.to_string()))
}

fn insert_chat(tx: &Transaction<'_>, owner: &str, c: &Chat) -> Result<bool, StorageError> {
    let profile = known_profile(tx, owner, c.profile_id.as_deref())?;
    let n = tx.execute(
        "INSERT OR IGNORE INTO chats (id, owner_id, title, pinned, profile_id, summary, created_at, updated_at, summary_upto, instructions, origin_chat_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![c.id, owner, c.title, c.pinned, profile, c.summary, c.created_at, c.updated_at, c.summary_upto, c.instructions, c.origin_chat_id],
    )?;
    Ok(n == 1)
}

fn insert_message(tx: &Transaction<'_>, owner: &str, m: &Message) -> Result<bool, StorageError> {
    let profile = known_profile(tx, owner, m.profile_id.as_deref())?;
    let n = tx.execute(
        "INSERT OR IGNORE INTO messages (id, owner_id, chat_id, parent_id, kind, content, reasoning, profile_id, tokens_in, tokens_out, interrupted, created_at, first_token_ms, total_ms, truncated)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![m.id, owner, m.chat_id, m.parent_id, m.kind.as_str(), m.content, m.reasoning, profile, m.tokens_in, m.tokens_out, m.interrupted, m.created_at, m.first_token_ms, m.total_ms, m.truncated],
    )?;
    Ok(n == 1)
}

fn insert_facts(
    tx: &Transaction<'_>,
    owner: &str,
    facts: &[String],
    now: i64,
) -> Result<usize, StorageError> {
    let mut seen: HashSet<String> = {
        let mut stmt = tx.prepare("SELECT text FROM memory_facts WHERE owner_id = ?1")?;
        let rows = stmt.query_map(params![owner], |r| r.get::<_, String>(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(|t| t.to_lowercase())
            .collect()
    };
    let mut added = 0;
    for text in facts {
        if !seen.insert(text.to_lowercase()) {
            continue;
        }
        tx.execute(
            "INSERT INTO memory_facts (id, owner_id, text, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![uuid::Uuid::new_v4().to_string(), owner, text, now],
        )?;
        added += 1;
    }
    Ok(added)
}

/// What a backup file holds, ready to be added.
pub struct Incoming<'a> {
    pub chats: &'a [Chat],
    pub messages: &'a [Message],
    pub facts: &'a [String],
    pub settings: &'a [(String, String)],
    pub work: &'a backup_work::Rows,
}

/// Imports chats, their messages, memory facts and settings in one transaction. Chats whose id
/// already exists are skipped together with their messages, so restoring twice changes nothing.
/// Any failure rolls everything back.
pub fn import(
    db: &Db,
    owner: &str,
    data: &Incoming<'_>,
    now: i64,
) -> Result<Imported, StorageError> {
    let mut conn = db.lock()?;
    let tx = conn.transaction()?;
    let mut out = Imported::default();
    let mut fresh: HashSet<&str> = HashSet::new();
    for c in data.chats {
        if insert_chat(&tx, owner, c)? {
            fresh.insert(c.id.as_str());
            out.chats += 1;
        }
    }
    for m in data
        .messages
        .iter()
        .filter(|m| fresh.contains(m.chat_id.as_str()))
    {
        if insert_message(&tx, owner, m)? {
            out.messages += 1;
        }
    }
    out.facts = insert_facts(&tx, owner, data.facts, now)?;
    for (key, value) in data.settings {
        tx.execute(
            "INSERT INTO settings (owner_id, key, value) VALUES (?1, ?2, ?3)
             ON CONFLICT(owner_id, key) DO UPDATE SET value = excluded.value",
            params![owner, key, value],
        )?;
        out.settings += 1;
    }
    let added = backup_work::import(&tx, owner, data.work, &fresh)?;
    (out.projects, out.routines, out.tasks) = (added.projects, added.routines, added.tasks);
    tx.commit()?;
    Ok(out)
}
