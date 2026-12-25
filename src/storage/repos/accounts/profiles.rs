//! Profile repository. Every method takes the owner id.

use rusqlite::{params, Row};

use crate::domain::Profile;
use crate::storage::{Db, StorageError};

const COLUMNS: &str = "id, name, preset_id, base_url, model_id, effort, secret_name, key_hint, position, exhausted_until, enabled";

fn from_row(r: &Row<'_>) -> rusqlite::Result<Profile> {
    Ok(Profile {
        id: r.get(0)?,
        name: r.get(1)?,
        preset_id: r.get(2)?,
        base_url: r.get(3)?,
        model_id: r.get(4)?,
        effort: r.get(5)?,
        secret_name: r.get(6)?,
        key_hint: r.get(7)?,
        position: r.get(8)?,
        exhausted_until: r.get(9)?,
        enabled: r.get::<_, i64>(10)? != 0,
    })
}

/// Lists profiles in fallback-chain order.
pub fn list(db: &Db, owner: &str) -> Result<Vec<Profile>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM profiles WHERE owner_id = ?1 ORDER BY position, created_at"
    ))?;
    let rows = stmt.query_map(params![owner], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Inserts a profile at the end of the chain.
pub fn insert(db: &Db, owner: &str, p: &Profile, now: i64) -> Result<(), StorageError> {
    let conn = db.lock()?;
    let next: i64 = conn.query_row(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM profiles WHERE owner_id = ?1",
        params![owner],
        |r| r.get(0),
    )?;
    conn.execute(
        &format!("INSERT INTO profiles (owner_id, {COLUMNS}, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"),
        params![owner, p.id, p.name, p.preset_id, p.base_url, p.model_id, p.effort, p.secret_name, p.key_hint, next, p.exhausted_until, p.enabled, now],
    )?;
    Ok(())
}

/// Updates editable fields of a profile.
pub fn update(db: &Db, owner: &str, p: &Profile) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE profiles SET name=?3, base_url=?4, model_id=?5, effort=?6, key_hint=?7 WHERE owner_id=?1 AND id=?2",
        params![owner, p.id, p.name, p.base_url, p.model_id, p.effort, p.key_hint],
    )?;
    Ok(())
}

/// Deletes a profile and its saved cap and prices (`pcfg.<id>`).
pub fn delete(db: &Db, owner: &str, id: &str) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "DELETE FROM profiles WHERE owner_id = ?1 AND id = ?2",
        params![owner, id],
    )?;
    conn.execute(
        "DELETE FROM settings WHERE owner_id = ?1 AND key = ?2",
        params![owner, format!("pcfg.{id}")],
    )?;
    Ok(())
}

/// Puts the profiles in the order of `ids`. Those that are not named follow, as they were.
pub fn set_order(db: &Db, owner: &str, ids: &[String]) -> Result<(), StorageError> {
    let mut all = list(db, owner)?;
    all.sort_by_key(|p| ids.iter().position(|id| *id == p.id).unwrap_or(ids.len()));
    let conn = db.lock()?;
    let work = conn.unchecked_transaction()?;
    for (at, p) in all.iter().enumerate() {
        work.execute(
            "UPDATE profiles SET position = ?3 WHERE owner_id = ?1 AND id = ?2",
            params![owner, p.id, at as i64],
        )?;
    }
    work.commit()?;
    Ok(())
}

/// Switches a model on or off.
pub fn set_enabled(db: &Db, owner: &str, id: &str, enabled: bool) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE profiles SET enabled = ?3 WHERE owner_id = ?1 AND id = ?2",
        params![owner, id, enabled],
    )?;
    Ok(())
}

/// Sets or clears the exhausted flag.
pub fn set_exhausted(
    db: &Db,
    owner: &str,
    id: &str,
    until: Option<i64>,
) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE profiles SET exhausted_until = ?3 WHERE owner_id = ?1 AND id = ?2",
        params![owner, id, until],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::owners;

    fn profile(id: &str) -> Profile {
        Profile {
            id: id.into(),
            name: id.into(),
            preset_id: "custom".into(),
            base_url: "http://x".into(),
            model_id: "m".into(),
            effort: None,
            secret_name: format!("p-{id}"),
            key_hint: None,
            position: 0,
            exhausted_until: None,
            enabled: true,
        }
    }

    #[test]
    fn delete_removes_cfg_setting() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        insert(&db, "a", &profile("x"), 1).expect("insert");
        crate::storage::repos::settings::set(&db, "a", "pcfg.x", "{}").expect("set");
        delete(&db, "a", "x").expect("delete");
        let got = crate::storage::repos::settings::get(&db, "a", "pcfg.x").expect("get");
        assert_eq!(got, None);
    }

    #[test]
    fn the_chain_follows_a_new_order() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        for id in ["x", "y", "z"] {
            insert(&db, "a", &profile(id), 1).expect("insert");
        }
        let ids = || -> Vec<String> {
            let all = list(&db, "a").expect("list");
            all.into_iter().map(|p| p.id).collect()
        };
        set_order(&db, "a", &["z".into(), "x".into()]).expect("order");
        assert_eq!(ids(), ["z", "x", "y"]);
        // Nothing named, nothing moved.
        set_order(&db, "a", &["gone".into()]).expect("order");
        assert_eq!(ids(), ["z", "x", "y"]);
    }

    #[test]
    fn profiles_are_owner_scoped() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h1", 1).expect("a");
        owners::create(&db, "b", "h2", 1).expect("b");
        insert(&db, "a", &profile("x"), 1).expect("insert");
        assert!(list(&db, "b").expect("list").is_empty());
        delete(&db, "b", "x").expect("delete as b");
        assert_eq!(list(&db, "a").expect("list").len(), 1);
    }
}
