//! Coding projects, their conversations, and what the files held before changes.

mod history;
mod snapshots;
#[cfg(test)]
mod tests;

use rusqlite::{params, Row};

use crate::storage::{Db, StorageError};
pub use history::*;
pub use snapshots::*;

/// Setting: the project that is used for work without a project of its own.
pub const KEY_WORKSPACE: &str = "code.workspace";

/// A granted folder the agent works in.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub root: String,
    /// Changes are made without asking.
    pub auto: bool,
    /// Only reads and plans; nothing is changed.
    pub plan: bool,
    /// The conversation that is open.
    pub session: i64,
    pub profile_id: Option<String>,
    pub updated_at: i64,
}

/// One conversation of one project: what a run, a history and its changes belong to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Place {
    pub project: String,
    pub session: i64,
}

impl Place {
    pub fn new(project: &str, session: i64) -> Self {
        Self {
            project: project.to_string(),
            session,
        }
    }

    /// As one text. The first conversation goes by the project alone, as everything did
    /// before there were several.
    pub fn key(&self) -> String {
        match self.session {
            0 => self.project.clone(),
            n => format!("{}#{n}", self.project),
        }
    }
}

impl Project {
    /// The conversation that is open.
    pub fn place(&self) -> Place {
        Place::new(&self.id, self.session)
    }
}

/// What one history entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The person's request.
    User,
    /// A model reply, tags included.
    Assistant,
    /// What the file actions returned.
    Result,
    /// Shown to the person only.
    Note,
    /// Condensed earlier history.
    Summary,
    /// What a finished request changed; shown to the person only.
    Done,
}

impl Kind {
    fn code(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
            Self::Result => "result",
            Self::Note => "note",
            Self::Summary => "summary",
            Self::Done => "done",
        }
    }

    fn from_code(s: &str) -> Self {
        match s {
            "user" => Self::User,
            "assistant" => Self::Assistant,
            "result" => Self::Result,
            "summary" => Self::Summary,
            "done" => Self::Done,
            _ => Self::Note,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: i64,
    pub kind: Kind,
    pub content: String,
    /// JSON with details for display.
    pub meta: String,
    /// Already covered by a summary, so no longer sent to the model.
    pub compacted: bool,
    /// When it was written.
    pub at: i64,
}

/// One conversation of a project.
#[derive(Debug, Clone, PartialEq)]
pub struct Talk {
    pub session: i64,
    /// The name the person gave it, else its first request.
    pub title: String,
    pub updated_at: i64,
    /// Began as a copy of an older one.
    pub forked: bool,
}

const COLUMNS: &str = "id, name, root, auto, profile_id, updated_at, plan, session";

fn project(r: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: r.get(0)?,
        name: r.get(1)?,
        root: r.get(2)?,
        auto: r.get(3)?,
        profile_id: r.get(4)?,
        updated_at: r.get(5)?,
        plan: r.get(6)?,
        session: r.get(7)?,
    })
}

pub fn create(db: &Db, owner: &str, p: &Project) -> Result<(), StorageError> {
    db.lock()?.execute(
        "INSERT INTO code_projects (id, owner_id, name, root, auto, profile_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![p.id, owner, p.name, p.root, p.auto, p.profile_id, p.updated_at],
    )?;
    Ok(())
}

/// Most recently used first.
pub fn list(db: &Db, owner: &str) -> Result<Vec<Project>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM code_projects WHERE owner_id = ?1 ORDER BY updated_at DESC"
    ))?;
    let rows = stmt.query_map(params![owner], project)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// True when anything was said in the project.
pub fn has_entries(db: &Db, owner: &str, project: &str) -> bool {
    let found = db.lock().ok().and_then(|conn| {
        conn.query_row(
            "SELECT 1 FROM code_entries
             WHERE owner_id = ?1 AND project_id = ?2 AND session >= 0 LIMIT 1",
            params![owner, project],
            |_| Ok(()),
        )
        .ok()
    });
    found.is_some()
}

pub fn get(db: &Db, owner: &str, id: &str) -> Option<Project> {
    list(db, owner).ok()?.into_iter().find(|p| p.id == id)
}

/// Saves the name, mode, model and time of use. Which conversation is open is left alone,
/// so a run that saves the mode never moves the screen.
pub fn update(db: &Db, owner: &str, p: &Project) -> Result<(), StorageError> {
    db.lock()?.execute(
        "UPDATE code_projects SET name = ?3, auto = ?4, profile_id = ?5, updated_at = ?6, plan = ?7
         WHERE owner_id = ?1 AND id = ?2",
        params![
            owner,
            p.id,
            p.name,
            p.auto,
            p.profile_id,
            p.updated_at,
            p.plan
        ],
    )?;
    Ok(())
}

/// Makes `session` the open conversation.
pub fn open(db: &Db, owner: &str, project: &str, session: i64) -> Result<(), StorageError> {
    db.lock()?.execute(
        "UPDATE code_projects SET session = ?3 WHERE owner_id = ?1 AND id = ?2",
        params![owner, project, session],
    )?;
    Ok(())
}

/// Removes the project and its history. The folder and its files stay.
pub fn delete(db: &Db, owner: &str, id: &str) -> Result<(), StorageError> {
    db.lock()?.execute(
        "DELETE FROM code_projects WHERE owner_id = ?1 AND id = ?2",
        params![owner, id],
    )?;
    Ok(())
}

pub fn delete_all(db: &Db, owner: &str) -> Result<(), StorageError> {
    db.lock()?.execute(
        "DELETE FROM code_projects WHERE owner_id = ?1",
        params![owner],
    )?;
    Ok(())
}

/// Meta of a note that says which model took over.
pub const MODEL_NOTE: &str = "model";

impl Entry {
    /// A line about the model, which says nothing about how the work stands.
    pub fn is_model_note(&self) -> bool {
        self.kind == Kind::Note && self.meta == MODEL_NOTE
    }
}
