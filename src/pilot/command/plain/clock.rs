//! The time and the date, timers and alarms.

use super::{is, Around};
use crate::pilot::command::{civil_from_days, Command};
use crate::pilot::tongue::{strings as said, Tongue};

const TIME: &str = "time|what time is it|what's the time|what is the time|tell me the time|\
what time is it now|current time|time kya hua|time kya hua hai|time kya ho raha hai|\
kya time hua|kya time hua hai|kitne baje hain|kitne baje hai|abhi kitne baje hain|time batao|\
समय क्या हुआ|समय क्या हुआ है|कितने बजे हैं|अभी कितने बजे हैं|टाइम क्या हुआ|समय बताओ";
const DATE: &str = "date|what's the date|what is the date|what's the date today|\
what is the date today|what's today's date|what is today's date|today's date|what day is it|\
what day is it today|what day is today|which day is it|aaj kya tareekh hai|aaj kya date hai|\
aaj ki tareekh kya hai|aaj ki date kya hai|aaj kaun sa din hai|aaj kaunsa din hai|aaj kya din hai|\
आज क्या तारीख है|आज की तारीख क्या है|आज कौन सा दिन है|आज क्या दिन है";

const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const DAYS_HINDI: [&str; 7] = [
    "सोमवार",
    "मंगलवार",
    "बुधवार",
    "गुरुवार",
    "शुक्रवार",
    "शनिवार",
    "रविवार",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const MONTHS_HINDI: [&str; 12] = [
    "जनवरी",
    "फ़रवरी",
    "मार्च",
    "अप्रैल",
    "मई",
    "जून",
    "जुलाई",
    "अगस्त",
    "सितंबर",
    "अक्टूबर",
    "नवंबर",
    "दिसंबर",
];

/// The time in the way it is said: "2:05 pm", "dopahar ke 2:05".
fn time(secs: i64, tongue: Tongue) -> String {
    let (h, m) = (secs / 3600, secs / 60 % 60);
    let twelve = if h % 12 == 0 { 12 } else { h % 12 };
    let part = match h {
        4..=11 => ["am", "सुबह", "subah"],
        12..=15 => ["pm", "दोपहर", "dopahar"],
        16..=19 => ["pm", "शाम", "shaam"],
        0..=3 => ["am", "रात", "raat"],
        _ => ["pm", "रात", "raat"],
    };
    let part = tongue.pick(part);
    match tongue {
        Tongue::English => format!("{twelve}:{m:02} {part}"),
        Tongue::Hindi => format!("{part} के {twelve}:{m:02}"),
        Tongue::Hinglish => format!("{part} ke {twelve}:{m:02}"),
    }
}

fn date(days: i64, tongue: Tongue) -> String {
    let (_, month, day) = civil_from_days(days);
    // 1970-01-01 was a Thursday.
    let weekday = usize::try_from((days + 3).rem_euclid(7)).unwrap_or(0);
    let month = usize::try_from(month).unwrap_or(1).clamp(1, 12) - 1;
    match tongue {
        Tongue::Hindi => format!("{}, {day} {}", DAYS_HINDI[weekday], MONTHS_HINDI[month]),
        _ => format!("{}, {day} {}", DAYS[weekday], MONTHS[month]),
    }
}

pub fn asked(s: &str, around: &Around, tongue: Tongue) -> Option<Command> {
    let local = around.now + around.offset;
    let words = if is(s, TIME) {
        tongue.fill(said::TIME, &time(local.rem_euclid(86_400), tongue))
    } else if is(s, DATE) {
        tongue.fill(said::DATE, &date(local.div_euclid(86_400), tongue))
    } else {
        return None;
    };
    Some(Command::Done(words))
}

/// The text between one of the beginnings and one of the ends.
fn between<'a>(s: &'a str, before: &[&str], after: &[&str]) -> Option<&'a str> {
    let front = before.iter().find_map(|p| s.strip_prefix(p));
    let back = after.iter().find_map(|p| s.strip_suffix(p));
    front.or(back)
}

