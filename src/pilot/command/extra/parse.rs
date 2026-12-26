//! Reads the commands of this folder. What is asked for must stand in quotes: many of these
//! verbs also begin ordinary sentences.

use super::{App, Days, Device};
use crate::pilot::command::parse::{one_of, token, whole};
use crate::pilot::command::Command;
use crate::state::session::target::PAGES;
use crate::storage::repos::routines::{minutes, CUES, EVERY_DAY, WEEKEND, WORKDAYS};

/// Pages with a target of their own; the others are in `PAGES`.
const OWN_PAGES: [&str; 2] = ["pilot", "terminal"];

fn quoted(rest: &str) -> Option<String> {
    rest.starts_with(['"', '\'']).then(|| whole(rest)).flatten()
}

/// Several quoted texts after each other; `None` when anything else stands between them.
fn texts(mut rest: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    while !rest.trim().is_empty() {
        let (text, in_quotes, after) = token(rest)?;
        if !in_quotes {
            return None;
        }
        out.push(text);
        rest = after;
    }
    Some(out)
}

/// `daily`, `weekdays`, `weekend` or `mon,wed,fri`.
fn days(word: &str) -> Option<Days> {
    let word = word.to_lowercase();
    match word.as_str() {
        "daily" | "everyday" | "every_day" => return Some(EVERY_DAY),
        "weekdays" | "workdays" => return Some(WORKDAYS),
        "weekend" | "weekends" => return Some(WEEKEND),
        _ => {}
    }
    const NAMES: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    let mut out = 0;
    for part in word.split(',').filter(|p| !p.is_empty()) {
        let bit = NAMES.iter().position(|n| part.starts_with(n))?;
        out |= 1 << bit;
    }
    (out != 0).then_some(out)
}

/// `"Name" 08:00 weekdays "request"`.
fn routine(rest: &str) -> Option<App> {
    match rest.trim_end_matches('.') {
        "list" => return Some(App::Routines),
        r if r.starts_with("delete ") => return quoted(r[7..].trim()).map(App::DropRoutine),
        _ => {}
    }
    let (name, in_quotes, after) = token(rest)?;
    let (at, _, after) = token(after)?;
    if at == "when" {
        let (cue, _, after) = token(after)?;
        return Some(App::Routine {
            name,
            at: None,
            cue: one_of(&cue, &CUES)?,
            days: EVERY_DAY,
            request: quoted(after.trim()).filter(|_| in_quotes)?,
        });
    }
    let (when, _, after) = token(after)?;
    let request = quoted(after.trim())?;
    in_quotes.then_some(App::Routine {
        name,
        at: Some(minutes(&at)?),
        cue: "",
        days: days(&when)?,
        request,
    })
}

/// `2 "Ravi" "I am on my way"`.
fn answer(rest: &str) -> Option<App> {
    let (n, words) = rest.trim_start_matches('#').split_once(' ')?;
    match texts(words)?.as_slice() {
        [who, text] if !text.trim().is_empty() => Some(App::Answer {
            n: n.parse().ok()?,
            who: who.clone(),
            text: text.clone(),
        }),
        _ => None,
    }
}

fn code(rest: &str) -> Option<App> {
    let verb = rest.split_whitespace().next().unwrap_or_default();
    Some(match verb.trim_end_matches('.') {
        "status" => App::Status,
        "stop" => App::Halt,
        "open" => App::Show,
        "tell" => App::Tell(quoted(rest["tell".len()..].trim())?),
        _ => match texts(rest)?.as_slice() {
            [project, task] if !project.trim().is_empty() && !task.trim().is_empty() => App::Code {
                project: project.trim().to_string(),
                task: task.clone(),
            },
            _ => return None,
        },
    })
}

fn read(rest: &str) -> Option<App> {
    let what = rest.trim_matches(['"', '\'', ' ', '.']);
    if matches!(what, "screen" | "page") {
        return Some(App::ReadScreen);
    }
    let page = what.starts_with("https://") || what.starts_with("http://");
    (page && !what.contains(char::is_whitespace)).then(|| App::Read(what.to_string()))
}

fn navigate(rest: &str) -> Option<Device> {
    let (to, in_quotes, after) = token(rest)?;
    let by = match after.trim().trim_end_matches('.') {
        "drive" | "driving" | "car" => "drive",
        "walk" | "walking" => "walk",
        "bike" | "cycle" | "cycling" => "bike",
        "transit" | "bus" | "train" | "metro" => "transit",
        _ => return None,
    };
    in_quotes.then_some(Device::Way { to, by })
}

/// The person's words in quotes, or nothing for what they said last.
fn wish(rest: &str) -> Option<Option<String>> {
    if rest.trim_matches(['.', ' ']).is_empty() {
        return Some(None);
    }
    quoted(rest).map(Some)
}

/// The command for this verb, when it is one of this folder's and written properly.
pub fn command(verb: &str, rest: &str) -> Option<Command> {
    let app = match verb {
        "find" => App::Find(quoted(rest)?),
        "read" => read(rest)?,
        "project" | "projects" if matches!(rest, "" | "list") => App::Projects,
        "code" => code(rest)?,
        "run" => match texts(rest)?.as_slice() {
            [line] => App::Run {
                line: line.clone(),
                project: None,
            },
            [line, project] => App::Run {
                line: line.clone(),
                project: Some(project.clone()),
            },
            _ => return None,
        },
        "make" => App::Make(quoted(rest)?),
        "later" => App::Later(wish(rest)?),
        "beside" => App::Beside(wish(rest)?),
        "forward" if rest.trim_matches(['.', ' ']).is_empty() => App::Forward,
        "routine" | "routines" => routine(rest)?,
        "inbox" if rest.trim_matches(['.', ' ']).is_empty() => App::Inbox,
        "answer" => answer(rest)?,
        "chat" => App::Chat(quoted(rest)?),
        "page" => {
            let mut names: Vec<&'static str> = PAGES.iter().map(|p| p.0).collect();
            names.extend(OWN_PAGES);
            // By the names the person sees; inside, the areas keep their old ones.
            let shown = one_of(rest, &["flora", "swift", "aureo"]);
            App::Page(match shown {
                Some("flora") => "pilot",
                Some("swift") => "code",
                Some(_) => "chats",
                None => one_of(rest, &names)?,
            })
        }
        _ => return device(verb, rest).map(Command::Device),
    };
    Some(Command::App(app))
}

fn device(verb: &str, rest: &str) -> Option<Device> {
    Some(match verb {
        "brightness" => match rest.trim_end_matches(['%', '.']).parse::<u32>() {
            Ok(n) => Device::Bright(u8::try_from(n.min(100)).ok()?),
            Err(_) => Device::BrightBy(one_of(rest, &["up", "down", "auto"])?),
        },
        "ringer" => Device::Ringer(one_of(rest, &["normal", "vibrate", "silent"])?),
        "dnd" => Device::Quiet(one_of(rest, &["on", "off"])? == "on"),
        "rotate" => Device::Rotate(one_of(rest, &["auto", "portrait", "landscape"])?),
        "contact" => Device::Contact(quoted(rest)?),
        "navigate" => navigate(rest)?,
        "map" => Device::Map(quoted(rest)?),
        "share" => Device::Share(quoted(rest)?),
        "clear" if one_of(rest, &["recents"]).is_some() => Device::Sweep,
        _ => return None,
    })
}
