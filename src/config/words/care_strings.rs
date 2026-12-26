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

pub const FOLDER: &str = "Move to folder";
pub const FOLDER_NEW: &str = "New folder";
pub const FOLDER_OUT: &str = "Take out of the folder";
pub const FOLDER_ALL: &str = "All";
pub const AS_PDF: &str = "Print or save as PDF";
pub const NO_PRINT: &str = "Printing is not possible here.";
pub const READING: &str = "Reading\u{2026}";
pub const TOO_MANY: &str = "One message can carry 10 files.";

pub const COMPARE: &str = "Compare models";
pub const ASK_ANOTHER: &str = "Ask another model";
pub const KEEP: &str = "Go on with this one";
pub const KEPT: &str = "In the chat";
pub const WRITING: &str = "Writing\u{2026}";
pub const A_MODEL: &str = "Removed model";
pub const DRAW: &str = "Create a picture";
pub const DRAW_CHIP: &str = "Picture";
pub const DRAW_PLACEHOLDER: &str = "Describe the picture";
pub const DRAWING: &str = "Drawing\u{2026}";
pub const NO_PAINTER: &str = "None of your services makes pictures. Services that do are OpenAI, Google Gemini, xAI, OpenRouter and Together.";

pub const CHECKING_TYPES: &str = "Checking the code";
pub const ERRORS_LEFT: &str = "the code has errors to fix";
pub const STEPS: &str = "Automatic steps";
pub const STEPS_HINT: &str =
    "Commands Swift runs by itself in this project. What fails goes back to it.";
pub const STEP_AFTER: &str = "After each change, e.g. npx prettier --write .";
pub const STEP_END: &str = "Before it is done, e.g. npm test";

pub const CONFIRM_INSTALL: &str = "Confirm the installation on your phone";
pub const OPENING_APP: &str = "Opening the app";

pub const SIGN_IN_WEB: &str = "Sign in with the browser";
pub const CONFIRM_THERE: &str = "Confirm in the browser\u{2026}";

pub const ABOUT_SIZE: &str = "about";
pub const TIGHT: &str =
    "There may not be enough free space for this. Tap again to try all the same.";
pub const ANYWAY: &str = "Add anyway";
pub const FREE: &str = "Free on this phone:";
pub const UPDATE_ALL: &str = "Bring everything up to date";
pub const UPDATE_ALL_HINT: &str =
    "The system, npm tools and Rust. It can be watched in the terminal.";
pub const UPDATE: &str = "Update all";
pub const UPDATING: &str = "Updating in the terminal";
pub const LINUX_COPY: &str = "Copy of the Linux system";
pub const LINUX_COPY_HINT: &str = "Everything you added, in Documents/Aureo-Backups. It may take some minutes and much space, and holds sign-ins of the terminal.";
pub const LINUX_THERE: &str = "There is one of";
pub const BACK_UP: &str = "Back up";
pub const LINUX_BACK: &str = "Restore the copy";
pub const LINUX_BACK_HINT: &str = "Replaces the system that is there now.";
pub const RESTORE: &str = "Restore";
pub const SURE: &str = "Sure?";
pub const SAVING_LINUX: &str = "Copying the Linux system";
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const SAVED_LINUX: &str = "The Linux system was copied";
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const NOT_SAVED_LINUX: &str = "The Linux system could not be copied:";
