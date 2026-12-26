//! Export of a chat, full backup and restore.

pub mod auto;
pub mod chat_export;
pub mod format;
pub mod paper;
pub mod sealed;

pub use chat_export::ChatFormat;
pub use format::BackupError;

use crate::learn::words::readable;
use crate::storage::extras::backup::{self as import_store, Imported};
use crate::storage::extras::backup_work;
use crate::storage::repos::{chats, marks, memory, messages, settings};
use crate::storage::Db;

/// Default file name of a full backup.
pub const BACKUP_FILE_NAME: &str = "aureo-backup.json";

/// Builds the backup file text for the owner: chats, messages, memory facts, code projects,
/// Pilot history, routines and settings.
/// API keys, profiles and identity are not included.
pub fn create(db: &Db, owner: &str, now: i64) -> Result<String, BackupError> {
    let mut data = format::BackupData {
        chats: chats::list(db, owner)?,
        ..Default::default()
    };
    for chat in &data.chats {
        data.messages.extend(messages::list(db, owner, &chat.id)?);
    }
    data.facts = memory::list(db, owner)?
        .into_iter()
        .map(|f| f.text)
        .collect();
    for key in format::SETTING_KEYS {
        if let Some(value) = settings::get(db, owner, key)? {
            data.settings.push((key.to_string(), value));
        }
    }
    data.work = backup_work::dump(db, owner)?;
    let text = format::to_json(&data, now)?;
    // Never a file that could not be restored.
    if text.len() > format::MAX_BYTES {
        return Err(BackupError::TooLarge);
    }
    Ok(text)
}

/// Imports a backup, adding only what is new, in one transaction.
pub fn restore(db: &Db, owner: &str, text: &str, now: i64) -> Result<Imported, BackupError> {
    let data = format::from_json(text)?;
    let incoming = import_store::Incoming {
        chats: &data.chats,
        messages: &data.messages,
        facts: &data.facts,
        settings: &data.settings,
        work: &data.work,
    };
    Ok(import_store::import(db, owner, &incoming, now)?)
}

