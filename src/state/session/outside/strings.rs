//! Words around what comes in from other apps.

pub const QUICK: &str = "What to do with it";
pub const EXPLAIN: &str = "Explain";
pub const SUMMARISE: &str = "Summarise";
pub const TRANSLATE: &str = "Translate";
pub const REWRITE: &str = "Rewrite";
pub const DISCARD: &str = "Discard what was shared";

pub const ASK_EXPLAIN: &str = "Explain this in simple words:";
pub const ASK_SUMMARISE: &str = "Summarise this:";
pub const ASK_REWRITE: &str =
    "Rewrite this so that it is clear and reads well. Keep its meaning and its language:";
/// Used when the phone does not say which language it speaks.
pub const ENGLISH: &str = "English";

pub const SHARED_FILE: &str = "Shared text.txt";
pub const MARKED_FILE: &str = "Marked text.txt";
pub const ANY_FILE: &str = "file";

pub const UNREADABLE: &str = "Aureo cannot read that";
pub const CUT: &str = "That was very long, so only its first part was added";
pub const TOO_MANY: &str = "Only the first 4 photos or one file can be added";
pub const FILE_OPEN: &str = "Save or close the file first. What you shared waits in a new chat";

pub fn ask_translate(language: &str) -> String {
    format!("Translate this into {language}. If it is in {language} already, ask me which language I want:")
}
