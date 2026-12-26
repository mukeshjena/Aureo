//! Commands beyond the fingers: what the app does by itself while the screen stays as it is,
//! and more that Android can be asked for directly.

mod label;
mod parse;
#[cfg(test)]
mod tests;

pub use label::{app_label, device_label};
pub use parse::command;

use serde_json::{json, Value};

/// When a routine runs, as days of the week from Monday on, one bit each.
pub type Days = u8;

/// Done inside the app. None of these touches what is on the phone's screen, apart from
/// `Show` and `Page`, which bring Aureo itself to the front.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum App {
    /// Search the web in the background.
    Find(String),
    /// Read a web page in the background.
    Read(String),
    /// Read all text of what is open on the phone, also what is further down.
    ReadScreen,
    Projects,
    /// Give a coding task to the agent, in a project that may be new.
    Code {
        project: String,
        task: String,
    },
    /// How the work in the background stands.
    Status,
    /// Something to add to the work that goes on.
    Tell(String),
    /// Stop the work that goes on.
    Halt,
    /// Open the newest work, or what it made.
    Show,
    /// Have the agent run a command in a project.
    Run {
        line: String,
        project: Option<String>,
    },
    /// Have a file made: a document, a table, a picture.
    Make(String),
    Routines,
    Routine {
        name: String,
        /// Minutes after midnight, or what else starts it.
        at: Option<u16>,
        cue: &'static str,
        days: Days,
        request: String,
    },
    DropRoutine(String),
    /// Read the notifications that are there.
    Inbox,
    /// Answer one of them, by its number and the name on it.
    Answer {
        n: usize,
        who: String,
        text: String,
    },
    /// Begin a chat with a question.
    Chat(String),
    /// Open a page of the app.
    Page(&'static str),
    /// Words of the person that are a wish of their own, for after the task.
    Later(Option<String>),
    /// The same for a question that can be seen to at once, beside the task.
    Beside(Option<String>),
    /// The words belong to the task this one stands beside.
    Forward,
}

/// Asked of Android directly, like the commands of the first list.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Device {
    /// Percent.
    Bright(u8),
    /// up, down or auto.
    BrightBy(&'static str),
    /// normal, vibrate or silent.
    Ringer(&'static str),
    /// Do not disturb.
    Quiet(bool),
    /// auto, portrait or landscape.
    Rotate(&'static str),
    /// Shows a person's card in the contacts.
    Contact(String),
    /// Directions; `by` is drive, walk, bike or transit.
    Way { to: String, by: &'static str },
    /// Shows a place or places of a kind on the map.
    Map(String),
    /// Opens the share sheet with a text.
    Share(String),
    /// Closes all recent apps.
    Sweep,
}

impl Device {
    /// Leads to another screen.
    pub fn changes_a_lot(&self) -> bool {
        matches!(
            self,
            Self::Contact(_) | Self::Way { .. } | Self::Map(_) | Self::Share(_) | Self::Sweep
        )
    }

    /// Data for the `act` operation.
    pub fn act(&self) -> Value {
        match self {
            Self::Bright(to) => json!({"do": "brightness", "to": to}),
            Self::BrightBy(dir) => json!({"do": "brightness", "dir": dir}),
            Self::Ringer(mode) => json!({"do": "ringer", "name": mode}),
            Self::Quiet(on) => json!({"do": "dnd", "on": on}),
            Self::Rotate(way) => json!({"do": "rotate", "name": way}),
            Self::Contact(name) => json!({"do": "contact", "who": name}),
            Self::Way { to, by } => json!({"do": "way", "to": to, "by": by}),
            Self::Map(place) => json!({"do": "map", "to": place}),
            Self::Share(text) => json!({"do": "share", "text": text}),
            Self::Sweep => json!({"do": "sweep"}),
        }
    }
}
