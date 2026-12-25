//! Words of the parts around a coding conversation: changes, review, files and options.

pub const REVIEW: &str = "Review";
pub const REVIEW_TITLE: &str = "Changes";
pub const REVIEW_HINT: &str = "Tap lines to ask for a change";
pub const REVIEW_CLEAR: &str = "Clear";
pub const REVIEW_ASK: &str = "Ask about";
pub const REVIEW_LINE: &str = "line";
pub const REVIEW_LINES: &str = "lines";
pub const NOTHING_LEFT: &str = "These files are as they were before.";
pub const ACCEPT_ALL: &str = "Accept all";
pub const REJECT_ALL: &str = "Reject all";
pub const REJECT_SURE: &str = "Reject all?";
pub const WITH_CHANGE: &str = "file changed";
pub const WITH_CHANGES: &str = "files changed";
pub const ACCEPTED: &str = "Changes kept";
pub const REVERT_FILE: &str = "Put this file back";
pub const REVERT_SURE: &str = "Put back?";
pub const REVERTED: &str = "Put back";
pub const FORK: &str = "Fork from here";
pub const FORK_HINT: &str = "A new conversation with everything up to here. This one stays.";
pub const FORKED: &str = "You are in a new conversation";
pub const REWIND: &str = "Rewind to here";
pub const REWIND_ALL: &str = "Rewind conversation and files";
pub const REWIND_ALL_HINT: &str =
    "Removes this message and everything after it, and puts the files back.";
pub const REWIND_TALK: &str = "Rewind only the conversation";
pub const REWIND_TALK_HINT: &str = "The files stay as they are now.";
pub const REWOUND: &str = "Back at this point";
pub const GOOD: &str = "Good answer";
pub const BAD: &str = "Bad answer";
pub const THANKS: &str = "Noted";
pub const NOT_WANTED: &str = "That was not what I wanted: ";
pub const COPY_REPLY: &str = "Copy the answer";

pub const FILE_OPEN: &str = "Open";
pub const FILE_OPEN_WITH: &str = "Open in another app";
pub const FILE_FOLDER: &str = "Folder";
pub const FILE_SAVE: &str = "Save to Downloads";
pub const FILE_GONE: &str = "No longer there";
pub const FILE_IN_DOWNLOADS: &str = "Saved to Downloads";
pub const FILE_FAILED: &str = "That did not work";
pub const FILE_PART: &str = "Only the first part is shown. Open it in another app for the rest.";
pub const FILE_NOT_SHOWN: &str = "This file cannot be shown here. Open it in another app.";

pub const EXPLORER: &str = "Files";
pub const ALL_PROJECTS: &str = "All projects";
pub const NEW_FILE: &str = "New file";
pub const NEW_FOLDER: &str = "New folder";
pub const REFRESH: &str = "Refresh";
pub const COLLAPSE: &str = "Collapse all";
pub const FILE_NAME: &str = "name.txt or folder/name.txt";
pub const FOLDER_NAME: &str = "Folder name";
pub const RENAME: &str = "Rename or move";
pub const DELETE: &str = "Delete";
pub const DELETE_SURE: &str = "Delete it?";
pub const COPY_PATH: &str = "Copy path";
pub const FILE_OPTIONS: &str = "File options";
pub const EXISTS: &str = "There is already a file with this name.";
pub const EDIT: &str = "Edit";
pub const SAVE: &str = "Save";
pub const SAVED: &str = "Saved";
pub const UNSAVED: &str = "Changes are not saved. Close anyway?";
pub const DROP: &str = "Close";
pub const STAY: &str = "Stay";

