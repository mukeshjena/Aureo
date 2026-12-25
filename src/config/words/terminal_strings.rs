//! Words of the Terminal and Market pages.

pub const TERMINAL: &str = "Terminal";
pub const SHELL: &str = "Shell";
pub const NEW_SHELL: &str = "New session";
pub const OPEN_SHELLS: &str = "Open sessions";
pub const SESSION: &str = "Session";
pub const OPTIONS: &str = "Options";
pub const CLOSE: &str = "Close";
pub const CLOSE_OTHERS: &str = "Close others";
pub const NAME: &str = "Name";
pub const SAVE: &str = "Save";
pub const COPY_ALL: &str = "Copy all";
pub const ENDED: &str = "Ended";
pub const ENDED_CODE: &str = "Ended with code";
pub const AGAIN: &str = "New";
pub const EXTRA_KEYS: &str = "Extra keys";
pub const LEFT: &str = "Left";
pub const RIGHT: &str = "Right";
pub const UP: &str = "Up";
pub const DOWN: &str = "Down";
pub const PASTE: &str = "PASTE";
pub const PASTE_FAILED: &str = "Nothing to paste";
pub const NO_FILES: &str = "Your phone's files are not shared with the terminal.";
pub const ALLOW: &str = "Allow";
pub const FILES_ON: &str = "New sessions can use /sdcard";
pub const OPEN: &str = "Open";
pub const SETUP_TITLE: &str = "Aureo Terminal";
pub const SETUP_TEXT: &str = "A complete command line inside Aureo. It is optional and set up once; you choose what is added to it.";
pub const POINT_SHELL: &str = "Install and use anything from apt, pip and npm, like on a computer";
pub const POINT_RUN: &str = "In Swift, Aureo builds, tests and serves your apps with it";
pub const POINT_SAFE: &str = "Everything stays inside the app and goes when you clear its data";
pub const SET_UP: &str = "Set up";
pub const TRY_AGAIN: &str = "Try again";
pub const SETUP_SIZE: &str = "Downloads about 60 MB and uses about 200 MB of storage. Languages and tools are added only when you want them.";
pub const SETUP_LEAVE: &str = "This takes a minute or two. You can use the app meanwhile.";
pub const STEP_FETCH: &str = "Download";
pub const STEP_UNPACK: &str = "Unpack";
pub const STEP_TOOLS: &str = "Connect to the package store";
pub const REMOVING: &str = "Removing the terminal";

pub const MARKET: &str = "Market";
pub const MARKET_FIND: &str = "Search the Market";
pub const LANGUAGES: &str = "Languages";
pub const FRAMEWORKS: &str = "Frameworks";
pub const DATA: &str = "Data";
pub const TOOLS: &str = "Tools";
pub const DEPLOY: &str = "Deploy";
pub const PACKAGES: &str = "Packages";
pub const ALL: &str = "All";
pub const ADDED: &str = "Added";
pub const IN_USE: &str = "On";
pub const TURN_ON: &str = "Turn on";
pub const SKILLS: &str = "Skills";
pub const SKILLS_HINT: &str =
    "Know-how that is used by itself when a request fits. Also as a command: /react";
pub const CONNECTIONS: &str = "Connections";
pub const CONNECTIONS_HINT: &str = "Services whose tools and knowledge the coding agent may use";
pub const STARTERS: &str = "Starters";
pub const STARTERS_HINT: &str = "A new project with a good first request, ready to change and send";
pub const START: &str = "Start";
pub const MANAGE: &str = "Manage";
pub const SEE_ALL: &str = "See all";
pub const WAITING: &str = "Waiting";
pub const SETTING_UP: &str = "Setting up the terminal first";
pub const TERMINAL_HINT: &str =
    "Languages and tools are added to Aureo's own terminal. It is set up by itself the first time.";
pub const NOTHING_ADDED: &str =
    "Nothing added yet. Everything here is optional; add what you need, when you need it.";
pub const ADD: &str = "Add";
pub const ADDING: &str = "Adding";
pub const REMOVE: &str = "Remove";
pub const REMOVE_SURE: &str = "Sure?";
pub const REMOVING_ONE: &str = "Removing";
pub const FAILED: &str = "Failed";
pub const IS_READY: &str = "is ready";
pub const BY_HAND: &str = "The same from the command line:";
pub const STORAGE: &str = "Storage used";
pub const STORAGE_HINT: &str =
    "Removing it deletes the terminal with every file and sign-in in it.";
pub const OPEN_SOURCE: &str = "Open source";
pub const OPEN_SOURCE_LIST: [(&str, &str, &str); 18] = [
    (
        "Aureo",
        "GPL-3.0-or-later, source code",
        "https://github.com/mukeshjena/Aureo",
    ),
    (
        "PRoot (Termux)",
        "GPL-2.0",
        "https://github.com/termux/proot",
    ),
    ("talloc", "LGPL-3.0", "https://talloc.samba.org"),
    (
        "libandroid-shmem",
        "BSD-3-Clause",
        "https://github.com/termux/libandroid-shmem",
    ),
    (
        "Ubuntu Base",
        "Canonical and package licences",
        "https://cdimage.ubuntu.com/ubuntu-base/",
    ),
    ("xterm.js", "MIT", "https://xtermjs.org"),
    ("Mermaid", "MIT", "https://mermaid.js.org"),
    ("Chart.js", "MIT", "https://www.chartjs.org"),
    ("Lucide icons", "ISC / MIT", "https://lucide.dev"),
    ("Dioxus", "MIT / Apache-2.0", "https://dioxuslabs.com"),
    (
        "sherpa-onnx",
        "Apache-2.0",
        "https://github.com/k2-fsa/sherpa-onnx",
    ),
    (
        "ZipVoice",
        "Apache-2.0",
        "https://github.com/k2-fsa/ZipVoice",
    ),
    (
        "Pocket TTS Hindi (Saryps Labs), adapted",
        "CC-BY-4.0",
        "https://huggingface.co/saryps-labs/pocket-tts-hindi",
    ),
    (
        "eSpeak NG",
        "GPL-3.0",
        "https://github.com/espeak-ng/espeak-ng",
    ),
    (
        "ONNX Runtime",
        "MIT",
        "https://github.com/microsoft/onnxruntime",
    ),
    ("Vocos", "MIT", "https://github.com/gemelo-ai/vocos"),
    (
        "Inter, Source Serif 4, Archivo, JetBrains Mono",
        "OFL-1.1",
        "https://openfontlicense.org",
    ),
    (
        "All licences",
        "Every part of the app, with its licence",
        "https://github.com/mukeshjena/Aureo/blob/main/THIRD_PARTY_NOTICES.md",
    ),
];
