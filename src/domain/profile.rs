//! Provider profile. The API key itself is never part of this type.

/// A provider connection plus model choice.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub preset_id: String,
    pub base_url: String,
    pub model_id: String,
    pub effort: Option<String>,
    /// Name under which the key is held in secure storage.
    pub secret_name: String,
    /// Last four characters of the saved key, for display only.
    pub key_hint: Option<String>,
    /// Position in the fallback chain (0 is tried first after the chat's own profile).
    pub position: i64,
    /// Unix time until which the profile counts as exhausted.
    pub exhausted_until: Option<i64>,
    /// Switched-off models stay saved but are hidden from the picker and the chain.
    pub enabled: bool,
}

impl Profile {
    /// What the model is called in lists and notes.
    pub fn called(&self) -> &str {
        if self.model_id.is_empty() {
            &self.name
        } else {
            &self.model_id
        }
    }
}

/// Last four characters of a key, for "key saved ...abcd" display.
pub fn key_hint(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    chars[chars.len().saturating_sub(4)..].iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_is_last_four() {
        assert_eq!(key_hint("sk-abcdef1234"), "1234");
        assert_eq!(key_hint("ab"), "ab");
    }
}
