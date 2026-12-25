//! Reads one line of a model's reply. Small slips are forgiven; anything unclear is not guessed.

use super::{extra, Command, Dir, Spot};

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// Empty, or decoration such as a code fence.
    Skip,
    Command(Command),
    Unknown(String),
}

/// The longest wait a line can ask for, in milliseconds.
const MAX_WAIT: u64 = 10_000;
/// Words an app or a person's name may have when written without quotes.
const NAME_WORDS: usize = 5;

/// The line without list markers, fences, bold marks and curly quotes.
pub fn clean(line: &str) -> String {
    let mut s: String = line
        .chars()
        .map(|c| match c {
            '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{ab}' | '\u{bb}' => '"',
            '\u{2018}' | '\u{2019}' => '\'',
            c => c,
        })
        .collect::<String>()
        .trim()
        .to_string();
    loop {
        let before = s.len();
        for mark in ["- ", "* ", "\u{2022} ", "> "] {
            if let Some(rest) = s.strip_prefix(mark) {
                s = rest.trim_start().to_string();
            }
        }
        let digits = s.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 {
            let rest = &s[digits..];
            if let Some(rest) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
                s = rest.trim_start().to_string();
            }
        }
        for wrap in ["**", "`"] {
            if !s.starts_with("```")
                && s.len() > wrap.len() * 2
                && s.starts_with(wrap)
                && s.ends_with(wrap)
            {
                s = s[wrap.len()..s.len() - wrap.len()].trim().to_string();
            }
        }
        if s.len() == before {
            return s;
        }
    }
}

pub fn parse_line(line: &str) -> Line {
    let s = clean(line);
    if s.is_empty() || s.starts_with("```") || s.starts_with("//") || s == "---" {
        return Line::Skip;
    }
    let end = s
        .find(|c: char| !c.is_ascii_alphabetic() && c != '_')
        .unwrap_or(s.len());
    let verb = s[..end].to_ascii_lowercase();
    let mut rest = s[end..].trim_start_matches([':', ' ', '\t']).trim();
    // A call written like a function: tap(5), open("Maps").
    if s[end..].starts_with('(') && rest.ends_with(')') {
        rest = rest[1..rest.len() - 1].trim();
    }
    // The newer list first: it takes only what is written exactly, and leaves the rest.
    match extra::command(&verb, rest).or_else(|| command(&verb, rest)) {
        Some(c) => Line::Command(c),
        None => Line::Unknown(s),
    }
}

/// One word or quoted string from the start, and what follows it.
pub(super) fn token(s: &str) -> Option<(String, bool, &str)> {
    let s = s.trim_start_matches([' ', ',', '\t']);
    let first = s.chars().next()?;
    if first == '"' || first == '\'' {
        let mut out = String::new();
        let mut chars = s.char_indices().skip(1).peekable();
        while let Some((i, c)) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some((_, 'n')) => out.push('\n'),
                    Some((_, other)) => out.push(other),
                    None => {}
                }
            } else if c == first
                // An apostrophe inside a word does not end a single-quoted string.
                && (first == '"' || chars.peek().is_none_or(|(_, n)| !n.is_alphanumeric()))
            {
                return Some((out, true, &s[i + 1..]));
            } else {
                out.push(c);
            }
        }
        return Some((out, true, ""));
    }
    let end = s.find([' ', '\t']).unwrap_or(s.len());
    Some((s[..end].trim_end_matches(',').to_string(), false, &s[end..]))
}

/// The whole remainder as one text: from the opening quote to the last one, or as it stands.
pub(super) fn whole(s: &str) -> Option<String> {
    let s = s.trim();
    let quoted = s.len() > 1
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')));
    let body = if quoted {
        &s[1..s.len() - 1]
    } else {
        // A quote that was never closed.
        s.strip_prefix('"').unwrap_or(s)
    };
    let text = body
        .replace("\\n", "\n")
        .replace("\\\"", "\"")
        .replace("\\'", "'");
    (!text.trim().is_empty()).then_some(text)
}

