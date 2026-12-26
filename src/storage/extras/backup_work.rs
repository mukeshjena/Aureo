//! The rest of a backup: code projects with their talks, Pilot history, routines, which chats
//! are archived and what was ticked in them. Rows travel as JSON objects holding only the columns named here.

use std::collections::HashSet;

use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{params, params_from_iter, Transaction};
use serde_json::{Map, Value};

use crate::storage::{Db, StorageError};

/// Table rows by table name.
pub type Rows = Map<String, Value>;

const MOST_ROWS: usize = 500_000;

/// Projects come before what belongs to them. Whether a project may change files without
/// asking is left out on purpose: a file must not grant that.
pub const TABLES: [(&str, &[&str]); 9] = [
    (
        "code_projects",
        &[
            "id",
            "name",
            "root",
            "profile_id",
            "plan",
            "session",
            "created_at",
            "updated_at",
        ],
    ),
    (
        "code_entries",
        &[
            "project_id",
            "session",
            "kind",
            "content",
            "meta",
            "compacted",
            "created_at",
        ],
    ),
    ("code_titles", &["project_id", "session", "title"]),
    (
        "pilot_tasks",
        &["id", "request", "outcome", "ok", "steps", "created_at"],
    ),
    (
        "pilot_routines",
        &[
            "id",
            "name",
            "request",
            "at",
            "days",
            "active",
            "cue",
            "created_at",
        ],
    ),
    ("archived_chats", &["chat_id"]),
    ("message_marks", &["message_id", "chat_id", "slot", "value"]),
    ("chat_folders", &["chat_id", "folder"]),
    (
        "reviews",
        &[
            "id", "course", "question", "options", "answer", "why", "step", "due",
        ],
    ),
];

/// What the rest of a restore added.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Added {
    pub projects: usize,
    pub routines: usize,
    pub tasks: usize,
}

fn json(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Integer(n) => n.into(),
        ValueRef::Real(n) => n.into(),
        ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned().into(),
        ValueRef::Null | ValueRef::Blob(_) => Value::Null,
    }
}

fn sql(value: &Value) -> Sql {
    match value {
        Value::Bool(b) => Sql::Integer((*b).into()),
        Value::Number(n) => n
            .as_i64()
            .map_or_else(|| Sql::Real(n.as_f64().unwrap_or_default()), Sql::Integer),
        Value::String(s) => Sql::Text(s.clone()),
        _ => Sql::Null,
    }
}

/// Every row of the owner, oldest first.
pub fn dump(db: &Db, owner: &str) -> Result<Rows, StorageError> {
    let conn = db.lock()?;
    let mut out = Rows::new();
    for (table, columns) in TABLES {
        let mut stmt = conn.prepare(&format!(
            "SELECT {} FROM {table} WHERE owner_id = ?1 ORDER BY rowid",
            columns.join(", ")
        ))?;
        let rows = stmt.query_map(params![owner], |r| {
            let mut row = Map::new();
            for (i, column) in columns.iter().enumerate() {
                row.insert((*column).to_string(), json(r.get_ref(i)?));
            }
            Ok(Value::Object(row))
        })?;
        out.insert(
            table.to_string(),
            rows.collect::<Result<Vec<_>, _>>()?.into(),
        );
    }
    Ok(out)
}

/// Adds one row. A row that is already there, or lacks something it needs, is passed over.
fn insert(
    tx: &Transaction<'_>,
    owner: &str,
    table: &str,
    columns: &[&str],
    row: &Map<String, Value>,
) -> Result<bool, StorageError> {
    let given: Vec<&str> = columns
        .iter()
        .copied()
        .filter(|c| row.get(*c).is_some_and(|v| !v.is_null()))
        .collect();
    let marks: Vec<String> = (2..=given.len() + 1).map(|i| format!("?{i}")).collect();
    let mut values = vec![Sql::Text(owner.to_string())];
    values.extend(given.iter().filter_map(|c| row.get(*c)).map(sql));
    let n = tx.execute(
        &format!(
            "INSERT OR IGNORE INTO {table} (owner_id, {}) VALUES (?1, {})",
            given.join(", "),
            marks.join(", ")
        ),
        params_from_iter(values),
    )?;
    Ok(n == 1)
}

/// Whether the owner has a row with this id, so nothing restored points at nothing.
fn owns(tx: &Transaction<'_>, owner: &str, table: &str, id: &str) -> Result<bool, StorageError> {
    let found = tx
        .prepare(&format!(
            "SELECT 1 FROM {table} WHERE owner_id = ?1 AND id = ?2"
        ))?
        .exists(params![owner, id])?;
    Ok(found)
}

/// Adds what is new. Talks and titles only come with a project that was not there, and the
/// archive mark and the ticks only with a chat that was just restored.
pub fn import(
    tx: &Transaction<'_>,
    owner: &str,
    rows: &Rows,
    fresh_chats: &HashSet<&str>,
) -> Result<Added, StorageError> {
    let mut added = Added::default();
    let mut fresh: HashSet<String> = HashSet::new();
    for (table, columns) in TABLES {
        let list = rows.get(table).and_then(Value::as_array);
        for row in list.into_iter().flatten().take(MOST_ROWS) {
            let Some(mut row) = row.as_object().cloned() else {
                continue;
            };
            let text = |key: &str| row.get(key).and_then(Value::as_str).unwrap_or_default();
            let wanted = match table {
                "code_entries" | "code_titles" => fresh.contains(text("project_id")),
                "archived_chats" | "chat_folders" => fresh_chats.contains(text("chat_id")),
                // A message that did not fit is not there to be ticked.
                "message_marks" => {
                    fresh_chats.contains(text("chat_id"))
                        && owns(tx, owner, "messages", text("message_id"))?
                }
                _ => true,
            };
            if !wanted {
                continue;
            }
            let (id, profile) = (text("id").to_string(), text("profile_id").to_string());
            if table == "code_projects" && !owns(tx, owner, "profiles", &profile)? {
                row.remove("profile_id");
            }
            if !insert(tx, owner, table, columns, &row)? {
                continue;
            }
            match table {
                "code_projects" => {
                    // Starts like a new project, whatever the file says.
                    tx.execute(
                        "UPDATE code_projects SET auto = 1 WHERE owner_id = ?1 AND id = ?2",
                        [owner, &id],
                    )?;
                    added.projects += 1;
                    fresh.insert(id);
                }
                "pilot_routines" => added.routines += 1,
                "pilot_tasks" => added.tasks += 1,
                _ => {}
            }
        }
    }
    Ok(added)
}
