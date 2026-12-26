//! Versioned schema migrations.

use rusqlite::Connection;

const MIGRATIONS: &[&str] = &[
    "CREATE TABLE owners (
        owner_id TEXT PRIMARY KEY,
        owner_hash TEXT NOT NULL,
        created_at INTEGER NOT NULL
     );
     CREATE TABLE chats (
        id TEXT PRIMARY KEY,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        title TEXT NOT NULL,
        pinned INTEGER NOT NULL DEFAULT 0,
        profile_id TEXT,
        summary TEXT,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
     );
     CREATE INDEX idx_chats_owner_updated ON chats(owner_id, updated_at DESC);
     CREATE TABLE messages (
        id TEXT PRIMARY KEY,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        chat_id TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
        parent_id TEXT,
        kind TEXT NOT NULL,
        content TEXT NOT NULL,
        reasoning TEXT NOT NULL DEFAULT '',
        profile_id TEXT,
        tokens_in INTEGER,
        tokens_out INTEGER,
        interrupted INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL
     );
     CREATE INDEX idx_messages_chat ON messages(owner_id, chat_id, created_at);
     CREATE INDEX idx_messages_parent ON messages(parent_id);",
    "CREATE TABLE profiles (
        id TEXT PRIMARY KEY,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        name TEXT NOT NULL,
        preset_id TEXT NOT NULL,
        base_url TEXT NOT NULL,
        model_id TEXT NOT NULL,
        effort TEXT,
        secret_name TEXT NOT NULL,
        key_hint TEXT,
        position INTEGER NOT NULL,
        exhausted_until INTEGER,
        created_at INTEGER NOT NULL
     );
     CREATE INDEX idx_profiles_owner ON profiles(owner_id, position);
     CREATE TABLE settings (
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        key TEXT NOT NULL,
        value TEXT NOT NULL,
        PRIMARY KEY (owner_id, key)
     );",
    "ALTER TABLE messages ADD COLUMN first_token_ms INTEGER;
     ALTER TABLE messages ADD COLUMN total_ms INTEGER;
     CREATE TABLE profile_stats (
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        profile_id TEXT NOT NULL,
        prompt_tps REAL,
        gen_tps REAL,
        expected_out REAL,
        chars_per_token REAL,
        PRIMARY KEY (owner_id, profile_id)
     );
     CREATE TABLE usage_log (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        profile_id TEXT NOT NULL,
        profile_name TEXT NOT NULL,
        ts INTEGER NOT NULL,
        tokens_in INTEGER NOT NULL,
        tokens_out INTEGER NOT NULL,
        cost REAL
     );
     CREATE INDEX idx_usage_owner_ts ON usage_log(owner_id, ts);",
    "CREATE TABLE memory_facts (
        id TEXT PRIMARY KEY,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        text TEXT NOT NULL,
        created_at INTEGER NOT NULL
     );
     CREATE INDEX idx_memory_owner ON memory_facts(owner_id, created_at);
     ALTER TABLE chats ADD COLUMN summary_upto TEXT;
     ALTER TABLE chats ADD COLUMN instructions TEXT;
     ALTER TABLE chats ADD COLUMN origin_chat_id TEXT;",
    "CREATE VIRTUAL TABLE messages_fts USING fts5(content, message_id UNINDEXED, chat_id UNINDEXED, owner_id UNINDEXED, tokenize = 'unicode61');
     INSERT INTO messages_fts (content, message_id, chat_id, owner_id)
        SELECT content, id, chat_id, owner_id FROM messages WHERE kind != 'notice';
     CREATE TRIGGER messages_fts_insert AFTER INSERT ON messages WHEN new.kind != 'notice' BEGIN
        INSERT INTO messages_fts (content, message_id, chat_id, owner_id) VALUES (new.content, new.id, new.chat_id, new.owner_id);
     END;
     CREATE TRIGGER messages_fts_delete AFTER DELETE ON messages BEGIN
        DELETE FROM messages_fts WHERE message_id = old.id;
     END;",
    // FTS rows share the message rowid, so deleting a message is an index lookup instead of a
    // scan of the whole search table (which made cascading chat deletes quadratic).
    "DROP TRIGGER messages_fts_insert;
     DROP TRIGGER messages_fts_delete;
     DROP TABLE messages_fts;
     CREATE VIRTUAL TABLE messages_fts USING fts5(content, message_id UNINDEXED, chat_id UNINDEXED, owner_id UNINDEXED, tokenize = 'unicode61');
     INSERT INTO messages_fts (rowid, content, message_id, chat_id, owner_id)
        SELECT rowid, content, id, chat_id, owner_id FROM messages WHERE kind != 'notice';
     CREATE TRIGGER messages_fts_insert AFTER INSERT ON messages WHEN new.kind != 'notice' BEGIN
        INSERT INTO messages_fts (rowid, content, message_id, chat_id, owner_id) VALUES (new.rowid, new.content, new.id, new.chat_id, new.owner_id);
     END;
     CREATE TRIGGER messages_fts_delete AFTER DELETE ON messages BEGIN
        DELETE FROM messages_fts WHERE rowid = old.rowid;
     END;",
    // A model can be switched off without losing its place or its key.
    "ALTER TABLE profiles ADD COLUMN enabled INTEGER NOT NULL DEFAULT 1;",
    // A reply that stopped at the max-token limit offers Continue.
    "ALTER TABLE messages ADD COLUMN truncated INTEGER NOT NULL DEFAULT 0;",
    // Archived chats leave the sidebar but keep their messages and stay searchable.
    "CREATE TABLE archived_chats (
        chat_id TEXT PRIMARY KEY REFERENCES chats(id) ON DELETE CASCADE,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id)
     );",
    // Coding projects: a granted folder and the agent's working history in it.
    "CREATE TABLE code_projects (
        id TEXT PRIMARY KEY,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        name TEXT NOT NULL,
        root TEXT NOT NULL,
        auto INTEGER NOT NULL DEFAULT 0,
        profile_id TEXT,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
     );
     CREATE TABLE code_entries (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        project_id TEXT NOT NULL REFERENCES code_projects(id) ON DELETE CASCADE,
        kind TEXT NOT NULL,
        content TEXT NOT NULL,
        meta TEXT NOT NULL DEFAULT '',
        compacted INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL
     );
     CREATE INDEX idx_code_entries ON code_entries(owner_id, project_id, id);",
    // Several conversations per project, a read-only planning mode, and the text files had
    // before each request changed them, so a request can be undone.
    "ALTER TABLE code_projects ADD COLUMN plan INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE code_projects ADD COLUMN session INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE code_entries ADD COLUMN session INTEGER NOT NULL DEFAULT 0;
     CREATE TABLE code_snapshots (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        project_id TEXT NOT NULL REFERENCES code_projects(id) ON DELETE CASCADE,
        turn INTEGER NOT NULL,
        path TEXT NOT NULL,
        before TEXT,
        UNIQUE (project_id, turn, path)
     );",
    // Conversations that work side by side: the changes of each are its own, and each can be
    // given a name.
    "ALTER TABLE code_snapshots RENAME TO code_snapshots_old;
     CREATE TABLE code_snapshots (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        project_id TEXT NOT NULL REFERENCES code_projects(id) ON DELETE CASCADE,
        session INTEGER NOT NULL,
        turn INTEGER NOT NULL,
        path TEXT NOT NULL,
        before TEXT,
        UNIQUE (project_id, session, turn, path)
     );
     INSERT INTO code_snapshots (id, owner_id, project_id, session, turn, path, before)
        SELECT s.id, s.owner_id, s.project_id,
               COALESCE((SELECT e.session FROM code_entries e WHERE e.id = s.turn), 0),
               s.turn, s.path, s.before FROM code_snapshots_old s;
     DROP TABLE code_snapshots_old;
     CREATE TABLE code_titles (
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        project_id TEXT NOT NULL REFERENCES code_projects(id) ON DELETE CASCADE,
        session INTEGER NOT NULL,
        title TEXT NOT NULL,
        PRIMARY KEY (owner_id, project_id, session)
     );",
    // What Pilot was asked to do on the phone.
    "CREATE TABLE pilot_tasks (
        id TEXT PRIMARY KEY,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        request TEXT NOT NULL,
        outcome TEXT NOT NULL,
        ok INTEGER NOT NULL,
        steps TEXT NOT NULL,
        created_at INTEGER NOT NULL
     );
     CREATE INDEX idx_pilot_tasks ON pilot_tasks(owner_id, created_at);",
    // Pilot requests saved to run again.
    "CREATE TABLE pilot_routines (
        id TEXT PRIMARY KEY,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        name TEXT NOT NULL,
        request TEXT NOT NULL,
        at INTEGER,
        created_at INTEGER NOT NULL
     );",
    // Routines run by themselves, on chosen days, and can be switched off.
    "ALTER TABLE pilot_routines ADD COLUMN days INTEGER NOT NULL DEFAULT 127;
     ALTER TABLE pilot_routines ADD COLUMN active INTEGER NOT NULL DEFAULT 1;",
    // What the person ticked and answered in a message: check boxes, topics, a quiz.
    "CREATE TABLE message_marks (
        message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
        chat_id TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        slot TEXT NOT NULL,
        value TEXT NOT NULL,
        PRIMARY KEY (message_id, slot)
     );
     CREATE INDEX idx_message_marks ON message_marks(owner_id, chat_id);",
    // When a fact last changed and where it came from, and how far each conversation was
    // already looked through for facts.
    "ALTER TABLE memory_facts ADD COLUMN updated_at INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE memory_facts ADD COLUMN origin TEXT NOT NULL DEFAULT '';
     UPDATE memory_facts SET updated_at = created_at;
     CREATE TABLE memory_looks (
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        place TEXT NOT NULL,
        upto INTEGER NOT NULL,
        PRIMARY KEY (owner_id, place)
     );",
    // Work goes on without asking, also where it was asked before; it can still be chosen.
    "UPDATE code_projects SET auto = 1;
     DELETE FROM settings WHERE key = 'chat.commands' AND value = 'ask';",
    // Folders of chats.
    "CREATE TABLE chat_folders (
        chat_id TEXT PRIMARY KEY REFERENCES chats(id) ON DELETE CASCADE,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        folder TEXT NOT NULL
     );",
    // What besides the time starts a routine: power, a network, headphones, a place.
    "ALTER TABLE pilot_routines ADD COLUMN cue TEXT NOT NULL DEFAULT '';",
    // The person's own files, as words that can be looked up.
    "CREATE TABLE library (
        id TEXT PRIMARY KEY,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        name TEXT NOT NULL,
        letters INTEGER NOT NULL,
        added_at INTEGER NOT NULL
     );
     CREATE VIRTUAL TABLE library_fts USING fts5(words, file_id UNINDEXED, owner_id UNINDEXED, tokenize = 'unicode61');",
    // Quiz questions that come back after a while.
    "CREATE TABLE reviews (
        id TEXT NOT NULL,
        owner_id TEXT NOT NULL REFERENCES owners(owner_id),
        course TEXT NOT NULL,
        question TEXT NOT NULL,
        options TEXT NOT NULL,
        answer TEXT NOT NULL,
        why TEXT NOT NULL,
        step INTEGER NOT NULL,
        due INTEGER NOT NULL,
        PRIMARY KEY (owner_id, id)
     );",
];

/// Applies every migration newer than the stored `user_version`.
pub fn run(conn: &Connection) -> rusqlite::Result<()> {
    let current: usize = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        conn.execute_batch(sql)?;
        conn.pragma_update(None, "user_version", i + 1)?;
    }
    Ok(())
}
