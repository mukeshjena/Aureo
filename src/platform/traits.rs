//! Platform abstraction.

use std::path::PathBuf;

use thiserror::Error;

/// Platform call failures.
#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("platform call failed: {0}")]
    Failed(String),
    #[error("secure storage is unavailable")]
    #[cfg_attr(target_os = "android", allow(dead_code))]
    SecureStorageUnavailable,
}

/// Everything that differs between desktop and Android.
pub trait Platform: Send + Sync {
    /// Persistent, app-private data directory (never a cache directory).
    fn data_dir(&self) -> Result<PathBuf, PlatformError>;
    /// Raw device identifier, when the platform has one. Never stored or logged.
    fn device_id(&self) -> Option<String>;
    /// Marketing/model name of the device, for display only.
    fn device_name(&self) -> Option<String> {
        None
    }
    /// (status bar, navigation bar) heights in CSS pixels; zero when the app is not edge-to-edge.
    fn system_insets(&self) -> (f32, f32) {
        (0.0, 0.0)
    }
    /// Reads a secret by name.
    fn secret_get(&self, name: &str) -> Result<Option<String>, PlatformError>;
    /// Stores a secret by name.
    fn secret_set(&self, name: &str, value: &str) -> Result<(), PlatformError>;
    /// Removes a secret by name.
    fn secret_delete(&self, name: &str) -> Result<(), PlatformError>;
}