pub const CONTEXT: &str = "Context";
pub const CONTEXT_OF: &str = "of";
pub const CONTEXT_WORDS: &str = "tokens used";
pub const CONTEXT_WHAT: &str = "This is how much of the model's memory this conversation fills. When it is nearly full, older parts are turned into a summary automatically.";
pub const CONTEXT_YOU: &str = "Your messages";
pub const CONTEXT_MODEL: &str = "Answers";
pub const CONTEXT_WORK: &str = "Files and commands";
pub const LATER_HIDDEN: &str = "Later messages are hidden";
pub const REWOUND_BACK: &str = "Bring back";
pub const REWIND_EDIT: &str = "Rewind and edit";
pub const CONTEXT_FREE: &str = "Free";
pub const CONDENSE_NOW: &str = "Condense now";
pub const SIZE: &str = "Size of the model's memory";

pub const GROUP_PROJECT: &str = "Project";
pub const GROUP_TALK: &str = "Session";
pub const GROUP_MODEL: &str = "Model";
pub const GROUP_MORE: &str = "More";
pub const UNDO_LAST: &str = "Undo the last changes";

pub const NEW: &str = "New";
pub const OPEN_FOLDER: &str = "Open folder";
pub const CLONE_REPO: &str = "Clone repository";
pub const START_BOX: &str = "Describe what to build or change";
pub const FIND_PROJECT: &str = "Search projects";
pub const CREATE: &str = "Create project";
pub const WHERE: &str = "Goes into";
pub const IN_APP: &str = "Aureo's own storage";
pub const IN_APP_HINT: &str =
    "Allow access to your files to keep projects in Documents, where other apps see them too.";
pub const ALLOW_FILES: &str = "Allow access";
pub const OPEN: &str = "Open";
pub const REMOVE: &str = "Remove from the list";
pub const REMOVE_SURE: &str = "Remove it? Its files stay, its conversations go.";
pub const REMOVED: &str = "Removed from the list";
pub const REMOVE_SHORT: &str = "Remove";
pub const REMOVE_WHAT: &str =
    "Its files stay in their folder. Its sessions are deleted and cannot be brought back.";
pub const PROJECT_OPTIONS: &str = "Project options";

// Search services.
pub const SEARCH_LIMITED: &str = "limited";
pub const SEARCH_LIMITED_HINT: &str =
    "All searches were busy. A key in Settings, Web search adds more of them.";
pub const SHOW_KEY: &str = "Show the key";
pub const HIDE_KEY: &str = "Hide the key";

pub const EFFORT: &str = "Effort";
pub const EFFORT_AUTO: &str = "Auto";

// Trying the models of all providers.
pub const ALL_MODELS: &str = "Refresh models";
pub const ALL_MODELS_HINT: &str = "Asks every provider which models it has and tests each one. Working models are turned on, the others off.";
pub const CHECKING_MODELS: &str = "Testing models";
pub const MODELS_CHECKED: &str = "Models refreshed";
pub const CHECK_OF: &str = "of";
pub const CHECK_TESTED: &str = "tested";
pub const CHECK_WORKING: &str = "working";
pub const CHECK_ON: &str = "working, on";
pub const CHECK_OFF: &str = "not working, off";
pub const CHECK_KEPT: &str = "unchanged";
pub const CHECK_STOP: &str = "Stop";
pub const CHECK_STOPPED: &str = "Stopped early. The next refresh goes on from here.";
pub const CHECK_LEAVE: &str = "You can leave this page. It goes on in the background.";
pub const CHECK_PROVIDERS: &str = "Providers";
pub const CHECK_NONE: &str = "Add a provider first.";
pub const CHECK_WAITING: &str = "Waiting";
pub const CHECK_LISTING: &str = "Getting the list\u{2026}";
pub const CHECK_AWAY: &str = "Cannot be reached. Nothing was changed.";
pub const CHECK_LIMITED: &str = "Asks for a longer pause. The rest was not changed.";
pub const CHECK_NO_KEY: &str = "No key saved";

/// What a thinking level is called: as the service names it, only easier to read.
pub fn level_name(level: &str) -> String {
    let (extra, name) = match level.strip_prefix('x') {
        Some(rest) if !rest.is_empty() => ("extra ", rest),
        _ => ("", level),
    };
    let name = format!("{extra}{name}");
    let mut letters = name.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}
