//! Resolves the local owner from a hashed device identifier.

use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::storage::repos::owners;
use crate::storage::{Db, StorageError};

/// Identity failures.
#[derive(Debug, Error)]
pub enum IdentityError {
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Outcome of resolving the owner at launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub owner_id: String,
    /// True when the device id was unavailable and a random id was generated.
    pub random_fallback: bool,
}

/// `SHA-256(device_id + salt)`, hex encoded. The raw id is never kept.
pub fn owner_hash(device_id: &str, salt: &str) -> String {
    let digest = Sha256::digest(format!("{device_id}{salt}").as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Finds or creates the owner for `device_id` (or a random id when `None`).
pub fn resolve(
    db: &Db,
    device_id: Option<&str>,
    salt: &str,
    now: i64,
) -> Result<Identity, IdentityError> {
    let (hash, random_fallback) = match device_id {
        Some(id) => (owner_hash(id, salt), false),
        None => (Uuid::new_v4().simple().to_string(), true),
    };
    if let Some(owner_id) = owners::find_by_hash(db, &hash)? {
        return Ok(Identity {
            owner_id,
            random_fallback,
        });
    }
    let owner_id = Uuid::new_v4().to_string();
    owners::create(db, &owner_id, &hash, now)?;
    Ok(Identity {
        owner_id,
        random_fallback,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_device_resolves_to_same_owner() {
        let db = Db::open_in_memory().expect("db");
        let a = resolve(&db, Some("abc"), "salt", 1).expect("a");
        let b = resolve(&db, Some("abc"), "salt", 2).expect("b");
        let c = resolve(&db, Some("xyz"), "salt", 3).expect("c");
        assert_eq!(a.owner_id, b.owner_id);
        assert_ne!(a.owner_id, c.owner_id);
    }

    #[test]
    fn hash_hides_raw_id() {
        let h = owner_hash("abc", "salt");
        assert_eq!(h.len(), 64);
        assert!(!h.contains("abc"));
    }
}
