//! More requests that need no model: the time, the battery, a sum, a timer, the background
//! work. Like in `instant`, only whole and clear phrases count.

mod clock;
mod sums;

use super::instant::bare;
use super::{App, Command, Device};
use crate::pilot::tongue::{self, strings as said, Tongue};

/// What the answers depend on.
pub struct Around<'a> {
    /// Unix time, and the phone's seconds east of UTC.
    pub now: i64,
    pub offset: i64,
    /// Percent, and whether it charges.
    pub battery: &'a dyn Fn() -> Option<(u8, bool)>,
    /// Some work was started, and some of it still runs.
    pub work: bool,
    pub working: bool,
}

fn is(s: &str, phrases: &str) -> bool {
    phrases.split('|').any(|p| p == s)
}

const HELP: &str = "help|what can you do|what all can you do|what can i ask|what can i ask you|\
what can i say|tum kya kar sakte ho|tum kya kya kar sakte ho|aap kya kar sakte ho|\
aap kya kya kar sakte hain|kya kya kar sakte ho|kya kar sakte ho|तुम क्या कर सकते हो|\
आप क्या कर सकते हैं|आप क्या क्या कर सकते हैं";
const BATTERY: &str = "battery|battery level|battery percentage|how much battery|\
how much battery is left|how much battery do i have|what's my battery|what is my battery|\
what's the battery level|battery kitni hai|battery kitni bachi hai|kitni battery hai|\
kitni battery bachi hai|बैटरी कितनी है|कितनी बैटरी है|बैटरी कितनी बची है";
const STATUS: &str =
    "how is it going|how's it going|how is it going so far|is it done|is it ready|\
is it done yet|is it ready yet|what's the status|status|how is the coding going|\
how is the work going|how far are you|kaisa chal raha hai|kaam kaisa chal raha hai|ho gaya kya|\
kitna hua|kaam ho gaya|kaam ho gaya kya|काम हो गया|हो गया क्या|कैसा चल रहा है|कितना हुआ";
const HALT: &str = "stop the coding|stop coding|stop the work|stop the project|\
stop the background work|cancel the work|coding band karo|coding roko|kaam roko|kaam band karo|\
coding rok do|kaam rok do|कोडिंग रोको|काम रोको|कोडिंग बंद करो|काम बंद करो";
const SHOW: &str = "open it|show it|show it to me|show me the result|open the project|\
open the app you made|open the file|kholo|khol do|ise kholo|isko kholo|dikhao|dikha do|\
इसे खोलो|खोल दो|खोलो|दिखाओ";

