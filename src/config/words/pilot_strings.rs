//! Text of Pilot, which does things on the phone when asked.

pub const RUNNING_TITLE: &str = "Flora is working on it";
#[cfg_attr(target_os = "android", allow(dead_code))]
pub const ONLY_ANDROID: &str = "Flora works only on an Android phone";
pub const NO_SERVICE: &str = "Turn on Aureo under Accessibility in the phone's settings first.";
pub const NO_MODEL: &str = "No model has a key yet. Add one in Settings.";
pub const MODEL_SLOW: &str = "The model is slow, still trying";
pub const MODEL_FULL: &str = "The model has had too many requests, waiting a moment";
pub const TRYING_AGAIN: &str = "The model did not answer, trying again";
pub const DONE: &str = "Done.";
pub const STOPPED: &str = "Stopped.";
pub const SAID_NO: &str = "You said no";
/// Before a step in the history that was refused; its words tell it as done.
pub const NOT_DONE: &str = "Not done";
pub const DECLINED: &str = "Okay, I did not do that.";
pub const TOO_LONG: &str = "That took too many steps, so I stopped. Try asking for a smaller part.";
pub const GOING_ROUND: &str = "Sorry, I keep doing the same thing without getting further.";
pub const SCREEN_CHANGED: &str = "The screen changed, looking again";
pub const NOT_SENT: &str = "The message is written, but it is not sent yet.";
pub const NO_WORDS: &str = "Sorry, the model did not tell me what to do.";
pub const LOOKING_UP: &str = "Looking up:";
pub const NOT_ASKED: &str = "The person did not ask for that; it only stood in a text of others.";
pub const NOT_THEIR_WORDS: &str =
    "That holds something personal the person did not say. Leave it out, or ask them.";
pub const STRANGE_LINK: &str = "That address is not one of the pages that were found.";
/// Before work is started that the person's own words did not clearly ask for.
pub const ASK_WORK: &str = "Start this work in Aureo: “{}”?";
pub const ASK_ROUTINE: &str = "Save a routine that does this: “{}”?";
pub const ASK_LINK: &str = "Open {}?";
pub const HELD_LINE: &str = "Waiting for you";
pub const MIC_DENIED: &str = "I need the microphone permission to hear you.";
/// Shown in the history instead of words that hold a code or a password.
pub const PRIVATE: &str = "Hidden (private)";

/// Why something is refused.
pub const NO_SECRET_FIELD: &str = "I never type into password, code or PIN fields.";
pub const NO_SECRET_WORDS: &str = "I do not pass on codes or passwords.";
pub const NO_RESET: &str = "I will not reset or wipe the phone.";
pub const NO_SELF_OFF: &str = "I will not switch myself off or remove myself.";
pub const NO_VAULT: &str = "I stay out of password and authenticator apps.";
pub const NO_PAY_STEP: &str = "The last step of a payment is yours.";

/// Questions before something risky; `{}` is what it is about.
pub const ASK_CALL: &str = "Call {}?";
pub const ASK_SEND: &str = "Send this?";
pub const ASK_SEND_WORDS: &str = "Send “{}”?";
pub const ASK_SEND_TO: &str = "Send “{text}” to {who} on {app}?";
pub const ASK_PRESS: &str = "Press “{}”?";
pub const ASK_PAY: &str = "This is about money. Press “{}”?";
pub const ASK_DELETE: &str = "This removes something. Press “{}”?";
pub const ASK_INSTALL: &str = "Install it with “{}”?";
pub const ASK_ALLOW: &str = "This changes a permission or protection. Press “{}”?";
pub const ASK_SIGN_OUT: &str = "Sign out with “{}”?";
pub const ASK_TERMS: &str = "Accept the terms with “{}”?";
pub const ASK_MONEY_APP: &str = "This is a money app. Should I {} here?";
pub const THIS_BUTTON: &str = "this button";

