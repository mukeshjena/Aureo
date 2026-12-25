//! Desktop implementation.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use directories::ProjectDirs;

use super::traits::{Platform, PlatformError};

const QUALIFIER: &str = "com";
const ORGANISATION: &str = "aureo";
const APPLICATION: &str = "ai";
const SECRETS_ENV_PREFIX: &str = "AUREO_SECRET_";

/// Secrets entered while the app runs, so the system is asked for each only once.
static SESSION_SECRETS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);

/// Overrides the data directory in debug builds, so UI tests never touch real data.
const DATA_DIR_ENV: &str = "AUREO_DATA_DIR";

/// Desktop platform. Secrets are kept by the operating system.
pub struct DesktopPlatform;

impl Platform for DesktopPlatform {
    fn data_dir(&self) -> Result<PathBuf, PlatformError> {
        let dirs = ProjectDirs::from(QUALIFIER, ORGANISATION, APPLICATION)
            .ok_or_else(|| PlatformError::Failed("no home directory".into()))?;
        let dir = std::env::var_os(DATA_DIR_ENV)
            .filter(|_| cfg!(debug_assertions))
            .map_or_else(|| dirs.data_dir().to_path_buf(), PathBuf::from);
        std::fs::create_dir_all(&dir).map_err(|e| PlatformError::Failed(e.to_string()))?;
        Ok(dir)
    }

    fn device_id(&self) -> Option<String> {
        std::env::var("AUREO_DEVICE_ID")
            .ok()
            .filter(|_| cfg!(debug_assertions))
    }

    fn secret_get(&self, name: &str) -> Result<Option<String>, PlatformError> {
        let typed = SESSION_SECRETS
            .lock()
            .ok()
            .and_then(|m| m.get(name).cloned());
        let given = || std::env::var(format!("{SECRETS_ENV_PREFIX}{}", name.to_uppercase())).ok();
        let kept = || vault(name)?.get_password().ok();
        Ok(typed.or_else(given).or_else(kept))
    }

    fn secret_set(&self, name: &str, value: &str) -> Result<(), PlatformError> {
        if let Some(v) = vault(name) {
            v.set_password(value)
                .map_err(|_| PlatformError::SecureStorageUnavailable)?;
        }
        let mut map = SESSION_SECRETS
            .lock()
            .map_err(|_| PlatformError::SecureStorageUnavailable)?;
        map.insert(name.to_string(), value.to_string());
        Ok(())
    }

    fn secret_delete(&self, name: &str) -> Result<(), PlatformError> {
        if let Some(v) = vault(name) {
            match v.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => {}
                Err(_) => return Err(PlatformError::SecureStorageUnavailable),
            }
        }
        let mut map = SESSION_SECRETS
            .lock()
            .map_err(|_| PlatformError::SecureStorageUnavailable)?;
        map.remove(name);
        Ok(())
    }
}

/// Writes a `data:` picture into the downloads folder and returns where it went.
pub fn save_image(data_url: &str) -> Option<PathBuf> {
    use base64::Engine;
    let (kind, data) = data_url
        .strip_prefix("data:image/")?
        .split_once(";base64,")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    let end = if kind == "png" { "png" } else { "jpg" };
    let dirs = directories::UserDirs::new()?;
    let dir = dirs.download_dir().unwrap_or(dirs.home_dir());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |t| t.as_millis());
    let path = dir.join(format!("aureo-{now}.{end}"));
    std::fs::write(&path, bytes).ok()?;
    Some(path)
}

/// Where the system keeps this secret: the Windows Credential Manager, or the keychain. A copy
/// with its own data folder, and unit tests, keep theirs in memory only.
fn vault(name: &str) -> Option<keyring::Entry> {
    if cfg!(test) || (cfg!(debug_assertions) && std::env::var_os(DATA_DIR_ENV).is_some()) {
        return None;
    }
    keyring::Entry::new(APPLICATION, name).ok()
}
