//! Plain-text export of every chat (Markdown), for copying out of the app.

use crate::agent::protocol::ask;
use crate::domain::MessageKind;
use crate::learn::words;
use crate::markdown::rich::said::readable;
use crate::storage::repos::{chats, marks, messages};
use crate::storage::{Db, StorageError};

/// All chats of the owner as one Markdown document. Notices are left out.
pub fn markdown(db: &Db, owner: &str) -> Result<String, StorageError> {
    let mut out = String::new();
    for chat in chats::list(db, owner)? {
        out.push_str(&format!("# {}\n\n", chat.title));
        let ticked = marks::of_chat(db, owner, &chat.id)?;
        for m in words::readable(messages::list(db, owner, &chat.id)?, &ticked) {
            let who = match m.kind {
                MessageKind::User => "You",
                MessageKind::Assistant => "Aureo",
                MessageKind::Notice => continue,
            };
            let mut said = ask::plain(&m.content);
            if m.kind == MessageKind::Assistant {
                said = readable(&said);
            }
            out.push_str(&format!("**{who}:**\n\n{said}\n\n"));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::owners;

    #[test]
    fn empty_database_exports_nothing() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        assert_eq!(markdown(&db, "a").expect("export"), "");
    }
}
