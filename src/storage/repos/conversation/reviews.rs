//! Questions that come back: each quiz question that was answered returns after a while, sooner
//! when the answer was wrong, later each time it was right.

use rusqlite::params;

use crate::storage::{Db, StorageError};

const DAY: i64 = 86_400;
/// Days until a question comes again, by how often in a row it was right.
const DAYS: [i64; 6] = [1, 3, 7, 16, 35, 80];

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub id: String,
    /// What it belongs to.
    pub course: String,
    pub question: String,
    pub options: Vec<String>,
    pub right: Vec<usize>,
    pub why: String,
    pub step: usize,
}

/// When a question comes again, and its new step.
fn next(step: usize, good: bool, now: i64) -> (usize, i64) {
    let step = if good { (step + 1).min(DAYS.len()) } else { 0 };
    let days = DAYS[step.saturating_sub(1).min(DAYS.len() - 1)];
    (step, now + days * DAY)
}

/// Notes how a question was answered. A new one is taken in; one that is not due stays as it is,
/// so answering the same quiz twice in a day does not push it far away.
pub fn answered(
    db: &Db,
    owner: &str,
    card: &Card,
    good: bool,
    now: i64,
) -> Result<(), StorageError> {
    let conn = db.lock()?;
    let mut stmt =
        conn.prepare_cached("SELECT step, due FROM reviews WHERE owner_id = ?1 AND id = ?2")?;
    let known: Option<(usize, i64)> = stmt
        .query_map([owner, &card.id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .next()
        .transpose()?;
    let (step, due) = match known {
        Some((step, due)) if due > now && good => (step, due),
        Some((step, _)) => next(step, good, now),
        None => next(0, good, now),
    };
    let list = |v: &[String]| serde_json::to_string(v).unwrap_or_default();
    let right: Vec<String> = card.right.iter().map(usize::to_string).collect();
    conn.execute(
        "INSERT INTO reviews (id, owner_id, course, question, options, answer, why, step, due)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(owner_id, id) DO UPDATE SET step = ?8, due = ?9",
        params![
            card.id,
            owner,
            card.course,
            card.question,
            list(&card.options),
            right.join(","),
            card.why,
            step,
            due
        ],
    )?;
    Ok(())
}

/// The questions that are due, the longest waiting first.
pub fn due(db: &Db, owner: &str, now: i64, most: usize) -> Result<Vec<Card>, StorageError> {
    let conn = db.lock()?;
    let mut stmt = conn.prepare_cached(
        "SELECT id, course, question, options, answer, why, step FROM reviews
         WHERE owner_id = ?1 AND due <= ?2 ORDER BY due, rowid LIMIT ?3",
    )?;
    let rows = stmt.query_map(
        params![owner, now, i64::try_from(most).unwrap_or(50)],
        |r| {
            let right: String = r.get(4)?;
            Ok(Card {
                id: r.get(0)?,
                course: r.get(1)?,
                question: r.get(2)?,
                options: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
                right: right.split(',').filter_map(|n| n.parse().ok()).collect(),
                why: r.get(5)?,
                step: r.get(6)?,
            })
        },
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// How many there are, and when the next one is due.
pub fn ahead(db: &Db, owner: &str) -> Result<(usize, Option<i64>), StorageError> {
    let conn = db.lock()?;
    let mut stmt =
        conn.prepare_cached("SELECT COUNT(*), MIN(due) FROM reviews WHERE owner_id = ?1")?;
    Ok(stmt.query_row([owner], |r| Ok((r.get(0)?, r.get(1)?)))?)
}

/// Takes a question out for good.
pub fn drop(db: &Db, owner: &str, id: &str) -> Result<(), StorageError> {
    let conn = db.lock()?;
    conn.execute(
        "DELETE FROM reviews WHERE owner_id = ?1 AND id = ?2",
        [owner, id],
    )?;
    Ok(())
}

pub fn clear(db: &Db, owner: &str) -> Result<(), StorageError> {
    db.lock()?
        .execute("DELETE FROM reviews WHERE owner_id = ?1", [owner])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::owners;

    #[test]
    fn right_answers_move_a_question_away_and_wrong_ones_bring_it_back() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "o", "h", 1).expect("owner");
        let card = Card {
            id: "m.r0.q1".into(),
            course: "Rust".into(),
            question: "What owns?".into(),
            options: vec!["a".into(), "b".into()],
            right: vec![1],
            why: "because".into(),
            step: 0,
        };
        let count = |now| due(&db, "o", now, 9).expect("due").len();
        answered(&db, "o", &card, true, 0).expect("first");
        assert_eq!((count(DAY - 1), count(DAY)), (0, 1));
        // Right again before it is due changes nothing.
        answered(&db, "o", &card, true, 10).expect("early");
        assert_eq!(count(DAY), 1);
        answered(&db, "o", &card, true, DAY).expect("second");
        assert_eq!((count(DAY * 3), count(DAY * 4)), (0, 1));
        let back = due(&db, "o", DAY * 4, 9).expect("due")[0].clone();
        assert_eq!(
            (back.right.as_slice(), back.options.len(), back.step),
            ([1].as_slice(), 2, 2)
        );
        answered(&db, "o", &card, false, DAY * 4).expect("wrong");
        assert_eq!((count(DAY * 5 - 1), count(DAY * 5)), (0, 1));
        assert_eq!(ahead(&db, "o").expect("ahead"), (1, Some(DAY * 5)));
        assert_eq!(ahead(&db, "p").expect("ahead"), (0, None));
        drop(&db, "o", &card.id).expect("drop");
        assert_eq!(ahead(&db, "o").expect("ahead").0, 0);
    }
}
