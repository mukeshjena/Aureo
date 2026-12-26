//! What the app remembers about the person: learned quietly from chats, coding and Pilot, kept
//! short and correct, and told to the models as information.

pub mod busy;
mod change;
mod look;
mod told;
mod words;

use std::sync::LazyLock;

use tokio::sync::broadcast;

pub use look::{look, Heard, Said};
pub use told::{about_person, at_once, block, facts_for, project, set_project, Done};

use crate::domain::{Message, MessageKind};
use crate::online::{content, ran};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{Entry, Kind, Place};
use crate::storage::repos::memory::{self, Change, Origin, Tally};

/// The facts changed because of a conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct News {
    pub origin: Origin,
    pub place: String,
    /// The reply it belongs to.
    pub reply: String,
    pub tally: Tally,
}

static NEWS: LazyLock<broadcast::Sender<News>> = LazyLock::new(|| broadcast::channel(32).0);

/// The name of all requests to Pilot together.
pub const PILOT: &str = "pilot";

/// The name of a coding conversation.
pub fn place_of(at: &Place) -> String {
    format!("code:{}", at.key())
}

/// Changes to the facts from now on, for the screen.
pub fn news() -> broadcast::Receiver<News> {
    NEWS.subscribe()
}

/// Lets the screen know. Nobody listening is fine.
pub fn tell(news: News) {
    if news.tally.any() {
        let _ = NEWS.send(news);
    }
}

/// The text of a fact as it may be stored when the person chooses it themselves; nothing for
/// secrets. A long text is cut.
pub fn own(text: &str) -> Option<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    change::sound(told::short(&text), &text)
}

/// Longest fact, for the box it is written in.
pub const LONGEST: usize = change::LONGEST;

impl Heard {
    /// A chat after the reply that ends `path`.
    pub fn chat(chat: &str, path: &[Message], model: Option<String>) -> Self {
        let said = path
            .iter()
            .filter(|m| m.kind != MessageKind::Notice)
            .map(|m| Said {
                at: m.created_at,
                person: m.kind == MessageKind::User,
                text: content::plain(&ran::without(&m.content)),
            })
            .collect();
        Self {
            origin: Origin::Chat,
            place: chat.to_string(),
            reply: path.last().map(|m| m.id.clone()).unwrap_or_default(),
            model,
            said,
        }
    }

    /// A coding conversation after a request.
    pub fn code(at: &Place, entries: &[Entry], model: Option<String>) -> Self {
        let said = entries
            .iter()
            .filter(|e| e.kind == Kind::User)
            .map(|e| Said {
                at: e.at,
                person: true,
                text: content::plain(&e.content),
            })
            .collect();
        Self {
            origin: Origin::Code,
            place: place_of(at),
            reply: at.key(),
            model,
            said,
        }
    }

    /// The requests to Pilot, oldest first.
    pub fn pilot(requests: Vec<(i64, String)>, model: Option<String>) -> Self {
        let said = requests
            .into_iter()
            .map(|(at, text)| Said {
                at,
                person: true,
                text,
            })
            .collect();
        Self {
            origin: Origin::Pilot,
            place: PILOT.into(),
            reply: String::new(),
            model,
            said,
        }
    }
}

/// Stores the facts that came with the summary of a chat. Only for chats the quiet looks did not
/// reach, as those facts would come a second time in other words.
pub fn keep(ctx: &Ctx, chat: &str, facts: &[String]) {
    let (db, owner) = (&ctx.db, &ctx.owner_id);
    if !ctx.memory_enabled() || memory::looked(db, owner, chat).unwrap_or(1) > 0 {
        return;
    }
    let changes: Vec<Change> = facts
        .iter()
        .filter_map(|f| change::sound(f, ""))
        .map(Change::Add)
        .collect();
    let _ = memory::apply(db, owner, &changes, Origin::Chat, now_secs());
}

#[cfg(test)]
pub fn test_ctx() -> Ctx {
    use std::sync::Arc;
    let db = crate::storage::Db::open_in_memory().expect("db");
    crate::storage::repos::owners::create(&db, "o", "h", 1).expect("owner");
    Ctx {
        cfg: Arc::new(crate::config::AppConfig::load().expect("config")),
        presets: Arc::new(crate::config::PresetCatalog::load(None).expect("presets")),
        db,
        owner_id: "o".into(),
        platform: Arc::from(crate::platform::current()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summary_adds_facts_only_where_no_look_was() {
        let ctx = test_ctx();
        let facts = ["Likes Rust".to_string(), "The OTP is 4821".to_string()];
        keep(&ctx, "c", &facts);
        let kept = memory::list(&ctx.db, &ctx.owner_id).expect("list");
        assert_eq!(kept.len(), 1);
        memory::clear(&ctx.db, &ctx.owner_id).expect("clear");
        memory::set_looked(&ctx.db, &ctx.owner_id, "c", 9).expect("mark");
        keep(&ctx, "c", &facts);
        assert!(memory::list(&ctx.db, &ctx.owner_id)
            .expect("none")
            .is_empty());
    }

    #[test]
    fn a_coding_conversation_is_heard_by_its_requests() {
        let entry = |kind, content: &str| Entry {
            id: 1,
            kind,
            content: content.into(),
            meta: String::new(),
            compacted: false,
            at: 7,
        };
        let all = [
            entry(Kind::User, "I prefer tabs"),
            entry(Kind::Result, "file text"),
            entry(Kind::Assistant, "Done."),
        ];
        let heard = Heard::code(&Place::new("p", 0), &all, None);
        assert_eq!(heard.said.len(), 1);
        assert_eq!(heard.place, "code:p");
    }

    #[test]
    fn a_fact_written_by_hand_may_be_private_but_no_secret() {
        assert!(own("I am diabetic").is_some());
        assert_eq!(own("My password is abc"), None);
    }
}
