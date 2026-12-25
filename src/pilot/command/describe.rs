//! What a command did, in words for people.

use super::extra::{app_label, device_label};
use super::{Command, Spot};
use crate::config::pilot_strings as text;
use crate::pilot::hands::Screen;

/// Longest quoted piece in a step.
const SHOWN: usize = 40;

pub(super) fn short(s: &str) -> String {
    let line = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= SHOWN {
        return line;
    }
    let cut: String = line.chars().take(SHOWN).collect();
    format!("{cut}\u{2026}")
}

pub(super) fn quoted(verb: &str, what: &str) -> String {
    format!("{verb} \u{201c}{}\u{201d}", short(what))
}

fn target(spot: Spot, screen: Option<&Screen>) -> Option<String> {
    let Spot::Item(n) = spot else { return None };
    let item = screen?.items.iter().find(|i| i.n == n)?;
    (!item.text.trim().is_empty()).then(|| item.text.clone())
}

fn touched(verb: &str, spot: Spot, screen: Option<&Screen>) -> String {
    match target(spot, screen) {
        Some(label) => quoted(verb, &label),
        None => format!("{verb} {}", text::THE_SCREEN),
    }
}

/// A step as shown while it happens; `screen` names what was tapped.
pub fn label(command: &Command, screen: Option<&Screen>) -> String {
    let with = |a: &str, b: &str| format!("{a} {}", short(b));
    match command {
        Command::Tap(s) => touched(text::TAPPED, *s, screen),
        Command::Hold(s) => touched(text::HELD, *s, screen),
        Command::Type { text: words, .. } => quoted(text::TYPED, words),
        Command::Enter => text::PRESSED_ENTER.into(),
        Command::Scroll { dir, .. } => with(text::SCROLLED, dir.word()),
        Command::Swipe(dir) => with(text::SWIPED, dir.word()),
        Command::SwipeAt(_) => text::SWIPED.into(),
        Command::Key(name) => with(text::PRESSED, name),
        Command::Open(name) => with(text::OPENED, name),
        Command::Link(_) => text::OPENED_LINK.into(),
        Command::Call(who) => with(text::CALLED, who),
        Command::Sms { who, .. } => with(text::WROTE_SMS, who),
        Command::Whatsapp { who, .. } => with(text::WROTE_WHATSAPP, who),
        Command::Play { query, .. } => quoted(text::PLAYED, query),
        Command::Media(what) => with(text::MEDIA, what),
        Command::VolumeTo(to) => with(text::VOLUME, &to.to_string()),
        Command::Volume(dir) => with(text::VOLUME, dir),
        Command::Torch(true) => text::TORCH_ON.into(),
        Command::Torch(false) => text::TORCH_OFF.into(),
        Command::Alarm { hour, minute, .. } => {
            format!("{} {hour:02}:{minute:02}", text::SET_ALARM)
        }
        Command::Timer { seconds, .. } => {
            let (m, s) = (seconds / 60, seconds % 60);
            format!("{} {m}:{s:02}", text::SET_TIMER)
        }
        Command::Event { title, .. } => quoted(text::ADDED_EVENT, title),
        Command::Navigate(to) => with(text::NAVIGATE, to),
        Command::Search(query) => quoted(text::SEARCHED, query),
        Command::Settings(_) => text::SETTINGS.into(),
        Command::Camera(_) => text::CAMERA.into(),
        Command::Shutter => text::SHUTTER.into(),
        Command::Copy(_) => text::COPIED.into(),
        Command::Wait(_) => text::WAITED.into(),
        Command::Look => text::LOOKED.into(),
        Command::Say(s) | Command::Note(s) | Command::Done(s) | Command::Fail(s) => short(s),
        Command::Ask { question, .. } => short(question),
        Command::Write(_) => text::WROTE.into(),
        Command::Seek(what) => quoted(text::SOUGHT, what),
        Command::App(app) => app_label(app),
        Command::Device(device) => device_label(device),
    }
}

/// The step as kept in the history: nothing that was read off the screen.
pub fn saved(command: &Command) -> String {
    let words = label(command, None);
    if crate::pilot::gate::tells_a_secret(&words) {
        text::PRIVATE.into()
    } else {
        words
    }
}
