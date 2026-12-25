//! Chats that were begun from elsewhere in the app, by voice, and still wait for their first
//! answer. The chat page asks for it once it shows the chat. Kept only in memory: other apps
//! can open a page of this one, but they can never have something sent.

use std::sync::{Mutex, PoisonError};

static WAITING: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn add(chat: &str) {
    let mut all = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    all.push(chat.to_string());
}

/// Whether this chat waits for an answer; `true` only once.
pub fn take(chat: &str) -> bool {
    let mut all = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    let before = all.len();
    all.retain(|c| c != chat);
    all.len() < before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_is_answered_once() {
        add("errand-1");
        assert!(!take("errand-2"));
        assert!(take("errand-1"));
        assert!(!take("errand-1"));
    }
}
