//! What the app remembers about the person, and how far each conversation was looked through.

use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};

use crate::storage::{Db, StorageError};

/// Most facts one person can have. All of them are shown to a model at every look.
pub const MOST: usize = 200;

/// A remembered fact.
#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    pub id: String,
    pub text: String,
    pub created_at: i64,
    /// When the text last changed.
    pub updated_at: i64,
    pub origin: Origin,
}

/// Where a fact was learned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Origin {
    /// Stored before the app kept this, or restored from a backup.
    #[default]
    Unknown,
    /// Written on the memory page.
    Person,
    Chat,
    Code,
    Pilot,
}

impl Origin {
    fn code(self) -> &'static str {
        match self {
            Self::Unknown => "",
            Self::Person => "person",
            Self::Chat => "chat",
            Self::Code => "code",
            Self::Pilot => "pilot",
        }
    }

    fn from_code(code: &str) -> Self {
        match code {
            "person" => Self::Person,
            "chat" => Self::Chat,
            "code" => Self::Code,
            "pilot" => Self::Pilot,
            _ => Self::Unknown,
        }
    }
}

/// One change to the facts. Changes to a fact carry the text they were decided on, so a fact
/// that became something else in the meantime is left alone.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Add(String),
    Update {
        id: String,
        was: String,
        text: String,
    },
    Remove {
        id: String,
        was: String,
    },
}

/// What came of a list of changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
}

impl Tally {
    pub fn any(self) -> bool {
        self.added + self.updated + self.removed > 0
    }
}

/// Words that say nothing by themselves, so two facts that differ only in them are the same.
const FILLER: [&str; 15] = [
    "a", "an", "the", "user", "user's", "person", "they", "their", "he", "she", "is", "are", "i",
    "my", "i'm",
];

/// The words that carry the meaning of a fact.
pub fn meaning(text: &str) -> BTreeSet<String> {
    text.to_lowercase()
        .split(|c: char| {
            c.is_whitespace()
                || (c.is_ascii_punctuation() && !matches!(c, '\'' | '+' | '#'))
                || c == '\u{964}'
        })
        .filter(|w| !w.is_empty() && !FILLER.contains(w))
        // "likes" and "like" are one word here.
        .map(|w| match w.strip_suffix('s') {
            Some(short) if short.len() > 2 => short.to_string(),
            _ => w.to_string(),
        })
        .collect()
}

/// True when both sentences say the same.
pub fn alike(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim()) || {
        let (a, b) = (meaning(a), meaning(b));
        !a.is_empty() && a == b
    }
}

fn read(conn: &Connection, owner: &str) -> rusqlite::Result<Vec<Fact>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, text, created_at, updated_at, origin FROM memory_facts
         WHERE owner_id = ?1 ORDER BY created_at, rowid",
    )?;
    let rows = stmt.query_map(params![owner], |r| {
        Ok(Fact {
            id: r.get(0)?,
            text: r.get(1)?,
            created_at: r.get(2)?,
            updated_at: r.get(3)?,
            origin: Origin::from_code(&r.get::<_, String>(4)?),
        })
    })?;
    rows.collect()
}

/// Lists facts, oldest first.
pub fn list(db: &Db, owner: &str) -> Result<Vec<Fact>, StorageError> {
    Ok(read(&*db.lock()?, owner)?)
}

/// Carries out changes in one step, so conversations that finish together cannot store the
/// same fact twice or work on half of each other's changes.
pub fn apply(
    db: &Db,
    owner: &str,
    changes: &[Change],
    origin: Origin,
    now: i64,
) -> Result<Tally, StorageError> {
    let mut conn = db.lock()?;
    let tx = conn.transaction()?;
    let mut facts = read(&tx, owner)?;
    let mut tally = Tally::default();
    for change in changes {
        match change {
            Change::Add(text) => {
                let text = text.trim();
                let known = facts.iter().any(|f| alike(&f.text, text));
                if text.is_empty() || known || facts.len() >= MOST {
                    continue;
                }
                let fact = Fact {
                    id: uuid::Uuid::new_v4().to_string(),
                    text: text.to_string(),
                    created_at: now,
                    updated_at: now,
                    origin,
                };
                tx.execute(
                    "INSERT INTO memory_facts (id, owner_id, text, created_at, updated_at, origin)
                     VALUES (?1, ?2, ?3, ?4, ?4, ?5)",
                    params![fact.id, owner, fact.text, now, origin.code()],
                )?;
                facts.push(fact);
                tally.added += 1;
            }
            Change::Update { id, was, text } => {
                let text = text.trim();
                let there = facts.iter().position(|f| f.id == *id && f.text == *was);
                let Some(at) = there.filter(|_| !text.is_empty() && text != was.trim()) else {
                    continue;
                };
                // The new text is what another fact says already: one of them is enough.
                if facts.iter().any(|f| f.id != *id && alike(&f.text, text)) {
                    tx.execute(
                        "DELETE FROM memory_facts WHERE owner_id = ?1 AND id = ?2",
                        params![owner, id],
                    )?;
                    facts.remove(at);
                    tally.removed += 1;
                    continue;
                }
                tx.execute(
                    "UPDATE memory_facts SET text = ?3, updated_at = ?4, origin = ?5
                     WHERE owner_id = ?1 AND id = ?2",
                    params![owner, id, text, now, origin.code()],
                )?;
                facts[at].text = text.to_string();
                tally.updated += 1;
            }
            Change::Remove { id, was } => {
                let Some(at) = facts.iter().position(|f| f.id == *id && f.text == *was) else {
                    continue;
                };
                tx.execute(
                    "DELETE FROM memory_facts WHERE owner_id = ?1 AND id = ?2",
                    params![owner, id],
                )?;
                facts.remove(at);
                tally.removed += 1;
            }
        }
    }
    tx.commit()?;
    Ok(tally)
}