pub fn set(s: &str) -> Option<Command> {
    timer(s).or_else(|| alarm(s))
}

/// "10 minutes", "one hour", "1 hour 30 minutes".
fn length(s: &str) -> Option<u32> {
    let words: Vec<&str> = s.split(' ').filter(|w| *w != "and").collect();
    if words.is_empty() || !words.len().is_multiple_of(2) {
        return None;
    }
    let mut total = 0u32;
    for pair in words.chunks(2) {
        let amount: u32 = match pair[0] {
            "a" | "an" | "one" | "ek" | "एक" => 1,
            "two" | "do" | "दो" => 2,
            "five" | "paanch" | "पांच" | "पाँच" => 5,
            "ten" | "das" | "दस" => 10,
            n => n.parse().ok()?,
        };
        let unit = match pair[1] {
            "second" | "seconds" | "sec" | "सेकंड" => 1,
            "minute" | "minutes" | "min" | "mins" | "मिनट" => 60,
            "hour" | "hours" | "ghante" | "ghanta" | "घंटे" | "घंटा" => 3600,
            _ => return None,
        };
        total = total.checked_add(amount.checked_mul(unit)?)?;
    }
    (1..=86_400).contains(&total).then_some(total)
}

fn timer(s: &str) -> Option<Command> {
    let rest = between(
        s,
        &[
            "set a timer for ",
            "set timer for ",
            "start a timer for ",
            "timer for ",
            "timer ",
        ],
        &[
            " ka timer lagao",
            " ka timer laga do",
            " ka timer",
            " timer",
            " का टाइमर लगाओ",
            " का टाइमर लगा दो",
        ],
    )?;
    let rest = rest.strip_prefix("set a ").unwrap_or(rest);
    Some(Command::Timer {
        seconds: length(rest)?,
        label: String::new(),
    })
}

/// Only with the part of the day: "alarm for 7" may mean either.
fn alarm(s: &str) -> Option<Command> {
    let rest = between(
        s,
        &[
            "set an alarm for ",
            "set an alarm at ",
            "set alarm for ",
            "alarm for ",
            "wake me up at ",
            "wake me at ",
        ],
        &[
            " baje ka alarm lagao",
            " baje ka alarm laga do",
            " baje alarm lagao",
            " बजे का अलार्म लगाओ",
            " बजे का अलार्म लगा दो",
        ],
    )?;
    let evening = |h: u8| if h < 12 { h + 12 } else { h };
    let morning = |h: u8| if h == 12 { 0 } else { h };
    let ends = |all: &[&str]| all.iter().find_map(|p| rest.strip_suffix(p));
    let starts = |all: &[&str]| all.iter().find_map(|p| rest.strip_prefix(p));
    let early = ends(&[" am", " a m", " in the morning", "am"]).or(starts(&["subah ", "सुबह "]));
    let late = ends(&[" pm", " p m", " in the evening", " at night", "pm"]).or(starts(&[
        "shaam ",
        "sham ",
        "raat ",
        "शाम ",
        "रात ",
    ]));
    let (clock, late) = match (early, late) {
        (Some(c), _) => (c, false),
        (_, Some(c)) => (c, true),
        _ => return None,
    };
    let clock = clock.trim_end_matches(" o'clock").trim();
    let (h, m) = clock.split_once([':', ' ']).unwrap_or((clock, "0"));
    let (h, m): (u8, u8) = (h.parse().ok()?, m.parse().ok()?);
    if !(1..=12).contains(&h) || m > 59 {
        return None;
    }
    // "raat 12" and "12 at night" are midnight, "raat 2" is after it.
    let night = starts(&["raat ", "रात "]).is_some() || rest.ends_with(" at night");
    let hour = match (late, night && (h == 12 || h < 5)) {
        (true, true) => morning(h),
        (true, false) => evening(h),
        (false, _) => morning(h),
    };
    Some(Command::Alarm {
        hour,
        minute: m,
        label: String::new(),
    })
}
