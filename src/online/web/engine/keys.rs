//! The services that are known, the person's keys of them, and what is asked with each.

use std::fmt;
use std::sync::Arc;

use super::own::Own;

/// The secret that holds the keys, one per line.
pub const KEY: &str = "aureo-search";
/// A key is longer than its beginning.
const SHORTEST: usize = 13;
/// The name under which both free ones are one.
pub const FREE: &str = "free";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    Keenable,
    TinyFish,
    Tavily,
    Brave,
    /// One the person added.
    Own,
    /// Keenable without a key.
    Open,
    /// The free page of DuckDuckGo.
    Duck,
}

impl Service {
    /// Those with a key, and how it begins. In the order they are asked unless the person changes
    /// it: the fastest and most generous first.
    pub const KEYED: [(Self, &str); 4] = [
        (Self::Keenable, "keen_"),
        (Self::TinyFish, "sk-tinyfish-"),
        (Self::Tavily, "tvly-"),
        (Self::Brave, "BSA"),
    ];

    /// The service a key belongs to, by how the key begins.
    pub fn of(key: &str) -> Option<Self> {
        let key = key.trim();
        let plain = key.len() >= SHORTEST && key.chars().all(|c| c.is_ascii_graphic());
        let mut known = Self::KEYED.iter();
        known
            .find(|(_, begin)| plain && key.starts_with(begin) && key.len() > begin.len() + 6)
            .map(|(s, _)| *s)
    }

    /// The name it is stored under.
    pub fn id(self) -> &'static str {
        match self {
            Self::Keenable => "keenable",
            Self::TinyFish => "tinyfish",
            Self::Tavily => "tavily",
            Self::Brave => "brave",
            Self::Own => "own",
            Self::Open | Self::Duck => FREE,
        }
    }

    /// The one with a key that is stored under this name.
    pub fn named(id: &str) -> Option<Self> {
        let mut all = Self::KEYED.iter().map(|(s, _)| *s);
        all.find(|s| s.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Keenable | Self::Open => "Keenable",
            Self::TinyFish => "TinyFish",
            Self::Tavily => "Tavily",
            Self::Brave => "Brave Search",
            Self::Own => "Search service",
            Self::Duck => "DuckDuckGo",
        }
    }
}

/// A service with the key it is asked with; empty when it needs none.
#[derive(Clone, PartialEq, Eq)]
pub struct Door {
    pub service: Service,
    pub key: String,
    /// How to ask it, when the person added it.
    pub own: Option<Arc<Own>>,
}

/// Without the key, so it never ends up in a log.
impl fmt::Debug for Door {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Door({})", self.id())
    }
}

impl Door {
    pub fn new(service: Service, key: &str) -> Self {
        Self {
            service,
            key: key.trim().to_string(),
            own: None,
        }
    }

    pub fn own(own: Own, key: &str) -> Self {
        Self {
            own: Some(Arc::new(own)),
            ..Self::new(Service::Own, key)
        }
    }

    pub fn id(&self) -> &str {
        self.own.as_ref().map_or(self.service.id(), |o| &o.id)
    }
}

/// The keys in the stored text, each once and only those of known services.
pub fn listed(stored: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for key in stored.split_whitespace() {
        if Service::of(key).is_some() && !out.iter().any(|k| k == key) {
            out.push(key.to_string());
        }
    }
    out
}

/// The end of a key, enough to tell two apart.
pub fn end_of(key: &str) -> String {
    let from = key.chars().count().saturating_sub(4);
    format!("\u{2026}{}", key.chars().skip(from).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_tells_its_service() {
        let of = |k| Service::of(k).map(Service::name);
        assert_eq!(of(" tvly-dev-0123456789 "), Some("Tavily"));
        assert_eq!(of("BSA0123456789abc"), Some("Brave Search"));
        assert_eq!(of("keen_0123456789"), Some("Keenable"));
        assert_eq!(of("sk-tinyfish-0123456789"), Some("TinyFish"));
        assert_eq!((of("sk-abc0123456789"), of("tvly-")), (None, None));
        assert_eq!(end_of("keen_0123456789"), "\u{2026}6789");
    }

    #[test]
    fn keys_are_listed_once() {
        let stored = "tvly-0123456789\nkeen_0123456789\nnonsense\ntvly-0123456789";
        assert_eq!(listed(stored), ["tvly-0123456789", "keen_0123456789"]);
    }

    #[test]
    fn a_door_does_not_show_its_key() {
        let door = Door::new(Service::Tavily, " tvly-0123456789 ");
        assert_eq!(format!("{door:?}"), "Door(tavily)");
        assert_eq!(door.key, "tvly-0123456789");
    }
}
