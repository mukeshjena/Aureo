//! Debug-only seed: reads `seed.toml` from the app data directory, then deletes it.
//! Compiled out of release builds.

use std::path::Path;

use serde::Deserialize;

const SEED_FILE: &str = "seed.toml";

/// Extra profile created by the seed (used to point the app at the mock provider).
#[derive(Debug, Deserialize)]
pub struct SeedProfile {
    pub name: String,
    pub preset: String,
    pub base_url: String,
    pub model: String,
    pub key: String,
}

/// Contents of the seed file.
#[derive(Debug, Default, Deserialize)]
pub struct Seed {
    #[serde(default)]
    pub profile: Vec<SeedProfile>,
}

/// Consumes the seed file and returns what it contained.
pub fn take(dir: &Path) -> Seed {
    let path = dir.join(SEED_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Seed::default();
    };
    let _ = std::fs::remove_file(&path);
    toml::from_str(&text).unwrap_or_default()
}