/// A name, quoted or not; unquoted it must be short, so a sentence is not taken for one.
fn name(s: &str) -> Option<String> {
    if s.starts_with('"') || s.starts_with('\'') {
        return whole(s);
    }
    let s = s.trim_end_matches(['.', '!']);
    (s.split_whitespace().count() <= NAME_WORDS)
        .then(|| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// The person and the words of a message.
fn who_text(rest: &str) -> Option<(String, String)> {
    let (who, text) = if rest.starts_with('"') || rest.starts_with('\'') {
        let (who, _, after) = token(rest)?;
        (who, whole(after.trim_start_matches([' ', ',', ':']))?)
    } else if let Some(at) = rest.find('"') {
        (
            rest[..at].trim().trim_end_matches([':', ',']).to_string(),
            whole(&rest[at..])?,
        )
    } else {
        let (who, after) = rest.split_once(' ')?;
        (who.trim_end_matches([':', ',']).to_string(), whole(after)?)
    };
    (!who.is_empty() && who.split_whitespace().count() <= NAME_WORDS).then_some((who, text))
}

/// `#5`, `5`, `[5]` or `item 5`; `true` when it was marked as an item.
fn number(s: &str) -> Option<(u32, bool, &str)> {
    let (mut word, quoted, mut rest) = token(s)?;
    if quoted {
        return None;
    }
    let mut marked = false;
    if word.eq_ignore_ascii_case("item") || word == "#" {
        (word, _, rest) = token(rest)?;
        marked = true;
    }
    marked |= word.starts_with(['#', '[']);
    let digits = word
        .trim_start_matches(['#', '['])
        .trim_end_matches([']', '.', ':', ',']);
    Some((digits.parse().ok()?, marked, rest))
}

/// Whole numbers written with spaces or commas between them.
fn numbers(s: &str) -> Option<Vec<i32>> {
    s.split([' ', ',', '(', ')'])
        .filter(|w| !w.is_empty())
        .map(|w| w.trim_start_matches(['x', 'y', '=']).parse().ok())
        .collect()
}

fn spot(rest: &str) -> Option<Spot> {
    if !rest.starts_with(['#', '[']) {
        if let Some(n) = numbers(rest).filter(|n| n.len() == 2) {
            return Some(Spot::At(n[0], n[1]));
        }
    }
    let (n, _, after) = number(rest)?;
    let after = after.trim();
    // Only a label of the item may follow, as in: tap #5 "Send".
    let label = after.is_empty() || after.starts_with(['"', '\'', '(', '-', '#']);
    label.then_some(Spot::Item(n))
}

fn typed(rest: &str) -> Option<Command> {
    if rest.starts_with('"') || rest.starts_with('\'') {
        return Some(Command::Type {
            n: None,
            text: whole(rest)?,
        });
    }
    if let Some((n, marked, after)) = number(rest) {
        let after = after.trim();
        // A bare number is an item only when the words follow in quotes.
        if (marked && !after.is_empty()) || after.starts_with(['"', '\'']) {
            return Some(Command::Type {
                n: Some(n),
                text: whole(after)?,
            });
        }
    }
    Some(Command::Type {
        n: None,
        text: whole(rest)?,
    })
}

fn dir(word: &str) -> Option<Dir> {
    match word.to_ascii_lowercase().as_str() {
        "up" => Some(Dir::Up),
        "down" => Some(Dir::Down),
        "left" => Some(Dir::Left),
        "right" => Some(Dir::Right),
        _ => None,
    }
}

pub(super) fn one_of(word: &str, words: &[&'static str]) -> Option<&'static str> {
    let word = word.trim().trim_matches(['"', '\'', '.']).to_lowercase();
    words.iter().find(|w| **w == word).copied()
}

/// `07:30`, `7:30 pm` or `19.30`.
fn clock(s: &str, after: &str) -> Option<(u8, u8, bool)> {
    let lower = s.to_ascii_lowercase();
    let next = after.trim_start().to_ascii_lowercase();
    let said = |m: &str| lower.ends_with(m) || next.starts_with(m);
    let (am, pm) = (said("am"), said("pm"));
    let digits = lower.trim_end_matches("am").trim_end_matches("pm").trim();
    let (h, m) = digits.split_once([':', '.']).unwrap_or((digits, "0"));
    let (mut h, m): (u8, u8) = (h.parse().ok()?, m.parse().ok()?);
    if (am || pm) && h == 12 {
        h = 0;
    }
    if pm {
        h = h.checked_add(12)?;
    }
    let used_next = next.starts_with("am") || next.starts_with("pm");
    (h < 24 && m < 60).then_some((h, m, used_next))
}

/// `10m`, `90s`, `1h30m` or `10 minutes`; a bare number means minutes.
fn duration(rest: &str) -> Option<(u32, &str)> {
    let mut total = 0u32;
    let mut rest = rest.trim();
    loop {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            break;
        }
        let amount: u32 = rest[..digits].parse().ok()?;
        let after = rest[digits..].trim_start();
        let letters = after
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(after.len());
        let unit = match after[..letters].to_ascii_lowercase().as_str() {
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
            "s" | "sec" | "secs" | "second" | "seconds" => 1,
            "m" | "min" | "mins" | "minute" | "minutes" | "" => 60,
            _ => return None,
        };
        total = total.checked_add(amount.checked_mul(unit)?)?;
        rest = after[letters..].trim_start();
    }
    (total > 0 && total <= 86_400).then_some((total, rest))
}

fn event(rest: &str) -> Option<Command> {
    let (title, quoted, after) = token(rest)?;
    let (when, when_quoted, after) = token(after)?;
    let (date, time, after) = if when_quoted {
        let (d, t) = when.split_once([' ', 'T'])?;
        (d.to_string(), t.to_string(), after)
    } else if let Some((d, t)) = when.split_once('T') {
        (d.to_string(), t.to_string(), after)
    } else {
        let (t, _, after) = token(after)?;
        (when, t, after)
    };
    let mut d = date.split('-').map(str::parse::<i64>);
    let (y, mo, day) = (d.next()?.ok()?, d.next()?.ok()?, d.next()?.ok()?);
    let (h, mi, _) = clock(&time, "")?;
    let ok = (1970..3000).contains(&y) && (1..=12).contains(&mo) && (1..=31).contains(&day);
    let minutes = token(after)
        .and_then(|(m, ..)| m.parse().ok())
        .unwrap_or(60);
    (quoted && ok).then_some(Command::Event {
        title,
        at: (y, mo as u32, day as u32, u32::from(h), u32::from(mi)),
        minutes,
    })
}

fn ask(rest: &str) -> Option<Command> {
    if !rest.starts_with(['"', '\'']) {
        return Some(Command::Ask {
            question: whole(rest)?,
            options: Vec::new(),
        });
    }
    let (question, _, mut after) = token(rest)?;
    let mut options = Vec::new();
    while let Some((option, quoted, next)) = token(after.trim_start_matches([' ', '[', '|', '/'])) {
        let option = option.trim_end_matches(']').to_string();
        if quoted && !option.is_empty() {
            options.push(option);
        }
        after = next;
    }
    (!question.is_empty()).then_some(Command::Ask { question, options })
}

fn command(verb: &str, rest: &str) -> Option<Command> {
    let bare = |c: Command| rest.trim_matches(['.', ' ']).is_empty().then_some(c);
    let first = rest.split_whitespace().next().unwrap_or_default();
    Some(match verb {
        "tap" | "click" => Command::Tap(spot(rest)?),
        "hold" | "longpress" | "long_press" => Command::Hold(spot(rest)?),
        "type" => typed(rest)?,
        "enter" => bare(Command::Enter)?,
        "scroll" if rest.starts_with("to \"") => Command::Seek(whole(&rest[3..])?),
        "scroll" => {
            let (d, _, after) = token(rest)?;
            let n = match after.trim().trim_end_matches('.') {
                "" => None,
                more => Some(number(more).filter(|(_, _, r)| r.trim().is_empty())?.0),
            };
            Command::Scroll { dir: dir(&d)?, n }
        }
        "swipe" => match numbers(rest) {
            Some(n) if n.len() == 4 => Command::SwipeAt([n[0], n[1], n[2], n[3]]),
            _ => Command::Swipe(dir(rest.trim_end_matches('.'))?),
        },
        "press" => Command::Key(one_of(
            rest,
            &[
                "back",
                "home",
                "recents",
                "notifications",
                "quick",
                "lock",
                "screenshot",
            ],
        )?),
        "back" => bare(Command::Key("back"))?,
        "home" => bare(Command::Key("home"))?,
        "open" => {
            let target = whole(rest)?;
            let lower = target.to_lowercase();
            let link = ["http://", "https://", "geo:", "tel:", "mailto:"]
                .iter()
                .any(|p| lower.starts_with(p));
            let site = !target.contains(' ')
                && (lower.starts_with("www.")
                    || [".com", ".org", ".net", ".in", ".io"]
                        .iter()
                        .any(|e| lower.ends_with(e) || lower.contains(&format!("{e}/"))));
            if link {
                Command::Link(target)
            } else if site {
                Command::Link(format!("https://{target}"))
            } else {
                Command::Open(name(rest)?)
            }
        }
        "call" => Command::Call(name(rest)?),
        "sms" => {
            let (who, text) = who_text(rest)?;
            Command::Sms { who, text }
        }
        "whatsapp" => {
            let (who, text) = who_text(rest)?;
            Command::Whatsapp { who, text }
        }
        "play" => {
            if rest.starts_with(['"', '\'']) {
                let (query, _, after) = token(rest)?;
                let app = token(after).map(|_| name(after.trim())).unwrap_or_default();
                Command::Play { query, app }
            } else {
                Command::Play {
                    query: whole(rest)?,
                    app: None,
                }
            }
        }
        "media" => Command::Media(one_of(
            rest,
            &["play", "pause", "next", "previous", "stop"],
        )?),
        "volume" => match first.trim_end_matches('%').parse::<u32>() {
            Ok(n) => Command::VolumeTo(u8::try_from(n.min(100)).ok()?),
            Err(_) => Command::Volume(one_of(rest, &["up", "down", "mute"])?),
        },
        "torch" | "flashlight" => Command::Torch(one_of(rest, &["on", "off"])? == "on"),
        "alarm" => {
            let (time, _, after) = token(rest)?;
            let (hour, minute, used_next) = clock(&time, after)?;
            let after = match token(after) {
                Some((_, _, next)) if used_next => next,
                _ => after,
            };
            Command::Alarm {
                hour,
                minute,
                label: whole(after).unwrap_or_default(),
            }
        }
        "timer" => {
            let (seconds, after) = duration(rest)?;
            Command::Timer {
                seconds,
                label: whole(after).unwrap_or_default(),
            }
        }
        "event" => event(rest)?,
        "navigate" => Command::Navigate(whole(rest)?),
        "search" => Command::Search(whole(rest)?),
        "settings" => Command::Settings(one_of(
            rest,
            &[
                "wifi",
                "bluetooth",
                "display",
                "sound",
                "battery",
                "apps",
                "location",
                "data",
                "about",
                "storage",
                "notifications",
                "security",
                "accounts",
                "language",
                "keyboard",
                "date",
                "hotspot",
                "airplane",
                "nfc",
                "accessibility",
                "update",
                "main",
            ],
        )?),
        "photo" => bare(Command::Camera("photo"))?,
        "selfie" => bare(Command::Camera("selfie"))?,
        "video" => bare(Command::Camera("video"))?,
        "shutter" => bare(Command::Shutter)?,
        "copy" => Command::Copy(whole(rest)?),
        "wait" => {
            let w = rest.trim().trim_end_matches('.').to_ascii_lowercase();
            let (digits, factor) = match (w.strip_suffix("ms"), w.strip_suffix('s')) {
                (Some(ms), _) => (ms, 1),
                (None, Some(s)) => (s, 1000),
                _ => (w.as_str(), 1),
            };
            let ms: u64 = digits.trim().parse().ok()?;
            Command::Wait(ms.saturating_mul(factor).clamp(100, MAX_WAIT))
        }
        "look" => bare(Command::Look)?,
        "say" => Command::Say(whole(rest)?),
        "ask" => ask(rest)?,
        "note" => Command::Note(whole(rest)?),
        // Without words on its own line it begins a block, which the task collects itself.
        "write" => Command::Write(if rest.is_empty() {
            String::new()
        } else {
            rest.starts_with('"').then(|| whole(rest)).flatten()?
        }),
        "done" => Command::Done(whole(rest).unwrap_or_default()),
        "fail" => Command::Fail(whole(rest).unwrap_or_default()),
        _ => return None,
    })
}
