//! Words typed but not sent, and what is attached to them, kept per conversation while the app
//! runs, so changing the screen never loses them.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use super::nav::Tool;

/// The most photos one message carries.
pub const MAX_PHOTOS: usize = 10;
/// The most files.
pub const MAX_FILES: usize = 10;

/// What waits next to the words.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Things {
    /// Files as (name, their words).
    pub files: Vec<(String, String)>,
    /// Photos as `data:` addresses.
    pub photos: Vec<String>,
    pub tool: Tool,
}

impl Things {
    /// Nothing is attached; a picked tool alone is not worth keeping a message box for.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.photos.is_empty()
    }
}

static DRAFTS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);
static THINGS: LazyLock<Mutex<HashMap<String, Things>>> = LazyLock::new(Mutex::default);

pub fn get(place: &str) -> String {
    let all = DRAFTS.lock().unwrap_or_else(PoisonError::into_inner);
    all.get(place).cloned().unwrap_or_default()
}

pub fn set(place: &str, words: &str) {
    let mut all = DRAFTS.lock().unwrap_or_else(PoisonError::into_inner);
    if words.is_empty() {
        all.remove(place);
    } else {
        all.insert(place.to_string(), words.to_string());
    }
}

pub fn things(place: &str) -> Things {
    let all = THINGS.lock().unwrap_or_else(PoisonError::into_inner);
    all.get(place).cloned().unwrap_or_default()
}

pub fn set_things(place: &str, things: Things) {
    let mut all = THINGS.lock().unwrap_or_else(PoisonError::into_inner);
    if things == Things::default() {
        all.remove(place);
    } else {
        all.insert(place.to_string(), things);
    }
}

/// What other apps give has a message box of its own, so a new chat's own draft stays as it is.
/// They are counted, so the box on the screen notices when the next one arrives.
fn box_of(number: u32) -> String {
    format!("brought-{number}")
}

/// The words as they arrived, to tell whether the person has changed them.
fn as_given(number: u32) -> String {
    format!("brought-{number} as given")
}

/// Whether this message box holds something from another app.
pub fn is_brought(place: &str) -> bool {
    place.starts_with("brought-")
}

fn waits(place: &str) -> bool {
    !get(place).trim().is_empty() || !things(place).is_empty()
}

/// The message box that belongs to a chat; `brought` is the newest number given by [`bring`].
pub fn place(chat: Option<&str>, brought: u32) -> String {
    match chat {
        Some(id) => id.to_string(),
        None if brought > 0 && waits(&box_of(brought)) => box_of(brought),
        None => "new".to_string(),
    }
}

/// Puts what another app gave into a message box of its own and returns its number. What came
/// before and was not sent makes room, unless the person has written something to it.
pub fn bring(last: u32, words: &str, mut things_now: Things) -> u32 {
    let (old, next) = (box_of(last), last + 1);
    let written = get(&old);
    let mut words = words.to_string();
    if !written.trim().is_empty() && written != get(&as_given(last)) {
        words = format!("{}\n\n{words}", written.trim_end());
        let before = things(&old);
        things_now.files.splice(0..0, before.files);
        let new = std::mem::replace(&mut things_now.photos, before.photos);
        things_now.photos.extend(new);
        things_now.photos.truncate(MAX_PHOTOS);
    }
    drop_brought(last);
    set(&box_of(next), &words);
    set(&as_given(next), &words);
    set_things(&box_of(next), things_now);
    next
}

/// Forgets what another app gave.
pub fn drop_brought(number: u32) {
    set(&box_of(number), "");
    set(&as_given(number), "");
    set_things(&box_of(number), Things::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_keeps_its_own_words() {
        set("draft-a", "one");
        set("draft-b", "two");
        assert_eq!(
            (get("draft-a"), get("draft-b")),
            ("one".into(), "two".into())
        );
        set("draft-a", "");
        assert_eq!(get("draft-a"), "");
    }

    fn photo(name: &str) -> Things {
        Things {
            photos: vec![name.into()],
            ..Things::default()
        }
    }

    // One test, because the numbers are shared by the whole program.
    #[test]
    fn what_is_brought_never_touches_a_draft() {
        set("new", "half a thought");
        set("chat-1", "an answer");
        set_things("chat-1", photo("p"));

        let a = bring(0, "> quoted\n\n", Things::default());
        assert_eq!(place(None, a), "brought-1");
        assert_eq!(place(Some("chat-1"), a), "chat-1");
        assert_eq!(get(&place(None, a)), "> quoted\n\n");
        assert_eq!(
            (get("new"), get("chat-1")),
            ("half a thought".into(), "an answer".into())
        );
        assert_eq!(things("chat-1"), photo("p"));

        // Not touched, so the next one takes its place.
        let b = bring(a, "second", photo("x"));
        assert_eq!(
            (get("brought-1"), get(&place(None, b))),
            (String::new(), "second".into())
        );

        // Written to, so it stays, with what was attached.
        set(&place(None, b), "second, and why?");
        let c = bring(b, "third", photo("y"));
        assert_eq!(get(&place(None, c)), "second, and why?\n\nthird");
        assert_eq!(things(&place(None, c)).photos, ["x", "y"]);

        // Sent or discarded: the new chat has its own draft again.
        drop_brought(c);
        assert_eq!(place(None, c), "new");
        assert_eq!(get(&place(None, c)), "half a thought");
        assert!(is_brought("brought-3") && !is_brought("new"));
        set("new", "");
        set("chat-1", "");
        set_things("chat-1", Things::default());
    }
}
