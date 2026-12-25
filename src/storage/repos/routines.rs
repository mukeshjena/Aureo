//! Pilot requests saved to run again, by a tap or by themselves at a time of day.

use rusqlite::{params, Row};

use crate::storage::{Db, StorageError};

#[derive(Debug, Clone, PartialEq)]
pub struct Routine {
    pub id: String,
    pub name: String,
    pub request: String,
    /// Minutes after midnight at which it runs by itself.
    pub at: Option<u16>,
    /// The weekdays it does so, one bit each from Monday on.
    pub days: u8,
    /// Switched off, it only runs by a tap.
    pub on: bool,
    pub created_at: i64,
}

pub const EVERY_DAY: u8 = 0b111_1111;
pub const WORKDAYS: u8 = 0b001_1111;
pub const WEEKEND: u8 = 0b110_0000;

/// Reads "07:30".
pub fn minutes(clock: &str) -> Option<u16> {
    let (h, m) = clock.split_once(':')?;
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then(|| h * 60 + m)
}

/// Writes "07:30".
pub fn clock(at: u16) -> String {
    format!("{:02}:{:02}", at / 60, at % 60)
}

fn read(r: &Row<'_>) -> rusqlite::Result<Routine> {
    Ok(Routine {
        id: r.get(0)?,
        name: r.get(1)?,
        request: r.get(2)?,
        at: r.get(3)?,
        days: r.get(4)?,
        on: r.get(5)?,
        created_at: r.get(6)?,
    })
}

/// Oldest first, so a routine keeps its place.
pub fn list(db: &Db, owner: &str) -> Result<Vec<Routine>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(
        "SELECT id, name, request, at, days, active, created_at FROM pilot_routines
         WHERE owner_id = ?1 ORDER BY created_at, rowid",
    )?;
    let rows = stmt.query_map(params![owner], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(db: &Db, owner: &str, id: &str) -> Result<Option<Routine>, StorageError> {
    Ok(list(db, owner)?.into_iter().find(|r| r.id == id))
}

/// Adds a routine, or changes the one with the same id.
pub fn save(db: &Db, owner: &str, r: &Routine) -> Result<(), StorageError> {
    db.lock()?.execute(
        "INSERT INTO pilot_routines (id, owner_id, name, request, at, days, active, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(id) DO UPDATE SET name = ?3, request = ?4, at = ?5, days = ?6, active = ?7
         WHERE owner_id = ?2",
        params![
            r.id,
            owner,
            r.name,
            r.request,
            r.at,
            r.days,
            r.on,
            r.created_at
        ],
    )?;
    Ok(())
}

pub fn delete(db: &Db, owner: &str, id: &str) -> Result<(), StorageError> {
    db.lock()?.execute(
        "DELETE FROM pilot_routines WHERE owner_id = ?1 AND id = ?2",
        params![owner, id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::owners;

    #[test]
    fn saved_changed_and_removed_only_by_its_owner() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        owners::create(&db, "b", "h", 1).expect("owner");
        let mut r = Routine {
            id: "r1".into(),
            name: "Morning".into(),
            request: "set an alarm".into(),
            at: minutes("07:05"),
            days: EVERY_DAY,
            on: true,
            created_at: 1,
        };
        save(&db, "a", &r).expect("add");
        r.name = "Wake".into();
        (r.days, r.on) = (WORKDAYS, false);
        save(&db, "a", &r).expect("change");
        assert_eq!(list(&db, "a").expect("list"), vec![r.clone()]);
        let other = Routine {
            name: "Theirs".into(),
            ..r.clone()
        };
        save(&db, "b", &other).expect("not theirs");
        delete(&db, "b", "r1").expect("not theirs");
        assert_eq!(get(&db, "a", "r1").expect("get"), Some(r));
        delete(&db, "a", "r1").expect("delete");
        assert!(list(&db, "a").expect("list").is_empty());
    }

    #[test]
    fn times_of_day_are_read_and_written() {
        assert_eq!(minutes("07:05"), Some(425));
        assert_eq!(clock(425), "07:05");
        assert_eq!(minutes("24:00"), None);
        assert_eq!(minutes(""), None);
    }
}
