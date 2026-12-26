//! Embedded configuration: app defaults, provider presets and UI strings.

pub mod loader;
pub mod presets;
mod words;

pub use loader::{AppConfig, ConfigError, Thinking};
pub use presets::{Preset, PresetCatalog};
pub use words::{
    care_strings, code_strings, pilot_strings, strings, terminal_strings, work_strings,
};
