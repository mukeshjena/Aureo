//! Loads and saves per-profile settings and test results through the settings table.

use std::collections::HashMap;

use super::limits::ProfileCfg;
use super::probe_store::StoredProbe;
use crate::storage::repos::settings;
use crate::storage::{Db, StorageError};

fn cfg_key(profile_id: &str) -> String {
    format!("pcfg.{profile_id}")
}

fn probe_key(group: &str) -> String {
    format!("probes.{group}")
}

/// Cap and prices of a profile; defaults when nothing is saved.
pub fn load(db: &Db, owner: &str, profile_id: &str) -> ProfileCfg {
    settings::get(db, owner, &cfg_key(profile_id))
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Saves cap and prices of a profile.
pub fn save(db: &Db, owner: &str, profile_id: &str, cfg: &ProfileCfg) -> Result<(), StorageError> {
    let json = serde_json::to_string(cfg).unwrap_or_default();
    settings::set(db, owner, &cfg_key(profile_id), &json)
}

/// Saved test results of one provider group, by model id.
pub fn load_probes(db: &Db, owner: &str, group: &str) -> HashMap<String, StoredProbe> {
    settings::get(db, owner, &probe_key(group))
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Merges new results into the saved ones of a provider group.
pub fn save_probes(
    db: &Db,
    owner: &str,
    group: &str,
    new: impl IntoIterator<Item = (String, StoredProbe)>,
) -> Result<(), StorageError> {
    let mut all = load_probes(db, owner, group);
    all.extend(new);
    let json = serde_json::to_string(&all).unwrap_or_default();
    settings::set(db, owner, &probe_key(group), &json)
}

/// Drops the saved test result of one model from a provider group.
pub fn forget_probe(db: &Db, owner: &str, group: &str, model_id: &str) -> Result<(), StorageError> {
    let mut all = load_probes(db, owner, group);
    if all.remove(model_id).is_none() {
        return Ok(());
    }
    let json = serde_json::to_string(&all).unwrap_or_default();
    settings::set(db, owner, &probe_key(group), &json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::owners;

    #[test]
    fn cfg_and_probes_persist() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        assert_eq!(load(&db, "a", "p"), ProfileCfg::default());
        let c = ProfileCfg {
            cap: Some(5.0),
            price_in: Some(1.5),
            ..Default::default()
        };
        save(&db, "a", "p", &c).expect("save");
        assert_eq!(load(&db, "a", "p"), c);
        let pr = StoredProbe {
            ok_ms: Some(10),
            fail: None,
            ts: 5,
        };
        save_probes(&db, "a", "g", [("m1".to_string(), pr.clone())]).expect("save");
        save_probes(&db, "a", "g", [("m2".to_string(), pr.clone())]).expect("save");
        let got = load_probes(&db, "a", "g");
        assert_eq!(got.len(), 2);
        assert_eq!(got["m1"], pr);
        forget_probe(&db, "a", "g", "m1").expect("forget");
        let got = load_probes(&db, "a", "g");
        assert_eq!(got.len(), 1);
        assert!(got.contains_key("m2"));
    }
}
