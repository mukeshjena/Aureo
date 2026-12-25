//! Pure logic behind the provider and models manager: grouping profiles into providers,
//! merging a fetched model list with saved profiles, filtering, capping and probe status.

use std::collections::HashMap;

use crate::domain::Profile;
use crate::providers::client::ClientError;
use crate::providers::errors::ErrorClass;
use crate::providers::models::ModelInfo;

/// Profiles belong to the same provider when preset, base url and key hint match.
pub type GroupKey = (String, String, Option<String>);

/// Rows shown before "Show more" when the list is not being searched.
pub const PAGE_ROWS: usize = 60;
/// Most rows rendered for one search, so a broad query stays fast.
pub const SEARCH_ROWS: usize = 200;
/// Most models created by one "Enable all" press.
pub const ENABLE_CAP: usize = 50;
/// Models probed at the same time by "Test enabled".
pub const PROBE_BATCH: usize = 3;

/// Key that identifies the provider a profile belongs to.
pub fn group_key(p: &Profile) -> GroupKey {
    (p.preset_id.clone(), p.base_url.clone(), p.key_hint.clone())
}

/// One provider connection with all its saved models, in chain order.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderGroup {
    pub key: GroupKey,
    pub members: Vec<Profile>,
}

impl ProviderGroup {
    /// Models switched on.
    pub fn enabled_count(&self) -> usize {
        self.members.iter().filter(|p| p.enabled).count()
    }
}

/// Groups profiles by provider, ordered by first appearance.
pub fn group_profiles(list: &[Profile]) -> Vec<ProviderGroup> {
    let mut groups: Vec<ProviderGroup> = Vec::new();
    for p in list {
        let key = group_key(p);
        match groups.iter_mut().find(|g| g.key == key) {
            Some(g) => g.members.push(p.clone()),
            None => groups.push(ProviderGroup {
                key,
                members: vec![p.clone()],
            }),
        }
    }
    groups
}

/// Host part of a url, for naming providers that have no preset name.
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_string()
}

/// Display name: the preset name, or the host for custom endpoints.
pub fn group_title(preset_name: Option<&str>, preset_id: &str, base_url: &str) -> String {
    match preset_name {
        Some(n) if preset_id != "custom" && !n.trim().is_empty() => n.to_string(),
        _ => host_of(base_url),
    }
}

/// One line of the models list.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelRow {
    pub id: String,
    /// Saved profile for this model, if any.
    pub profile_id: Option<String>,
    pub enabled: bool,
}

/// Saved models first (chain order, even when the provider no longer lists them), then
/// the rest of the fetched list in its own order. Duplicates collapse into one row.
pub fn merge_rows(members: &[Profile], fetched: &[ModelInfo]) -> Vec<ModelRow> {
    let mut rows: Vec<ModelRow> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for p in members {
        match at.get(&p.model_id) {
            Some(&i) => {
                if p.enabled && !rows[i].enabled {
                    rows[i].enabled = true;
                    rows[i].profile_id = Some(p.id.clone());
                }
            }
            None => {
                at.insert(p.model_id.clone(), rows.len());
                rows.push(ModelRow {
                    id: p.model_id.clone(),
                    profile_id: Some(p.id.clone()),
                    enabled: p.enabled,
                });
            }
        }
    }
    for m in fetched {
        if !at.contains_key(&m.id) {
            at.insert(m.id.clone(), rows.len());
            rows.push(ModelRow {
                id: m.id.clone(),
                profile_id: None,
                enabled: false,
            });
        }
    }
    rows
}

/// Rows whose id contains the query, ignoring case. An empty query keeps everything.
pub fn filter_rows<'a>(rows: &'a [ModelRow], query: &str) -> Vec<&'a ModelRow> {
    let q = query.trim().to_lowercase();
    rows.iter()
        .filter(|r| q.is_empty() || r.id.to_lowercase().contains(&q))
        .collect()
}

/// Limits how many rows are drawn. Returns the rows and whether more remain.
/// `pages` counts how many times "Show more" was pressed (not used while searching).
pub fn cap_rows<T>(mut rows: Vec<T>, searching: bool, pages: usize) -> (Vec<T>, bool) {
    let limit = if searching {
        SEARCH_ROWS
    } else {
        PAGE_ROWS * (pages + 1)
    };
    let more = rows.len() > limit;
    rows.truncate(limit);
    (rows, more)
}

/// Result of probing one model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeStatus {
    Untested,
    Testing,
    /// Milliseconds to first output.
    Working(u128),
    Failed(ErrorClass),
}

