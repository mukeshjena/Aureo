//! Context created once at launch.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use thiserror::Error;

use crate::config::{AppConfig, ConfigError, PresetCatalog};
use crate::identity::{self, IdentityError};
use crate::platform::{self, PlatformError};
use crate::storage::{Db, StorageError};

const USER_PRESETS_FILE: &str = "providers.user.toml";

/// Launch failures.
#[derive(Debug, Error)]
pub enum BootError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Identity(#[from] IdentityError),
}

/// Shared services and identity.
#[derive(Clone)]
pub struct Ctx {
    pub cfg: Arc<AppConfig>,
    pub presets: Arc<PresetCatalog>,
    pub db: Db,
    pub owner_id: String,
    pub platform: Arc<dyn platform::Platform>,
}

impl Ctx {
    /// Builds the context: config, platform, database, owner.
    pub fn boot() -> Result<Self, BootError> {
        let cfg = AppConfig::load()?;
        let platform: Arc<dyn platform::Platform> = Arc::from(platform::current());
        let dir = platform.data_dir()?;
        let user = std::fs::read_to_string(dir.join(USER_PRESETS_FILE)).ok();
        let presets = PresetCatalog::load(user.as_deref())?;
        let db = Db::open(&dir.join(&cfg.app.db_file))?;
        let id = identity::resolve(
            &db,
            platform.device_id().as_deref(),
            &cfg.app.owner_salt,
            now_secs(),
        )?;
        #[cfg(debug_assertions)]
        let seed = super::seed::take(&dir);
        let ctx = Self {
            cfg: Arc::new(cfg),
            presets: Arc::new(presets),
            db,
            owner_id: id.owner_id,
            platform,
        };
        ctx.ensure_own_models();
        #[cfg(debug_assertions)]
        ctx.apply_seed_profiles(&seed);
        Ok(ctx)
    }
}

/// Seconds since the Unix epoch.
pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl PartialEq for Ctx {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cfg, &other.cfg) && self.owner_id == other.owner_id
    }
}
