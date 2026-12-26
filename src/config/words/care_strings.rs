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

pub const STARTS: &str = "Starts";
pub const CUE_TIME: &str = "At a time or tap";
pub const CUE_CHARGING: &str = "When charging begins";
pub const CUE_UNPLUGGED: &str = "When unplugged";
pub const CUE_BATTERY: &str = "When the battery is low";
pub const CUE_HEADPHONES: &str = "When headphones connect";
pub const CUE_ARRIVE: &str = "When I arrive";
pub const CUE_LEAVE: &str = "When I leave";
pub const CUE_WIFI: &str = "When Wi-Fi connects";
pub const CUE_WIFI_GONE: &str = "When Wi-Fi disconnects";
pub const HERE: &str = "here";
pub const CUE_NOTE: &str = "The phone has to be unlocked; otherwise it starts when you unlock it, or by a tap on its notification.";
pub const PLACE_FIRST: &str = "Allow the location \u{201c}all the time\u{201d}, then choose again.";
pub const LOOKING_HERE: &str = "Looking where the phone is\u{2026}";
pub const NOT_HERE: &str =
    "The phone could not tell. Turn on the location, and Wi-Fi for a network.";
pub const SHOW_ME: &str = "Show Flora how";
pub const LESSON: &str = "Flora is watching";
pub const LESSON_HINT: &str = "Go to the app and do it once, slowly. Then come back here. Passwords are never taken in, and you see every step before it is saved.";
pub const LESSON_DONE: &str = "Done";
pub const NOTHING_SHOWN: &str = "No steps were seen. Start in the app where it is done.";
pub const HEY: &str = "\u{201c}Hey Flora\u{201d}";
pub const HEY_HINT: &str = "Flora answers to her name while the phone is unlocked. The phone listens for these two words by itself; nothing is kept or sent. Its microphone sign stays on for that. You can say your request in the same breath. It takes some battery.";
pub const PLACE_ACCESS: &str = "Location, all the time";
pub const PLACE_WHY: &str = "For routines that start at a place or in a Wi-Fi network";

pub const PROJECT_MEMORY: &str = "Project memory";
pub const PROJECT_MEMORY_HINT: &str = "What Swift should always know about this project, a line for each. \u{201c}Remember that this project \u{2026}\u{201d} adds one.";
pub const OWN_FILES: &str = "My files";
pub const OWN_FILES_HINT: &str = "Chats look things up in these files. They stay on this phone; only the passages that fit a question go to your model with it.";
pub const ADD_FILES: &str = "Add files";
pub const ONLY_PICTURES: &str = "it has no words to look up, only pictures";
pub const SHORT_FILE: &str = "Under a page";
pub const PAGE: &str = "page";
pub const PAGES: &str = "pages";

pub const REVIEW: &str = "Repeat";
pub const REVIEW_READY: &str = "Some quiz questions are ready to be repeated.";
pub const TOMORROW: &str = "tomorrow";
pub const IN: &str = "in";
pub const DAYS: &str = "days";
pub const NEXT_ONE: &str = "Next";
pub const FINISH: &str = "Finish";
pub const NEVER_AGAIN: &str = "Never ask this again";
pub const NOTHING_DUE: &str = "Nothing to repeat now";
pub const QUESTIONS_KEPT: &str = "questions are kept. The next one comes";
pub const REVIEW_HINT: &str = "Answer the quiz of a learning plan in a chat. Its questions come back here after 1, 3, 7 and more days, so that they stay.";
pub const EDIT_FILE: &str = "Change the text";
pub const EDIT_HINT: &str = "Each field is one paragraph or cell. The file as it was is kept beside it. For numbers, formulas and pictures, ask in the chat.";
pub const NOT_CHANGED: &str = "This file cannot be changed here.";
pub const FIND_ALL: &str = "Find and replace in all files";
pub const FIND: &str = "Find";
pub const REPLACE_WITH: &str = "Replace with";
pub const REPLACE_ALL: &str = "Replace all";
pub const REPLACE_SURE: &str = "Replace";
pub const TAKE_BACK: &str = "Undo";
pub const SAME_LETTERS: &str = "Tell capital and small letters apart";
pub const PLACES_IN: &str = "places in";
pub const FILES_WORD: &str = "files";

pub const TEMPLATES: &str = "My templates";
pub const TEMPLATES_HINT: &str = "Your invoice, resume or slides as Word, PowerPoint, Excel or LaTeX. New ones made in a chat start from the one that fits and keep its look.";
pub const ADD_TEMPLATE: &str = "Add a template";
pub const NO_TEMPLATE: &str = "This file cannot be used as a template.";

pub const FILES_TITLE: &str = "Allow access to your files";
pub const FILES_WHY: &str = "Swift saves your projects in Documents/Aureo-Projects. Android lets it write there only with \u{201c}All files access\u{201d}. Without it, new projects stay inside Aureo.";
pub const FILES_STUCK: &str = "This project lies in your phone\u{2019}s storage. Android refuses every file that Swift writes there until you turn on \u{201c}All files access\u{201d}.";
pub const FILES_HOW: &str = "Tap Allow, turn the switch on for Aureo, and come back.";
pub const FILES_ALLOW: &str = "Allow";
pub const FILES_LATER: &str = "Not now";
pub const FILES_GIVEN: &str = "Swift can save files now";
/// Told to the model.
pub const NO_FILES_ACCESS: &str = "Android does not let Aureo write in this folder. No other command or path gets around it, so stop here and tell the person to turn on \u{201c}All files access\u{201d} for Aureo in Android\u{2019}s settings, then to continue.";