/// Phrases for one command each.
fn fixed() -> [(Command, &'static str); 16] {
    let dev = Command::Device;
    [
        (Command::Volume("up"), "louder|a bit louder|a little louder|make it louder|speak louder|turn it up|a bit louder please|thoda tez|thoda aur tez|tez karo|awaaz tez karo|awaz badhao|volume zyada karo|थोड़ा तेज़|आवाज़ तेज़ करो"),
        (Command::Volume("down"), "quieter|softer|a bit quieter|a bit softer|make it quieter|turn it down|thoda dheere|dheere karo|awaz kam karo|थोड़ा धीरे|धीरे करो"),
        (Command::VolumeTo(100), "full volume|volume full|volume to max|maximum volume|volume full karo|awaaz full karo"),
        (dev(Device::BrightBy("up")), "brightness up|increase brightness|increase the brightness|make the screen brighter|brighter|brightness badhao|screen tez karo|ब्राइटनेस बढ़ाओ"),
        (dev(Device::BrightBy("down")), "brightness down|decrease brightness|decrease the brightness|reduce brightness|dim the screen|darker|brightness kam karo|ब्राइटनेस कम करो"),
        (dev(Device::Bright(100)), "full brightness|brightness full|maximum brightness|brightness full karo"),
        (dev(Device::BrightBy("auto")), "auto brightness|automatic brightness|brightness auto karo"),
        (dev(Device::Quiet(true)), "do not disturb on|turn on do not disturb|do not disturb|dnd on|turn on dnd|dnd chalu karo|dnd on karo|डू नॉट डिस्टर्ब चालू करो"),
        (dev(Device::Quiet(false)), "do not disturb off|turn off do not disturb|dnd off|turn off dnd|dnd band karo|dnd off karo|डू नॉट डिस्टर्ब बंद करो"),
        (dev(Device::Ringer("silent")), "silent mode|silent|put the phone on silent|put my phone on silent|phone on silent|turn on silent mode|silent karo|phone silent karo|silent mode on karo|फ़ोन साइलेंट करो|फोन साइलेंट करो"),
        (dev(Device::Ringer("vibrate")), "vibrate mode|vibrate|put the phone on vibrate|put my phone on vibrate|phone on vibrate|vibrate karo|phone vibrate par karo"),
        (dev(Device::Ringer("normal")), "ringer on|turn the ringer on|turn off silent mode|silent mode off|silent hatao|ring mode|normal mode|साइलेंट हटाओ"),
        (dev(Device::Rotate("auto")), "auto rotate on|turn on auto rotate|auto rotate|auto rotate chalu karo"),
        (dev(Device::Rotate("portrait")), "auto rotate off|turn off auto rotate|lock the rotation|auto rotate band karo"),
        (dev(Device::Rotate("landscape")), "landscape mode|turn the screen sideways"),
        (dev(Device::Sweep), "close all apps|close all recent apps|clear recent apps|clear all apps|clear recents|saare app band karo|sab app band karo|सारे ऐप बंद करो|सब ऐप बंद करो"),
    ]
}

/// "volume 40", "set the brightness to 60 percent".
fn level(s: &str) -> Option<Command> {
    let s = s.strip_prefix("set ").unwrap_or(s);
    let s = s.strip_prefix("the ").unwrap_or(s);
    let (what, rest) = s.split_once(' ')?;
    let rest = rest.strip_prefix("to ").unwrap_or(rest);
    let rest = rest.trim_end_matches(" karo").trim_end_matches(" kar do");
    let rest = rest.trim_end_matches(" percent").trim_end_matches('%');
    let to: u8 = rest.trim().parse().ok().filter(|n| *n <= 100)?;
    match what {
        "volume" => Some(Command::VolumeTo(to)),
        "brightness" => Some(Command::Device(Device::Bright(to))),
        _ => None,
    }
}

fn battery(around: &Around, tongue: Tongue) -> Option<Command> {
    let (level, charging) = (around.battery)()?;
    let words = if charging {
        said::CHARGING
    } else {
        said::BATTERY
    };
    Some(Command::Done(tongue.fill(words, &level.to_string())))
}

/// The command for a request that needs no thinking; an answer comes as `Done`. Two small
/// questions in one breath, "the time and the battery", get both answers.
pub fn quick(request: &str, around: &Around) -> Option<Command> {
    if let Some(command) = one(request, around) {
        return Some(command);
    }
    let (a, b) = [" and ", " aur ", " और "]
        .iter()
        .find_map(|and| request.split_once(and))?;
    match (one(a, around)?, one(b, around)?) {
        (Command::Done(a), Command::Done(b)) => Some(Command::Done(format!("{a} {b}"))),
        _ => None,
    }
}

fn one(request: &str, around: &Around) -> Option<Command> {
    let request = &request.replace('\u{2019}', "'");
    let s = bare(request);
    let tongue = tongue::of(request);
    for (command, phrases) in fixed() {
        if is(&s, phrases) {
            return Some(command);
        }
    }
    if is(&s, HELP) {
        return Some(Command::Done(tongue.pick(said::HELP).into()));
    }
    if is(&s, BATTERY) {
        return battery(around, tongue);
    }
    if around.work {
        if is(&s, STATUS) {
            return Some(Command::App(App::Status));
        }
        if is(&s, SHOW) {
            return Some(Command::App(App::Show));
        }
    }
    if around.working {
        if is(&s, HALT) {
            return Some(Command::App(App::Halt));
        }
        let told = s.strip_prefix("tell it to ").or(s.strip_prefix("tell it "));
        if let Some(what) = told.filter(|w| !w.is_empty()) {
            return Some(Command::App(App::Tell(what.to_string())));
        }
    }
    clock::asked(&s, around, tongue)
        .or_else(|| clock::set(&s))
        .or_else(|| level(&s))
        .or_else(|| {
            let sum = sums::sum(request)?;
            Some(Command::Done(tongue.fill(said::SUM, &sum)))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(request: &str, work: bool) -> Option<Command> {
        let around = Around {
            // Wednesday 2026-12-23, 14:05 in India.
            now: 1_798_014_900,
            offset: 19_800,
            battery: &|| Some((63, false)),
            work,
            working: work,
        };
        quick(request, &around)
    }

    fn says(request: &str, words: &str) {
        assert_eq!(
            ask(request, false),
            Some(Command::Done(words.into())),
            "{request}"
        );
    }

    #[test]
    fn small_questions_are_answered_at_once() {
        says("What time is it?", "It is 2:05 pm.");
        says("kitne baje hain", "Abhi dopahar ke 2:05 baje hain.");
        says("समय क्या हुआ?", "अभी दोपहर के 2:05 बजे हैं।");
        says("what's the date today", "Today is Wednesday, 23 December.");
        says("aaj kya tareekh hai", "Aaj Wednesday, 23 December hai.");
        says("आज कौन सा दिन है", "आज बुधवार, 23 दिसंबर है।");
        says("how much battery is left", "The battery is at 63 percent.");
        says("battery kitni hai", "Battery 63 percent hai.");
        says("What is 12 times 8?", "That is 96.");
        says("15 percent of 2400", "That is 360.");
        says("12 guna 8 kitna hota hai", "96 hota hai.");
        says(
            "what time is it and how much battery do I have",
            "It is 2:05 pm. The battery is at 63 percent.",
        );
        says(
            "kitne baje hain aur battery kitni hai",
            "Abhi dopahar ke 2:05 baje hain. Battery 63 percent hai.",
        );
        assert!(matches!(
            ask("what can you do", false),
            Some(Command::Done(_))
        ));
    }

    #[test]
    fn small_orders_are_carried_out_at_once() {
        let is = |s: &str, c: Command| assert_eq!(ask(s, false), Some(c), "{s}");
        is("a bit louder", Command::Volume("up"));
        is("volume 40", Command::VolumeTo(40));
        is(
            "set the brightness to 60 percent",
            Command::Device(Device::Bright(60)),
        );
        is(
            "phone silent karo",
            Command::Device(Device::Ringer("silent")),
        );
        is(
            "turn on do not disturb",
            Command::Device(Device::Quiet(true)),
        );
        let timer = |seconds| Command::Timer {
            seconds,
            label: String::new(),
        };
        is("set a timer for 10 minutes", timer(600));
        is("10 minute ka timer lagao", timer(600));
        let alarm = |hour, minute| Command::Alarm {
            hour,
            minute,
            label: String::new(),
        };
        is("set an alarm for 7 in the morning", alarm(7, 0));
        is("wake me up at 6:30 am", alarm(6, 30));
        is("subah 7 baje ka alarm lagao", alarm(7, 0));
        is("shaam 6:15 baje ka alarm lagao", alarm(18, 15));
    }

    #[test]
    fn anything_else_is_left_to_the_model() {
        for s in [
            // Morning or evening?
            "set an alarm for 7",
            "what time is it in New York",
            "what is the time difference to London",
            "volume of a sphere",
            "what is 5",
            "call 98765 43210",
            "how is it going",
            "open it",
            "what time is it and call me a taxi",
            "tell it to use dark colours",
            "2026",
            "set a timer",
        ] {
            assert_eq!(ask(s, false), None, "{s}");
        }
    }

    #[test]
    fn work_in_the_background_is_asked_about_only_when_there_is_some() {
        let is = |s: &str, a: App| assert_eq!(ask(s, true), Some(Command::App(a)), "{s}");
        is("How is it going?", App::Status);
        is("kitna hua", App::Status);
        is("stop the coding", App::Halt);
        is("open it", App::Show);
        is(
            "Tell it to use dark colours",
            App::Tell("use dark colours".into()),
        );
    }
}
