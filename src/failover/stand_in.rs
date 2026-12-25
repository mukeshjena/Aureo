//! The model that answers in place of the picked one, and for how long.

use std::time::{Duration, Instant};

use crate::providers::errors::ErrorClass;
use crate::state::stream::Switch;

/// After trouble that passes the picked model is asked again this much later.
const REST: Duration = Duration::from_secs(75);

#[derive(Debug, Clone)]
pub struct StandIn {
    /// The model it stands in for, as it was picked.
    instead_of: Option<String>,
    pub id: String,
    /// `None` when the trouble does not pass by itself.
    until: Option<Instant>,
}

impl StandIn {
    pub fn new(instead_of: Option<String>, switch: &Switch) -> Self {
        let passes = matches!(switch.class, ErrorClass::RateLimit | ErrorClass::Server);
        Self {
            instead_of,
            id: switch.to.id.clone(),
            until: passes.then(|| Instant::now() + REST),
        }
    }

    /// Whether it still answers: the same model is picked, and that one still rests.
    pub fn stands(&self, picked: &Option<String>) -> bool {
        self.instead_of == *picked && self.until.is_none_or(|u| Instant::now() < u)
    }
}
