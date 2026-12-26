//! The page a notification belongs to, carried through Android as a short text.

use std::fmt;

use super::nav::Page;

/// Where tapping a notification leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Chat(String),
    /// A coding project, and the conversation in it. Older notices name the project alone.
    Code(String, Option<i64>),
    Terminal,
    /// Doing things on the phone.
    Pilot,
    /// Any other page, by its name in [`PAGES`].
    Page(&'static str, Page),
}

/// The pages that can be asked for by name.
pub const PAGES: [(&str, Page); 16] = [
    ("chats", Page::Chat),
    ("code", Page::Code),
    ("projects", Page::Projects),
    ("changes", Page::Source),
    ("tools", Page::Market),
    ("routines", Page::Routines),
    ("permissions", Page::Permissions),
    ("settings", Page::Settings),
    ("memory", Page::Memory),
    ("usage", Page::Usage),
    ("models", Page::Providers),
    ("connections", Page::Connections),
    ("appearance", Page::Appearance),
    ("search", Page::Search),
    ("websearch", Page::WebSearch),
    ("review", Page::Review),
];

/// The page of this name, also for the ones that have a target of their own.
pub fn page(name: &str) -> Option<Target> {
    let name = name.trim().to_lowercase();
    match name.as_str() {
        "pilot" | "terminal" => Target::parse(&name),
        _ => {
            let found = PAGES.iter().find(|p| p.0 == name)?;
            Some(Target::Page(found.0, found.1))
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Chat(id) => write!(f, "chat:{id}"),
            Self::Code(id, None) => write!(f, "code:{id}"),
            Self::Code(id, Some(session)) => write!(f, "code:{id}#{session}"),
            Self::Terminal => f.write_str("terminal"),
            Self::Pilot => f.write_str("pilot"),
            Self::Page(name, _) => write!(f, "page:{name}"),
        }
    }
}

impl Target {
    /// Reads the text back; `None` for anything this version does not know.
    pub fn parse(text: &str) -> Option<Self> {
        match text.split_once(':') {
            Some((_, "")) => None,
            Some(("page", name)) => page(name).filter(|t| matches!(t, Self::Page(..))),
            Some(("chat", id)) => Some(Self::Chat(id.to_string())),
            Some(("code", id)) => match id.split_once('#') {
                None => Some(Self::Code(id.to_string(), None)),
                Some((id, n)) if !id.is_empty() => Some(Self::Code(id.to_string(), n.parse().ok())),
                Some(_) => None,
            },
            None if text == "terminal" => Some(Self::Terminal),
            None if text == "pilot" => Some(Self::Pilot),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_survives_the_way_through_android() {
        for t in [
            Target::Chat("a-1".into()),
            Target::Code("b".into(), None),
            Target::Code("b".into(), Some(3)),
            Target::Terminal,
            Target::Pilot,
            Target::Page("memory", Page::Memory),
        ] {
            assert_eq!(Target::parse(&t.to_string()), Some(t));
        }
        for bad in ["", "chat:", "chat", "more", "x:1", "code:#2", "page:x"] {
            assert_eq!(Target::parse(bad), None, "{bad}");
        }
        assert_eq!(page("Terminal"), Some(Target::Terminal));
    }
}
