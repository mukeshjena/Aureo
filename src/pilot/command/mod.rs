//! The line commands a model writes.

mod describe;
mod extra;
pub mod instant;
pub mod parse;
pub mod plain;
#[cfg(test)]
mod tests;

pub use describe::{label, saved};
pub use extra::{App, Device};
pub use parse::{parse_line, Line};

use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    pub fn word(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// Where to tap or hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spot {
    Item(u32),
    At(i32, i32),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Command {
    Tap(Spot),
    Hold(Spot),
    Type {
        n: Option<u32>,
        text: String,
    },
    Enter,
    Scroll {
        dir: Dir,
        n: Option<u32>,
    },
    Swipe(Dir),
    SwipeAt([i32; 4]),
    /// back, home, recents, notifications, quick, lock or screenshot.
    Key(&'static str),
    Open(String),
    Link(String),
    Call(String),
    Sms {
        who: String,
        text: String,
    },
    Whatsapp {
        who: String,
        text: String,
    },
    Play {
        query: String,
        app: Option<String>,
    },
    /// play, pause, next, previous or stop.
    Media(&'static str),
    VolumeTo(u8),
    /// up, down or mute.
    Volume(&'static str),
    Torch(bool),
    Alarm {
        hour: u8,
        minute: u8,
        label: String,
    },
    Timer {
        seconds: u32,
        label: String,
    },
    /// `at` is year, month, day, hour and minute on the phone's clock.
    Event {
        title: String,
        at: (i64, u32, u32, u32, u32),
        minutes: u32,
    },
    Navigate(String),
    Search(String),
    Settings(&'static str),
    /// photo, selfie or video.
    Camera(&'static str),
    Shutter,
    Copy(String),
    Wait(u64),
    Look,
    Say(String),
    Ask {
        question: String,
        options: Vec<String>,
    },
    Note(String),
    /// A longer answer for the screen, in Markdown.
    Write(String),
    Done(String),
    Fail(String),
    /// Scroll until this text is on the screen.
    Seek(String),
    /// Done inside the app, in the background.
    App(App),
    /// More that Android does directly.
    Device(Device),
}

/// Places on a picture are counted from 0 to this, whatever its size is.
const PLACES: i32 = 1000;

impl Command {
    /// The item number it names.
    pub fn number(&self) -> Option<u32> {
        match self {
            Self::Tap(Spot::Item(n)) | Self::Hold(Spot::Item(n)) => Some(*n),
            Self::Type { n, .. } | Self::Scroll { n, .. } => *n,
            _ => None,
        }
    }

    /// The same command for another item number.
    pub fn renumbered(&self, to: u32) -> Self {
        let mut c = self.clone();
        match &mut c {
            Self::Tap(Spot::Item(n)) | Self::Hold(Spot::Item(n)) => *n = to,
            Self::Type { n, .. } | Self::Scroll { n, .. } => *n = Some(to),
            _ => {}
        }
        c
    }

    /// Points at a place on a picture, in thousandths of its width and height.
    pub fn points(&self) -> bool {
        matches!(
            self,
            Self::Tap(Spot::At(..)) | Self::Hold(Spot::At(..)) | Self::SwipeAt(_)
        )
    }

    /// The same command with a place on a picture turned into pixels of the screen.
    pub fn placed(&self, (w, h): (i32, i32)) -> Self {
        let mut c = self.clone();
        let place = |x: &mut i32, y: &mut i32| {
            // Beyond a thousand they can only be pixels already.
            if *x <= PLACES && *y <= PLACES {
                *x = (*x * w / PLACES).clamp(0, (w - 1).max(0));
                *y = (*y * h / PLACES).clamp(0, (h - 1).max(0));
            }
        };
        match &mut c {
            Self::Tap(Spot::At(x, y)) | Self::Hold(Spot::At(x, y)) => place(x, y),
            Self::SwipeAt([x1, y1, x2, y2]) if (*x1).max(*x2).max(*y1).max(*y2) <= PLACES => {
                place(x1, y1);
                place(x2, y2);
            }
            _ => {}
        }
        c
    }

    /// Works on what is on the screen, so it must be judged against a fresh one.
    pub fn touches_screen(&self) -> bool {
        matches!(
            self,
            Self::Tap(_)
                | Self::Hold(_)
                | Self::Type { .. }
                | Self::Enter
                | Self::Scroll { .. }
                | Self::Swipe(_)
                | Self::SwipeAt(_)
                | Self::Shutter
        )
    }

    /// What it leaves behind on the phone, for things that are wanted only once. The label
    /// is left out: the same alarm under another name is still the same alarm.
    pub fn leaves(&self) -> Option<String> {
        match self {
            Self::Alarm { hour, minute, .. } => Some(format!("alarm {hour}:{minute}")),
            Self::Timer { seconds, .. } => Some(format!("timer {seconds}")),
            Self::Event { title, at, .. } => Some(format!("event {at:?} {}", title.to_lowercase())),
            _ => None,
        }
    }

    /// Leads to another screen, so numbers from before it mean nothing afterwards.
    pub fn changes_a_lot(&self) -> bool {
        matches!(
            self,
            Self::Enter
                | Self::Key(_)
                | Self::Open(_)
                | Self::Link(_)
                | Self::Call(_)
                | Self::Sms { .. }
                | Self::Whatsapp { .. }
                | Self::Play { .. }
                | Self::Navigate(_)
                | Self::Search(_)
                | Self::Settings(_)
                | Self::Camera(_)
        ) || matches!(self, Self::Device(d) if d.changes_a_lot())
    }

    /// Needs to see or touch the screen, so it cannot be done without the accessibility
    /// service. The others are asked of Android itself.
    pub fn needs_service(&self) -> bool {
        self.touches_screen()
            || matches!(
                self,
                Self::Key(_)
                    | Self::Look
                    | Self::Seek(_)
                    | Self::App(App::ReadScreen)
                    | Self::Device(Device::Sweep)
            )
    }

    /// Uses what is on the screen or puts something else there, so only one task at a time
    /// can do it.
    pub fn needs_the_phone(&self) -> bool {
        self.needs_service()
            || self.changes_a_lot()
            || matches!(
                self,
                Self::App(App::Show | App::Chat(_) | App::Page(_)) | Self::Event { .. }
            )
    }

    /// Begins something to listen to, or takes the microphone for itself.
    pub fn is_heard(&self) -> bool {
        matches!(
            self,
            Self::Play { .. } | Self::Media("play") | Self::Call(_) | Self::Camera("video")
        )
    }

    /// Small things that disturb nothing else, so they are done even while a task goes on.
    pub fn is_aside(&self) -> bool {
        matches!(
            self,
            Self::Torch(_)
                | Self::Volume(_)
                | Self::VolumeTo(_)
                | Self::Media(_)
                | Self::Timer { .. }
                | Self::Alarm { .. }
                | Self::Device(Device::Bright(_) | Device::BrightBy(_))
                | Self::Device(Device::Ringer(_) | Device::Quiet(_) | Device::Rotate(_))
                | Self::App(App::Status | App::Halt | App::Tell(_))
                | Self::Done(_)
        )
    }

    /// Data for the `act` operation; `None` for commands the brain does itself.
    /// `size` is the screen's width and height; `offset` the phone's seconds east of UTC.
    pub fn act(&self, size: (i32, i32), offset: impl Fn(i64) -> i64) -> Option<Value> {
        let spot = |verb: &str, s: Spot| match s {
            Spot::Item(n) => json!({"do": verb, "n": n}),
            Spot::At(x, y) => json!({"do": verb, "x": x, "y": y}),
        };
        let swipe = |[x1, y1, x2, y2]: [i32; 4]| json!({"do": "swipe", "x1": x1, "y1": y1, "x2": x2, "y2": y2, "ms": 300});
        let mut v = match self {
            Self::Tap(s) => spot("tap", *s),
            Self::Hold(s) => spot("hold", *s),
            Self::Type { text, .. } => json!({"do": "type", "text": text}),
            Self::Enter => json!({"do": "enter"}),
            Self::Scroll { dir, .. } => json!({"do": "scroll", "dir": dir.word()}),
            Self::Swipe(dir) => swipe(across(*dir, size)),
            Self::SwipeAt(at) => swipe(*at),
            Self::Key(name) => json!({"do": "key", "name": name}),
            Self::Open(name) => json!({"do": "open", "name": name}),
            Self::Link(url) => json!({"do": "link", "url": url}),
            Self::Call(who) => json!({"do": "call", "who": who}),
            Self::Sms { who, text } => {
                json!({"do": "text", "who": who, "text": text, "app": "sms"})
            }
            Self::Whatsapp { who, text } => {
                json!({"do": "text", "who": who, "text": text, "app": "whatsapp"})
            }
            Self::Play { query, app: None } => json!({"do": "play", "query": query}),
            Self::Play {
                query,
                app: Some(app),
            } => json!({"do": "play", "query": query, "app": app}),
            Self::Media(what) => json!({"do": "media", "what": what}),
            Self::VolumeTo(to) => json!({"do": "volume", "to": to}),
            Self::Volume(dir) => json!({"do": "volume", "dir": dir}),
            Self::Torch(on) => json!({"do": "torch", "on": on}),
            Self::Alarm {
                hour,
                minute,
                label,
            } => json!({"do": "alarm", "hour": hour, "minute": minute, "label": label}),
            Self::Timer { seconds, label } => {
                json!({"do": "timer", "seconds": seconds, "label": label})
            }
            Self::Event { title, at, minutes } => {
                let (year, month, day, hour, minute) = *at;
                let local = days_from_civil(year, month, day) * 86_400
                    + i64::from(hour * 3600 + minute * 60);
                // The offset at about that moment, so summer time is counted.
                let start = (local - offset(local * 1000)) * 1000;
                json!({"do": "event", "title": title, "start": start, "minutes": minutes})
            }
            Self::Navigate(to) => json!({"do": "navigate", "to": to}),
            Self::Search(query) => json!({"do": "search", "query": query}),
            Self::Settings(page) => json!({"do": "settings", "page": page}),
            Self::Camera(mode) => json!({"do": "camera", "mode": mode}),
            Self::Shutter => json!({"do": "shutter"}),
            Self::Copy(text) => json!({"do": "copy", "text": text}),
            Self::Device(d) => d.act(),
            Self::Wait(_)
            | Self::Look
            | Self::Say(_)
            | Self::Ask { .. }
            | Self::Note(_)
            | Self::Write(_)
            | Self::Done(_)
            | Self::Seek(_)
            | Self::App(_)
            | Self::Fail(_) => return None,
        };
        if let Some(n) = self.number() {
            v["n"] = json!(n);
        }
        Some(v)
    }
}

/// A swipe through the middle of the screen; the finger moves the way the word says.
fn across(dir: Dir, (w, h): (i32, i32)) -> [i32; 4] {
    let (w, h) = (w.max(100), h.max(100));
    let (x, y) = (w / 2, h / 2);
    let (dx, dy) = (w * 35 / 100, h * 25 / 100);
    match dir {
        Dir::Up => [x, y + dy, x, y - dy],
        Dir::Down => [x, y - dy, x, y + dy],
        Dir::Left => [x + dx, y, x - dx, y],
        Dir::Right => [x - dx, y, x + dx, y],
    }
}

/// Days since 1970-01-01 of a calendar date.
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from((month + 9) % 12);
    let doy = (153 * m + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The calendar date `days` after 1970-01-01.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let month = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}
