//! These commands in words for people.

use super::{App, Device};
use crate::config::pilot_strings as text;
use crate::pilot::command::describe::{quoted, short};
use crate::storage::repos::routines::clock;

pub fn app_label(app: &App) -> String {
    match app {
        App::Find(query) => quoted(text::LOOKED_UP, query),
        App::Read(url) => format!("{} {}", text::READ, crate::online::content::site(url)),
        App::ReadScreen => text::READ_SCREEN.into(),
        App::Projects => text::LISTED_PROJECTS.into(),
        App::Code { project, .. } => format!("{} {}", text::GAVE_WORK, short(project)),
        App::Status => text::CHECKED_WORK.into(),
        App::Tell(words) => quoted(text::TOLD_WORK, words),
        App::Halt => text::HALTED_WORK.into(),
        App::Show => text::SHOWED_WORK.into(),
        App::Run { line, .. } => quoted(text::ASKED_TO_RUN, line),
        App::Make(what) => quoted(text::ASKED_TO_MAKE, what),
        App::Routines => text::LISTED_ROUTINES.into(),
        App::Routine { name, at, cue, .. } => {
            let when = at.map_or_else(|| (*cue).to_string(), clock);
            format!("{} {}, {when}", text::SAVED_ROUTINE, short(name))
        }
        App::Inbox => text::READ_INBOX.into(),
        App::Answer { who, .. } => format!("{} {}", text::ANSWERED, short(who)),
        App::DropRoutine(name) => format!("{} {}", text::DROPPED_ROUTINE, short(name)),
        App::Chat(question) => quoted(text::STARTED_CHAT, question),
        App::Later(_) | App::Beside(_) | App::Forward => text::PUT_OFF.into(),
        App::Page(_) => text::OPENED_PAGE.into(),
    }
}

pub fn device_label(device: &Device) -> String {
    let with = |a: &str, b: &str| format!("{a} {}", short(b));
    match device {
        Device::Bright(to) => format!("{} {to}", text::BRIGHTNESS),
        Device::BrightBy(dir) => with(text::BRIGHTNESS, dir),
        Device::Ringer("silent") => text::RINGER_SILENT.into(),
        Device::Ringer("vibrate") => text::RINGER_VIBRATE.into(),
        Device::Ringer(_) => text::RINGER_NORMAL.into(),
        Device::Quiet(true) => text::DND_ON.into(),
        Device::Quiet(false) => text::DND_OFF.into(),
        Device::Rotate("auto") => text::ROTATE_AUTO.into(),
        Device::Rotate(way) => with(text::ROTATE, way),
        Device::Contact(name) => with(text::SHOWED_CONTACT, name),
        Device::Way { to, .. } => with(text::NAVIGATE, to),
        Device::Map(place) => with(text::SHOWED_MAP, place),
        Device::Share(_) => text::SHARED.into(),
        Device::Sweep => text::SWEPT.into(),
    }
}