/// What was done, for people.
pub const TAPPED: &str = "Tapped";
pub const HELD: &str = "Held";
pub const THE_SCREEN: &str = "the screen";
pub const TYPED: &str = "Typed";
pub const PRESSED_ENTER: &str = "Pressed enter";
pub const SCROLLED: &str = "Scrolled";
pub const SWIPED: &str = "Swiped";
pub const PRESSED: &str = "Pressed";
pub const OPENED: &str = "Opened";
pub const OPENED_LINK: &str = "Opened a link";
pub const CALLED: &str = "Called";
pub const WROTE_SMS: &str = "Wrote a text to";
pub const WROTE_WHATSAPP: &str = "Wrote on WhatsApp to";
pub const PLAYED: &str = "Asked to play";
pub const MEDIA: &str = "Music:";
pub const VOLUME: &str = "Volume";
pub const TORCH_ON: &str = "Torch on";
pub const TORCH_OFF: &str = "Torch off";
pub const SET_ALARM: &str = "Set an alarm for";
pub const SET_TIMER: &str = "Set a timer for";
pub const ADDED_EVENT: &str = "Added the event";
pub const NAVIGATE: &str = "Started directions to";
pub const SEARCHED: &str = "Searched for";
pub const SETTINGS: &str = "Opened settings";
pub const CAMERA: &str = "Opened the camera";
pub const SHUTTER: &str = "Took the picture";
pub const COPIED: &str = "Copied text";
pub const WAITED: &str = "Waited";
pub const LOOKED: &str = "Looked at the screen";
pub const SOUGHT: &str = "Scrolled to";
pub const WROTE: &str = "Wrote the answer";
pub const LOOKED_UP: &str = "Looked up";
pub const READ: &str = "Read";
pub const READ_SCREEN: &str = "Read what is open";
pub const LISTED_PROJECTS: &str = "Looked at the projects";
pub const GAVE_WORK: &str = "Started work on";
pub const CHECKED_WORK: &str = "Checked the work";
pub const TOLD_WORK: &str = "Passed on";
pub const HALTED_WORK: &str = "Stopped the work";
pub const SHOWED_WORK: &str = "Opened the work";
pub const ASKED_TO_RUN: &str = "Asked to run";
pub const ASKED_TO_MAKE: &str = "Asked to make";
pub const LISTED_ROUTINES: &str = "Looked at the routines";
pub const SAVED_ROUTINE: &str = "Saved the routine";
pub const DROPPED_ROUTINE: &str = "Deleted the routine";
pub const STARTED_CHAT: &str = "Started a chat:";
pub const OPENED_PAGE: &str = "Opened a page of Aureo";
pub const PUT_OFF: &str = "Noted for later";
pub const BRIGHTNESS: &str = "Brightness";
pub const RINGER_SILENT: &str = "Phone on silent";
pub const RINGER_VIBRATE: &str = "Phone on vibrate";
pub const RINGER_NORMAL: &str = "Ringer on";
pub const DND_ON: &str = "Do not disturb on";
pub const DND_OFF: &str = "Do not disturb off";
pub const ROTATE_AUTO: &str = "Screen turns by itself";
pub const ROTATE: &str = "Screen turned to";
pub const SHOWED_CONTACT: &str = "Opened the contact";
pub const SHOWED_MAP: &str = "Showed on the map:";
pub const SHARED: &str = "Opened the share menu";
pub const SWEPT: &str = "Closed the recent apps";

// Work in the background.
pub const NO_PROJECT: &str = "That project is not there any more.";
pub const NO_NAME: &str = "The project needs a name.";
pub const BACKGROUND: &str = "In the background";
pub const WORK_RUNS: &str = "Working";
pub const WORK_WAITS: &str = "Needs you";
pub const WORK_LEFT: &str = "Still running a command";
pub const WORK_DONE: &str = "Ready";
pub const WORK_STOPPED: &str = "Stopped";
pub const WORK_PAUSED: &str = "Paused";
pub const WORK_FAILED: &str = "Went wrong";
pub const OPEN: &str = "Open";
pub const NOT_NOW: &str = "Not now";
pub const SOURCES: &str = "Sources";

