//! Ordered fallback chain with per-profile cooldown flags.

use std::collections::HashSet;

use crate::providers::errors::ErrorClass;

/// Which error classes trigger an automatic switch.
#[derive(Debug, Clone, Copy)]
pub struct Triggers {
    pub quota: bool,
    pub rate_limit: bool,
    pub server: bool,
    pub auth: bool,
    /// The request does not fit this model.
    pub large: bool,
    /// Carry on by itself when a reply is cut off by the connection or the length limit.
    pub resume: bool,
    /// Seconds a full model is waited for while another one could answer.
    pub longest_wait: u64,
    /// Times a full model is waited for in one reply.
    pub waits: usize,
    /// Times it starts over after a pause when every model is busy.
    pub patience: usize,
    /// Thoughts that go on and on are ended, unless the person picked a high level.
    pub thoughts: bool,
    /// Nobody waits for the answer, so it counts as no use of the model for others.
    pub background: bool,
}

impl Default for Triggers {
    fn default() -> Self {
        Self {
            quota: true,
            rate_limit: true,
            server: true,
            auth: false,
            large: true,
            resume: true,
            longest_wait: 10,
            waits: 1,
            patience: 0,
            thoughts: false,
            background: false,
        }
    }
}

impl Triggers {
    /// For work that takes long: what was begun is not thrown away because every model is busy.
    /// One that is full gives way at once to the next good one; only a round that found none is
    /// followed by a pause.
    pub fn patient(self) -> Self {
        Self {
            longest_wait: 8,
            waits: 1,
            patience: 9,
            ..self
        }
    }

    /// True when `class` should switch to the next profile.
    pub fn switches_on(&self, class: ErrorClass) -> bool {
        match class {
            ErrorClass::Quota => self.quota,
            ErrorClass::RateLimit => self.rate_limit,
            ErrorClass::Server => self.server,
            ErrorClass::Auth => self.auth,
            ErrorClass::TooLarge => self.large,
            ErrorClass::Other => false,
        }
    }
}

/// Builds the attempt order: the chat's profile first, then chain order, each once,
/// skipping profiles currently flagged exhausted.
pub fn attempt_order(selected: &str, chain: &[String], exhausted: &HashSet<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    std::iter::once(selected.to_string())
        .chain(chain.iter().cloned())
        .filter(|id| !exhausted.contains(id) && seen.insert(id.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn selected_first_then_chain_without_duplicates() {
        let order = attempt_order("b", &ids(&["a", "b", "c"]), &HashSet::new());
        assert_eq!(order, ids(&["b", "a", "c"]));
    }

    #[test]
    fn exhausted_profiles_are_skipped() {
        let ex: HashSet<String> = ids(&["a"]).into_iter().collect();
        assert_eq!(attempt_order("a", &ids(&["a", "b"]), &ex), ids(&["b"]));
    }

    #[test]
    fn default_triggers_match_spec() {
        let t = Triggers::default();
        assert!(
            t.switches_on(ErrorClass::Quota)
                && t.switches_on(ErrorClass::RateLimit)
                && t.switches_on(ErrorClass::Server)
                && t.switches_on(ErrorClass::TooLarge)
        );
        assert!(!t.switches_on(ErrorClass::Auth) && !t.switches_on(ErrorClass::Other));
    }
}
