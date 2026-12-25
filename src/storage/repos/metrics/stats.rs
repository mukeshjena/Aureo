//! Learned per-profile speeds (exponential moving averages).

use rusqlite::{params, OptionalExtension};

use crate::services::metrics::ema;
use crate::storage::{Db, StorageError};

/// Learned figures for one profile; `None` until a request has been observed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ProfileStats {
    pub prompt_tps: Option<f64>,
    pub gen_tps: Option<f64>,
    pub expected_out: Option<f64>,
    pub chars_per_token: Option<f64>,
}

/// Loads stats for a profile.
pub fn get(db: &Db, owner: &str, profile: &str) -> Result<ProfileStats, StorageError> {
    let conn = db.lock()?;
    let row = conn
        .query_row(
            "SELECT prompt_tps, gen_tps, expected_out, chars_per_token FROM profile_stats WHERE owner_id=?1 AND profile_id=?2",
            params![owner, profile],
            |r| Ok(ProfileStats { prompt_tps: r.get(0)?, gen_tps: r.get(1)?, expected_out: r.get(2)?, chars_per_token: r.get(3)? }),
        )
        .optional()?;
    Ok(row.unwrap_or_default())
}

/// One observed request.
#[derive(Debug, Clone, Copy)]
pub struct Observation {
    pub prompt_tps: Option<f64>,
    pub gen_tps: Option<f64>,
    pub output_tokens: f64,
    pub chars_per_token: Option<f64>,
}

/// Folds an observation into the stored averages.
pub fn record(
    db: &Db,
    owner: &str,
    profile: &str,
    obs: Observation,
    alpha: f64,
) -> Result<(), StorageError> {
    let old = get(db, owner, profile)?;
    let blend =
        |prev: Option<f64>, sample: Option<f64>| sample.map(|s| ema(prev, s, alpha)).or(prev);
    let new = ProfileStats {
        prompt_tps: blend(old.prompt_tps, obs.prompt_tps),
        gen_tps: blend(old.gen_tps, obs.gen_tps),
        expected_out: Some(ema(old.expected_out, obs.output_tokens, alpha)),
        chars_per_token: blend(old.chars_per_token, obs.chars_per_token),
    };
    let conn = db.lock()?;
    conn.execute(
        "INSERT INTO profile_stats (owner_id, profile_id, prompt_tps, gen_tps, expected_out, chars_per_token)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(owner_id, profile_id) DO UPDATE SET prompt_tps=excluded.prompt_tps, gen_tps=excluded.gen_tps,
           expected_out=excluded.expected_out, chars_per_token=excluded.chars_per_token",
        params![owner, profile, new.prompt_tps, new.gen_tps, new.expected_out, new.chars_per_token],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::owners;

    #[test]
    fn averages_learn_and_missing_samples_keep_old_value() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        assert_eq!(get(&db, "a", "p").expect("empty"), ProfileStats::default());
        let first = Observation {
            prompt_tps: Some(100.0),
            gen_tps: Some(10.0),
            output_tokens: 200.0,
            chars_per_token: None,
        };
        record(&db, "a", "p", first, 0.5).expect("first");
        let second = Observation {
            prompt_tps: None,
            gen_tps: Some(20.0),
            output_tokens: 100.0,
            chars_per_token: None,
        };
        record(&db, "a", "p", second, 0.5).expect("second");
        let s = get(&db, "a", "p").expect("get");
        assert_eq!(s.prompt_tps, Some(100.0));
        assert_eq!(s.gen_tps, Some(15.0));
        assert_eq!(s.expected_out, Some(150.0));
    }
}
