//! Provider presets loaded from `providers.toml` plus an optional user file.

use serde::Deserialize;

use super::loader::ConfigError;

const EMBEDDED: &str = include_str!("../../providers.toml");

/// Which wire protocol an adapter speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdapterKind {
    /// `POST {base}/chat/completions` with Bearer auth.
    OpenaiCompatible,
    /// Anthropic Messages API.
    Anthropic,
}

/// One provider preset. All provider-specific facts live here, never in code.
#[allow(dead_code)] // `auth` and `balance_path` are used by the balance feature
#[derive(Debug, Clone, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub adapter: AdapterKind,
    pub base_url: String,
    pub auth: String,
    pub models_path: String,
    /// A company's service, which answers soon. Silence from it means the request was lost.
    #[serde(default)]
    pub hosted: bool,
    #[serde(default)]
    pub send_stream_usage: bool,
    #[serde(default)]
    pub effort_param: Option<String>,
    /// Levels of a server whose models all take the same; else each model has its own.
    #[serde(default)]
    pub effort_levels: Vec<String>,
    /// Steps this service makes for models that only know thinking on and off.
    #[serde(default)]
    pub effort_steps: Vec<String>,
    /// Thinking-token budget per effort level (Anthropic style).
    #[serde(default)]
    pub effort_budgets: std::collections::HashMap<String, u32>,
    /// Level used until the person picks one.
    #[serde(default)]
    pub default_effort: Option<String>,
    #[serde(default)]
    pub reasoning_fields: Vec<String>,
    #[serde(default)]
    pub quota_statuses: Vec<u16>,
    #[serde(default)]
    pub quota_body_patterns: Vec<String>,
    #[serde(default)]
    pub rate_limit_statuses: Vec<u16>,
    #[serde(default)]
    pub auth_statuses: Vec<u16>,
    #[serde(default)]
    pub server_statuses: Vec<u16>,
    #[serde(default)]
    pub balance_path: Option<String>,
    /// Longest reply asked for, where the service wants a number.
    #[serde(default)]
    pub max_tokens: u32,
    /// Context size of this provider's models, when larger or smaller than the app default.
    #[serde(default)]
    pub context_window: Option<u32>,
}

#[derive(Deserialize)]
struct PresetFile {
    #[serde(default)]
    preset: Vec<Preset>,
}

/// All known presets; user presets override built-ins with the same id.
#[derive(Debug, Clone)]
pub struct PresetCatalog {
    presets: Vec<Preset>,
}

impl PresetCatalog {
    /// Loads built-in presets, then merges `user_toml` when given.
    pub fn load(user_toml: Option<&str>) -> Result<Self, ConfigError> {
        let mut presets = toml::from_str::<PresetFile>(EMBEDDED)?.preset;
        if let Some(text) = user_toml {
            for extra in toml::from_str::<PresetFile>(text)?.preset {
                presets.retain(|p| p.id != extra.id);
                presets.push(extra);
            }
        }
        Ok(Self { presets })
    }

    /// Every preset, in display order.
    pub fn all(&self) -> &[Preset] {
        &self.presets
    }

    /// Looks a preset up by id.
    pub fn get(&self, id: &str) -> Option<&Preset> {
        self.presets.iter().find(|p| p.id == id)
    }
}

/// A server of one's own as it can stand in the user's file, with thinking levels of its own.
#[cfg(test)]
pub const OWN_SERVER: &str = r#"
[[preset]]
id = "own_server"
name = "My server"
adapter = "openai_compatible"
base_url = "https://llm.example.com/v1"
auth = "bearer"
models_path = "/models"
effort_param = "template.thinking"
effort_levels = ["off", "low", "medium", "high"]
effort_budgets = { low = 400, medium = 1500, high = 8000 }
default_effort = "medium"
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_all_required_presets() {
        let cat = PresetCatalog::load(None).expect("parse");
        for id in [
            "openai",
            "gemini",
            "anthropic",
            "deepseek",
            "openrouter",
            "zai",
            "custom",
            "xai",
            "groq",
            "mistral",
            "moonshot",
            "ollama",
        ] {
            assert!(cat.get(id).is_some(), "missing preset {id}");
        }
        for (i, p) in cat.all().iter().enumerate() {
            let own = p.id == "custom";
            assert!(own || p.base_url.starts_with("https://"), "{}", p.id);
            assert!(cat.all()[..i].iter().all(|o| o.id != p.id), "{}", p.id);
        }
        assert!(cat.all().len() > 25);
    }

    #[test]
    fn user_preset_overrides_builtin() {
        let user = "[[preset]]\nid=\"openai\"\nname=\"Mine\"\nadapter=\"openai_compatible\"\nbase_url=\"http://x\"\nauth=\"bearer\"\nmodels_path=\"/m\"\n";
        let cat = PresetCatalog::load(Some(user)).expect("parse");
        assert_eq!(cat.get("openai").map(|p| p.name.as_str()), Some("Mine"));
    }
}
