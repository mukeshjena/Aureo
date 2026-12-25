//! Loads `aureo.toml` (embedded) and applies environment overrides.

use serde::Deserialize;
use thiserror::Error;

const EMBEDDED: &str = include_str!("../../aureo.toml");
const ENV_PAGE_SIZE: &str = "AUREO_PAGE_SIZE";

/// Errors raised while reading configuration.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// The embedded TOML could not be parsed.
    #[error("invalid configuration: {0}")]
    Parse(#[from] toml::de::Error),
}

/// Application-level constants.
#[allow(dead_code)] // mirrors aureo.toml; some keys are read by features still to land
#[derive(Debug, Clone, Deserialize)]
pub struct AppSection {
    pub name: String,
    pub owner_salt: String,
    pub db_file: String,
    pub attachments_dir: String,
}

/// Size and count limits.
#[allow(dead_code)] // mirrors aureo.toml; some keys are read by features still to land
#[derive(Debug, Clone, Deserialize)]
pub struct Limits {
    pub max_attachment_bytes: u64,
    pub max_attachments: usize,
    pub context_default_tokens: u32,
    pub context_most_tokens: u32,
    pub reply_reserve_tokens: u32,
    pub memory_cap_tokens: u32,
    pub compact_threshold_pct: u32,
    pub keep_recent_messages: usize,
    pub page_size: usize,
    pub exhausted_cooldown_secs: i64,
}

/// How long models think.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Thinking {
    pub levels: Vec<String>,
    pub usual: String,
    pub small: String,
    /// For coding and making files: a whole piece of work, and a small change.
    pub work: String,
    pub work_small: String,
    pub long: String,
    pub most_letters: usize,
    pub kept_letters: usize,
    pub long_request: usize,
    pub list_url: String,
    pub list_days: i64,
    pub refused_days: i64,
}

/// Network timeouts in seconds.
#[derive(Debug, Clone, Deserialize)]
pub struct Timeouts {
    pub connect_secs: u64,
    pub first_token_secs: u64,
    pub stream_idle_secs: u64,
    #[serde(default)]
    pub slow_hosts: Vec<String>,
}

/// Cold-start estimator values.
#[allow(dead_code)] // mirrors aureo.toml; some keys are read by features still to land
#[derive(Debug, Clone, Deserialize)]
pub struct Estimator {
    pub chars_per_token: f64,
    pub default_prompt_tokens_per_sec: f64,
    pub default_gen_tokens_per_sec: f64,
    pub default_expected_output_tokens: u32,
    pub ema_alpha: f64,
}

/// UI behaviour defaults.
#[derive(Debug, Clone, Deserialize)]
pub struct UiSection {
    pub update_interval_ms: u64,
    pub show_message_stats: bool,
    pub show_thinking: bool,
}

/// Android build targets.
#[allow(dead_code)] // mirrors aureo.toml; some keys are read by features still to land
#[derive(Debug, Clone, Deserialize)]
pub struct AndroidSection {
    pub min_sdk: u32,
    pub target_sdk: u32,
    pub abis: Vec<String>,
}

/// Whole configuration tree.
#[allow(dead_code)] // mirrors aureo.toml; some keys are read by features still to land
#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub app: AppSection,
    pub limits: Limits,
    pub thinking: Thinking,
    pub timeouts: Timeouts,
    pub estimator: Estimator,
    pub ui: UiSection,
    pub android: AndroidSection,
}

impl AppConfig {
    /// Parses the embedded defaults and applies environment overrides.
    pub fn load() -> Result<Self, ConfigError> {
        let mut cfg: AppConfig = toml::from_str(EMBEDDED)?;
        if let Some(n) = std::env::var(ENV_PAGE_SIZE)
            .ok()
            .and_then(|v| v.parse().ok())
        {
            cfg.limits.page_size = n;
        }
        Ok(cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_config_parses() {
        let cfg = AppConfig::load().expect("embedded config must parse");
        assert_eq!(cfg.app.name, "Aureo");
        assert!(cfg.limits.compact_threshold_pct <= 100);
    }
}