impl ProbeStatus {
    /// Converts a probe outcome into a status.
    pub fn from_result(r: &Result<u128, ClientError>) -> Self {
        match r {
            Ok(ms) => Self::Working(*ms),
            Err(e) => Self::Failed(e.class()),
        }
    }
}

/// Formats milliseconds as seconds with one decimal, e.g. `1.2 s`.
pub fn seconds_text(ms: u128) -> String {
    format!("{}.{} s", ms / 1000, (ms % 1000) / 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prof(id: &str, preset: &str, url: &str, hint: &str, model: &str, on: bool) -> Profile {
        Profile {
            id: id.into(),
            name: model.into(),
            preset_id: preset.into(),
            base_url: url.into(),
            model_id: model.into(),
            effort: None,
            secret_name: format!("profile-{id}"),
            key_hint: Some(hint.into()),
            position: 0,
            exhausted_until: None,
            enabled: on,
        }
    }

    fn info(id: &str) -> ModelInfo {
        ModelInfo {
            id: id.into(),
            context_window: None,
            price_in: None,
            price_out: None,
            efforts: None,
        }
    }

    #[test]
    fn groups_by_provider_in_first_seen_order() {
        let list = vec![
            prof("1", "openai", "u", "aaaa", "a", true),
            prof("2", "gemini", "g", "bbbb", "b", true),
            prof("3", "openai", "u", "aaaa", "c", false),
            prof("4", "openai", "u", "cccc", "d", true),
        ];
        let g = group_profiles(&list);
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].members.len(), 2);
        assert_eq!(g[0].enabled_count(), 1);
        assert_eq!(g[1].key.0, "gemini");
        assert_eq!(g[2].members[0].id, "4");
    }

    #[test]
    fn titles_use_preset_or_host() {
        assert_eq!(group_title(Some("OpenAI"), "openai", "https://x"), "OpenAI");
        assert_eq!(
            group_title(Some("Custom"), "custom", "https://api.foo.io/v1"),
            "api.foo.io"
        );
        assert_eq!(group_title(None, "gone", "http://h:8080/v1"), "h:8080");
    }

    #[test]
    fn merge_keeps_saved_models_missing_from_the_list() {
        let members = vec![
            prof("1", "p", "u", "k", "old-model", true),
            prof("2", "p", "u", "k", "m1", false),
        ];
        let rows = merge_rows(&members, &[info("m1"), info("m2")]);
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["old-model", "m1", "m2"]);
        assert!(rows[0].enabled && rows[0].profile_id.is_some());
        assert!(!rows[1].enabled && rows[1].profile_id.is_some());
        assert!(rows[2].profile_id.is_none());
    }

    #[test]
    fn merge_collapses_duplicates_preferring_enabled() {
        let members = vec![
            prof("1", "p", "u", "k", "m", false),
            prof("2", "p", "u", "k", "m", true),
        ];
        let rows = merge_rows(&members, &[info("m")]);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].enabled);
        assert_eq!(rows[0].profile_id.as_deref(), Some("2"));
    }

    #[test]
    fn filter_is_case_insensitive_substring() {
        let rows = merge_rows(&[], &[info("GPT-4o"), info("claude"), info("gpt-5")]);
        assert_eq!(filter_rows(&rows, " gpt").len(), 2);
        assert_eq!(filter_rows(&rows, "").len(), 3);
        assert!(filter_rows(&rows, "zzz").is_empty());
    }

    #[test]
    fn cap_pages_and_search_limit() {
        let many: Vec<u32> = (0..500).collect();
        let (v, more) = cap_rows(many.clone(), false, 0);
        assert_eq!((v.len(), more), (PAGE_ROWS, true));
        let (v, _) = cap_rows(many.clone(), false, 1);
        assert_eq!(v.len(), PAGE_ROWS * 2);
        let (v, more) = cap_rows(many, true, 0);
        assert_eq!((v.len(), more), (SEARCH_ROWS, true));
        let (v, more) = cap_rows(vec![1, 2], false, 0);
        assert_eq!((v.len(), more), (2, false));
    }

    #[test]
    fn status_from_probe_result() {
        assert_eq!(
            ProbeStatus::from_result(&Ok(1200)),
            ProbeStatus::Working(1200)
        );
        assert_eq!(
            ProbeStatus::from_result(&Err(ClientError::Timeout)),
            ProbeStatus::Failed(ErrorClass::Server)
        );
        assert_eq!(seconds_text(1234), "1.2 s");
    }
}