/// Deletes every fact.
pub fn clear(db: &Db, owner: &str) -> Result<(), StorageError> {
    db.lock()?.execute(
        "DELETE FROM memory_facts WHERE owner_id = ?1",
        params![owner],
    )?;
    Ok(())
}

/// Up to when a conversation was looked through, by the time of its messages.
pub fn looked(db: &Db, owner: &str, place: &str) -> Result<i64, StorageError> {
    let upto = db
        .lock()?
        .query_row(
            "SELECT upto FROM memory_looks WHERE owner_id = ?1 AND place = ?2",
            params![owner, place],
            |r| r.get(0),
        )
        .optional()?;
    Ok(upto.unwrap_or_default())
}

/// Notes that a conversation was looked through up to a message. Never goes back.
pub fn set_looked(db: &Db, owner: &str, place: &str, upto: i64) -> Result<(), StorageError> {
    db.lock()?.execute(
        "INSERT INTO memory_looks (owner_id, place, upto) VALUES (?1, ?2, ?3)
         ON CONFLICT(owner_id, place) DO UPDATE SET upto = MAX(upto, excluded.upto)",
        params![owner, place, upto],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::owners;

    fn db() -> Db {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h1", 1).expect("a");
        owners::create(&db, "b", "h2", 1).expect("b");
        db
    }

    fn add(db: &Db, owner: &str, text: &str) -> Tally {
        apply(db, owner, &[Change::Add(text.into())], Origin::Chat, 1).expect("add")
    }

    #[test]
    fn dedupes_and_scopes_by_owner() {
        let db = db();
        for text in ["Likes Rust", "likes rust", " ", "The user likes Rust."] {
            add(&db, "a", text);
        }
        let facts = list(&db, "a").expect("list");
        assert_eq!(facts.len(), 1);
        assert!(list(&db, "b").expect("list b").is_empty());
        let gone = Change::Remove {
            id: facts[0].id.clone(),
            was: facts[0].text.clone(),
        };
        let other = apply(&db, "b", std::slice::from_ref(&gone), Origin::Chat, 2);
        assert!(!other.expect("other owner").any());
        assert_eq!(list(&db, "a").expect("list").len(), 1);
        clear(&db, "a").expect("clear");
        assert!(list(&db, "a").expect("list").is_empty());
    }

    #[test]
    fn only_the_same_meaning_counts_as_known() {
        assert!(alike("User likes the Rust language", "Like Rust language."));
        assert!(!alike("Eats meat on Mondays", "Never eats meat on Mondays"));
        assert!(!alike("Works at Acme in Pune", "Works at Globex in Pune"));
        assert!(!alike("Writes C", "Writes C++"));
    }

    #[test]
    fn a_change_to_a_fact_that_moved_on_is_dropped() {
        let db = db();
        add(&db, "a", "Lives in Pune");
        let id = list(&db, "a").expect("list")[0].id.clone();
        let to = |was: &str, text: &str| Change::Update {
            id: id.clone(),
            was: was.into(),
            text: text.into(),
        };
        let first = [to("Lives in Pune", "Lives in Goa")];
        assert_eq!(
            apply(&db, "a", &first, Origin::Code, 5)
                .expect("first")
                .updated,
            1
        );
        // The second conversation still knew the old text.
        let late = [to("Lives in Pune", "Lives in Delhi")];
        assert!(!apply(&db, "a", &late, Origin::Chat, 6).expect("late").any());
        let fact = list(&db, "a").expect("list").remove(0);
        assert_eq!(fact.text, "Lives in Goa");
        assert_eq!((fact.created_at, fact.updated_at), (1, 5));
        assert_eq!(fact.origin, Origin::Code);
    }

    #[test]
    fn an_update_that_repeats_another_fact_merges_them() {
        let db = db();
        add(&db, "a", "Has a dog");
        add(&db, "a", "Has a dog named Bruno");
        let first = list(&db, "a").expect("list").remove(0);
        let change = Change::Update {
            id: first.id,
            was: first.text,
            text: "Has a dog named Bruno.".into(),
        };
        apply(&db, "a", &[change], Origin::Chat, 2).expect("merge");
        let left = list(&db, "a").expect("list");
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].text, "Has a dog named Bruno");
    }

    #[test]
    fn conversations_that_finish_together_store_a_fact_once() {
        let db = db();
        let all: Vec<_> = (0..8)
            .map(|_| {
                let db = db.clone();
                std::thread::spawn(move || add(&db, "a", "Is called Asha").added)
            })
            .collect();
        let added: usize = all.into_iter().map(|t| t.join().expect("thread")).sum();
        assert_eq!(added, 1);
        assert_eq!(list(&db, "a").expect("list").len(), 1);
    }

    #[test]
    fn there_is_a_limit() {
        let db = db();
        for n in 0..MOST + 5 {
            add(&db, "a", &format!("Fact number {n}"));
        }
        assert_eq!(list(&db, "a").expect("list").len(), MOST);
    }

    #[test]
    fn the_mark_of_a_look_never_goes_back() {
        let db = db();
        assert_eq!(looked(&db, "a", "c").expect("none"), 0);
        set_looked(&db, "a", "c", 9).expect("set");
        set_looked(&db, "a", "c", 4).expect("older");
        assert_eq!(looked(&db, "a", "c").expect("mark"), 9);
        assert_eq!(looked(&db, "b", "c").expect("other"), 0);
    }
}