/// File name and content for exporting one chat, or `None` when the chat does not exist.
pub fn export_chat(
    db: &Db,
    owner: &str,
    chat_id: &str,
    format: ChatFormat,
) -> Result<Option<(String, String)>, BackupError> {
    let Some(chat) = chats::list(db, owner)?
        .into_iter()
        .find(|c| c.id == chat_id)
    else {
        return Ok(None);
    };
    let ticked = marks::of_chat(db, owner, chat_id)?;
    let msgs = readable(messages::list(db, owner, chat_id)?, &ticked);
    Ok(Some((
        chat_export::file_name(&chat, format),
        chat_export::render(&chat, &msgs, format),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Chat, Message, MessageKind};
    use crate::storage::repos::owners;

    fn seed(db: &Db, owner: &str) {
        owners::create(db, owner, "hash", 1).expect("owner");
        let chat = Chat {
            id: "c1".into(),
            title: "T".into(),
            pinned: false,
            profile_id: Some("gone".into()),
            summary: None,
            summary_upto: None,
            instructions: None,
            origin_chat_id: None,
            created_at: 1,
            updated_at: 1,
        };
        chats::insert(db, owner, &chat).expect("chat");
        let msg = Message {
            id: "m1".into(),
            chat_id: "c1".into(),
            parent_id: None,
            kind: MessageKind::User,
            content: "hello".into(),
            reasoning: String::new(),
            profile_id: None,
            tokens_in: None,
            tokens_out: None,
            interrupted: false,
            created_at: 1,
            first_token_ms: None,
            total_ms: None,
            truncated: false,
        };
        messages::insert(db, owner, &msg).expect("msg");
        let fact = memory::Change::Add("Likes Rust".into());
        memory::apply(db, owner, &[fact], memory::Origin::Chat, 1).expect("fact");
        settings::set(db, owner, "ui.theme", "dark").expect("setting");
        settings::set(db, owner, "ui.last_profile", "p").expect("setting");
    }

    #[test]
    fn restore_into_fresh_db_and_twice_is_idempotent() {
        let src = Db::open_in_memory().expect("db");
        seed(&src, "a");
        let text = create(&src, "a", 9).expect("backup");
        assert!(!text.contains("last_profile"));

        let dst = Db::open_in_memory().expect("db");
        owners::create(&dst, "b", "h", 1).expect("owner");
        let first = restore(&dst, "b", &text, 5).expect("restore");
        assert_eq!((first.chats, first.messages, first.facts), (1, 1, 1));
        assert_eq!(messages::list(&dst, "b", "c1").expect("list").len(), 1);
        assert_eq!(
            settings::get(&dst, "b", "ui.theme")
                .expect("get")
                .as_deref(),
            Some("dark")
        );
        let again = restore(&dst, "b", &text, 6).expect("restore again");
        assert_eq!((again.chats, again.messages, again.facts), (0, 0, 0));
        assert_eq!(chats::list(&dst, "b").expect("chats")[0].profile_id, None);
    }

    #[test]
    fn a_backup_of_the_old_name_comes_back() {
        let text = r#"{"format": "nyxai-backup", "version": 1,
            "chats": [{"id": "c1"}],
            "messages": [{"id": "m1", "chat_id": "c1", "kind": "assistant",
                "content": "<nyx:run about=\"x\">\nls\n</nyx:run>"}]}"#;
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "b", "h", 1).expect("owner");
        assert_eq!(restore(&db, "b", text, 5).expect("restore").messages, 1);
        let kept = messages::list(&db, "b", "c1").expect("list");
        assert_eq!(kept[0].content, "<aureo:run about=\"x\">\nls\n</aureo:run>");
    }

    #[test]
    fn projects_history_routines_and_the_archive_come_back() {
        let src = Db::open_in_memory().expect("db");
        seed(&src, "a");
        chats::set_archived(&src, "a", "c1", true).expect("archive");
        src.lock()
            .expect("lock")
            .execute_batch(
                "INSERT INTO code_projects (id, owner_id, name, root, auto, profile_id, created_at, updated_at, session)
                    VALUES ('p1', 'a', 'Site', '/sdcard/site', 0, 'gone', 1, 1, 2);
                 INSERT INTO code_entries (owner_id, project_id, kind, content, created_at, session)
                    VALUES ('a', 'p1', 'user', 'make it blue', 1, 2);
                 INSERT INTO code_titles VALUES ('a', 'p1', 2, 'Colours');
                 INSERT INTO pilot_tasks VALUES ('t1', 'a', 'open maps', 'Done.', 1, '[]', 1);
                 INSERT INTO pilot_routines VALUES ('r1', 'a', 'Morning', 'play music', 425, 1, 31, 0, 'charging');",
            )
            .expect("rows");
        let ticked = messages::list(&src, "a", "c1").expect("messages")[0]
            .id
            .clone();
        marks::set(&src, "a", &ticked, "w0/0.0", Some("1")).expect("tick");
        let text = create(&src, "a", 9).expect("backup");

        let dst = Db::open_in_memory().expect("db");
        owners::create(&dst, "b", "h", 1).expect("owner");
        let first = restore(&dst, "b", &text, 5).expect("restore");
        assert_eq!((first.projects, first.routines, first.tasks), (1, 1, 1));
        let again = restore(&dst, "b", &text, 6).expect("restore again");
        assert_eq!((again.projects, again.routines, again.tasks), (0, 0, 0));
        let mut want = backup_work::dump(&src, "a").expect("src");
        // A profile that is not there is not pointed at.
        want["code_projects"][0]["profile_id"] = serde_json::Value::Null;
        assert_eq!(backup_work::dump(&dst, "b").expect("dst"), want);
        // A project that comes back works by itself, like a new one.
        let auto: i64 = dst
            .lock()
            .expect("lock")
            .query_row("SELECT auto FROM code_projects", [], |r| r.get(0))
            .expect("auto");
        assert_eq!(auto, 1);
    }

    #[test]
    fn malformed_restore_changes_nothing() {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        assert!(restore(&db, "a", "{\"format\":", 1).is_err());
        assert!(chats::list(&db, "a").expect("chats").is_empty());
    }

    #[test]
    fn exports_one_chat() {
        let db = Db::open_in_memory().expect("db");
        seed(&db, "a");
        let (name, body) = export_chat(&db, "a", "c1", ChatFormat::Markdown)
            .expect("export")
            .expect("chat exists");
        assert_eq!(name, "T.md");
        assert!(body.contains("hello"));
        assert!(export_chat(&db, "a", "nope", ChatFormat::Json)
            .expect("export")
            .is_none());
    }
}
