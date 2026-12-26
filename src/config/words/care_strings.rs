//! Texts about looking after the app: backups, space, updates and faults.

pub const AUTO: &str = "Automatic backup";
pub const AUTO_HINT: &str = "The newest 5 are kept in Documents/Aureo-Backups";
pub const AUTO_OFF: &str = "Off";
pub const AUTO_DAILY: &str = "Every day";
pub const AUTO_WEEKLY: &str = "Every week";
pub const NOW: &str = "Back up now";
pub const LAST: &str = "Last backup";
pub const NEVER: &str = "Never";
pub const MADE: &str = "Backup made:";
pub const NOT_MADE: &str = "The backup could not be made.";
pub const LOCK: &str = "Backup password";
pub const LOCK_ON: &str = "Backups can only be opened with your password";
pub const LOCK_OFF: &str = "Off. Anyone who has the file can read it";
pub const LOCK_SET: &str = "Set password";
pub const LOCK_CHANGE: &str = "Change";
pub const LOCK_REMOVE: &str = "Remove";
pub const LOCK_WARN: &str =
    "Write it down: without it nobody can open the backup, not even Aureo. At least 8 characters.";
pub const LOCK_SHORT: &str = "Use at least 8 characters.";
pub const LOCK_KEPT: &str = "From now on backups are locked with it.";
pub const LOCK_GONE: &str = "New backups are no longer locked.";
pub const UNLOCK: &str = "This backup is locked. Its password:";
pub const UNLOCK_GO: &str = "Open backup";
pub const UNLOCK_BAD: &str = "That is not its password, or the file is damaged.";
pub const SPACE: &str = "Free up space";
pub const SPACE_HINT: &str =
    "Copies and packages of builds, and what installers fetched. They come back when they are needed";
pub const SPACE_LOOK: &str = "Looking\u{2026}";
pub const SPACE_FREE: &str = "can be freed";
pub const SPACE_DONE: &str = "Done. The next build fetches what it needs again.";
pub const SPACE_BUSY: &str = "Something runs in the terminal. Stop it first.";
pub const UPDATES: &str = "Tell me about new versions";
pub const UPDATES_HINT: &str = "Asks GitHub once a day. Nothing about you is sent";
pub const UPDATE_THERE: &str = "is available";
pub const UPDATE_GET: &str = "Download";
pub const UPDATE_LOOK: &str = "Look for updates";
pub const UPDATE_NONE: &str = "You have the newest version.";
pub const FAULTS: &str = "Crash log";
pub const FAULTS_HINT: &str =
    "Only on this phone. It says where in the app it happened, never what you wrote";
pub const FAULTS_NONE: &str = "Nothing has crashed.";
pub const FAULTS_SHARE: &str = "Share";
pub const FAULTS_CLEAR: &str = "Clear";