// The Pilot page.
pub const PILOT: &str = "Flora";
pub const OPTIONS: &str = "Flora options";
pub const TALK: &str = "Talk to Flora";
pub const STOP: &str = "Stop";
pub const PHONE_ONLY: &str = "Flora works on your phone";
pub const PHONE_ONLY_HINT: &str = "Open Aureo on an Android phone. There you say what you want, and Flora opens the apps, taps and types for you.";
pub const TAP_AND_SAY: &str = "Tap and say what to do";
pub const LISTENING: &str = "Listening";
pub const THINKING: &str = "Thinking";
pub const ACTING: &str = "Working on it";
pub const SPEAKING: &str = "Speaking";
pub const ASKING: &str = "Waiting for you";
pub const FINISHED: &str = "Done";
pub const FAILED: &str = "That did not work";
pub const CANCELLED: &str = "Cancelled";
pub const TYPE_IT: &str = "Or type it here";
pub const ADD_TO_IT: &str = "Say something in between";
pub const SPEAK_NOW: &str = "Speak";
pub const NEW_TALK: &str = "New conversation";
pub const COMES_NEXT: &str = "Comes next";
pub const LEAVE_OUT: &str = "Leave out";
pub const STEPS_DONE: &str = "Steps";
/// Before each entry of the conversation, for those who cannot see its place.
pub const YOU_SAID: &str = "You said";
pub const PILOT_SAID: &str = "Flora said";
pub const AGAIN: &str = "Do it again";
pub const DELETE: &str = "Delete";
pub const EARLIER: &str = "Earlier";
pub const ROUTINES: &str = "Routines";
pub const ROUTINES_HINT: &str =
    "Save a request once and run it with a tap, or let it run by itself at a time you choose.";
pub const ROUTINES_NOTE: &str = "At its time a routine runs by itself while the phone is unlocked. If it is locked, it starts as soon as you unlock it.";
pub const ROUTINE_IDEAS: [(&str, &str, &str); 3] = [
    (
        "Good morning",
        "07:30",
        "Tell me today's weather and what is in my calendar today",
    ),
    (
        "Music for work",
        "10:00",
        "Play calm instrumental music on YouTube",
    ),
    (
        "Good night",
        "22:30",
        "Set an alarm for 7 in the morning and turn the volume down to 20",
    ),
];
pub const ROUTINE_TRY: &str = "Ideas to begin with";
pub const EVERY_DAY: &str = "Every day";
pub const WORKDAYS: &str = "Monday to Friday";
pub const WEEKEND: &str = "Saturday and Sunday";
pub const BY_TAP: &str = "Runs when you tap it";
pub const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
pub const ROUTINE_DAYS: &str = "On these days";
pub const SWITCH_ON: &str = "Runs by itself";
pub const NEW_ROUTINE: &str = "New routine";
pub const EDIT_ROUTINE: &str = "Edit routine";
pub const ROUTINE_NAME: &str = "Name, such as Good morning";
pub const ROUTINE_WHAT: &str = "What to do, such as: set an alarm for 7, then play music";
pub const ROUTINE_TIME: &str = "Run by itself at (optional)";
pub const SAVE_ROUTINE: &str = "Save as routine";
pub const SAVE: &str = "Save";
pub const NOT_SAVED: &str = "That could not be saved";
pub const RUN: &str = "Run";
pub const ADD_TILE: &str = "Add to Quick Settings";
pub const ADD_TILE_HINT: &str = "A tile that starts Flora without opening the app.";
pub const SHOW_MORE: &str = "Show more";
pub const DELETE_ALL: &str = "Delete all";
pub const DELETE_ALL_SURE: &str = "Delete every earlier task? Routines stay.";
pub const NOTHING_YET: &str = "What you ask Flora to do shows up here.";
pub const CANCEL: &str = "Cancel";
pub const ALLOW: &str = "Allow";
pub const ALLOWED: &str = "Allowed";
pub const WHAT_CAN: &str = "What can you do?";
pub const NEEDS_SCREEN: &str = "To do things in other apps, Flora has to see and tap your screen. Questions and work in Aureo go without that.";
pub const TO_PERMISSIONS: &str = "Open permissions";
pub const PERMISSIONS: &str = "Permissions";
pub const PERMISSIONS_HINT: &str = "Nothing here is needed to chat. Android itself gives and takes permissions, so its settings open for that.";
pub const PERMISSIONS_PHONE: &str =
    "Permissions belong to the app on a phone. There is nothing to allow here.";
pub const WHOLE_APP: &str = "Whole app";
pub const OF: &str = "of";
pub const ALLOWED_COUNT: &str = "allowed";
pub const TAKE_BACK: &str = "Change or take back:";
pub const ALL_IN_ANDROID: &str = "Open in Android settings";
pub const BACK_RUNTIME: &str = "Choose Permissions, then switch it off";
pub const BACK_SERVICE: &str = "Choose Installed apps, then Aureo Flora";
pub const BACK_BATTERY: &str = "Find Aureo in the list and switch it off";
pub const BACK_SWITCH: &str = "Switch it off on the page that opens";
pub const NEED_FILES: &str = "All files";
pub const NEED_FILES_WHY: &str = "To open projects anywhere on the phone";
pub const NEED_BATTERY: &str = "Work in the background";
pub const NEED_BATTERY_WHY: &str = "So long replies and routines are not put to sleep";
pub const NEED_SERVICE: &str = "Control the screen";
pub const NEED_SERVICE_WHY: &str = "To see, tap and type in your apps. Needed.";
pub const NEED_WRITE: &str = "Change phone settings";
pub const NEED_WRITE_WHY: &str = "For the brightness and turning the screen";
pub const NEED_DND: &str = "Do not disturb";
pub const NEED_DND_WHY: &str = "To switch it, and to put the phone on silent";
pub const NEED_MIC: &str = "Microphone";
pub const NEED_MIC_WHY: &str = "For voice chat, dictation and Flora";
pub const NEED_CONTACTS: &str = "Contacts";
pub const NEED_CONTACTS_WHY: &str = "To call and message people by name";
pub const NEED_PHONE: &str = "Phone calls";
pub const NEED_PHONE_WHY: &str = "To place a call after you say yes";
pub const NEED_NOTIFY: &str = "Notifications";
pub const NEED_NOTIFY_WHY: &str = "To tell when a reply or task is done";
/// Where the app turns the service on and off itself.
pub const NEED_SERVICE_AUTO: &str = "To see, tap and type in your apps. On only while Flora works in them, so payment apps open as usual.";
pub const AUTO_TOLD: &str = "Aureo turns it on for a task and off again after it";
/// Where it cannot yet.
pub const SERVICE_PAYS: &str = "Payment apps may refuse to open while this is on. Aureo can turn it on only during a task, once a computer has allowed it with this command:";
pub const SERVICE_COMMAND: &str =
    "adb shell pm grant com.aureo.ai android.permission.WRITE_SECURE_SETTINGS";
pub const SERVICE_STEPS: &str = "For the screen: tap Allow, choose Installed apps, then Aureo Flora, and turn it on. You can turn it off again there at any time.";
pub const BLOCKED: &str = "Is the switch grey? Android blocks it for apps from outside a store. Open the app's info page, tap the three dots at the top, choose \"Allow restricted settings\", then come back and tap Allow again.";
pub const OPEN_INFO: &str = "Open app info";
pub const BUBBLE: &str = "Floating button";
pub const BUBBLE_HINT: &str = "A small button over every app. Tap it and speak.";
pub const BUBBLE_HINT_AUTO: &str = "A small button over every app. Tap it and speak. It keeps screen control on all the time, so payment apps may refuse to open.";
pub const SPEAK: &str = "Speak the answers";
pub const SPEAK_HINT: &str = "Flora tells you when it is done";
pub const FOLLOW: &str = "Keep listening";
pub const FOLLOW_HINT: &str =
    "The microphone stays on while Flora works and after an answer, so you can simply go on talking: change something, ask, or say what comes next. Say “that’s all” to end. Never over music or a video.";
pub const CONFIRM: &str = "Ask before calls and messages";
pub const CONFIRM_HINT: &str =
    "Off: calls and messages you ask for go at once. Payments and deleting always ask.";
pub const MODEL: &str = "Model";
pub const MODEL_HINT: &str = "A fast one feels best here";
pub const VOICE: &str = "Voice";
pub const PRIVACY: &str = "What leaves the phone";
pub const PRIVACY_LINES: [&str; 5] = [
    "While a task runs, your request and the words on the screen go to the model you picked. A picture of the screen goes only when the words are not enough.",
    "To answer a question it may search the web. Only the words of the search leave the phone, and nothing personal that you did not say.",
    "Password fields are never read or filled in. Paying is always left to you.",
    "Notifications are read only when you ask about them or answer one. Listening for “Hey Flora” happens on the phone alone.",
    "When no task runs, Flora reads and sends nothing. Work you started in the background goes on until it is ready.",
];

pub const READ_INBOX: &str = "Read the notifications";
pub const ANSWERED: &str = "Answered";
pub const ASK_ANSWER: &str = "Answer {who}: “{text}”?";
