//! Requests so plain that no model is needed. Only whole, clear phrases count.

use super::{Command, Dir};

/// Words around a request that change nothing. The app's name is often heard as a biscuit's.
const BEFORE: [&str; 7] = [
    "please ",
    "can you ",
    "could you ",
    "hey ",
    "aureo ",
    "oreo ",
    "zara ",
];
const AFTER: [&str; 4] = [" please", " now", " zara", " na"];

/// The words that stop whatever is going on.
const STOP: [&str; 14] = [
    "stop",
    "stop it",
    "stop now",
    "cancel",
    "cancel it",
    "ruko",
    "ruk jao",
    "ruk ja",
    "band karo",
    "bas karo",
    "\u{930}\u{941}\u{915}\u{94b}",
    "\u{930}\u{941}\u{915} \u{91c}\u{93e}\u{913}",
    "\u{92c}\u{902}\u{926} \u{915}\u{930}\u{94b}",
    "\u{930}\u{939}\u{928}\u{947} \u{926}\u{94b}",
];

/// The request in lower case, without punctuation and politeness.
pub fn bare(request: &str) -> String {
    let mut s = request
        .to_lowercase()
        .replace(['.', '!', '?', ',', '\u{964}'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    loop {
        let before = s.len();
        for p in BEFORE {
            if let Some(rest) = s.strip_prefix(p) {
                s = rest.to_string();
            }
        }
        for p in AFTER {
            if let Some(rest) = s.strip_suffix(p) {
                s = rest.to_string();
            }
        }
        if s.len() == before {
            return s;
        }
    }
}

pub fn is_stop(request: &str) -> bool {
    STOP.contains(&bare(request).as_str())
}

/// Command and every way of asking for it.
fn fixed() -> [(Command, &'static str); 19] {
    let scroll = |dir| Command::Scroll { dir, n: None };
    [
        (scroll(Dir::Down), "scroll down|neeche scroll karo|niche scroll karo|neeche karo|नीचे स्क्रॉल करो|नीचे करो"),
        (scroll(Dir::Up), "scroll up|upar scroll karo|oopar scroll karo|upar karo|ऊपर स्क्रॉल करो|ऊपर करो"),
        (Command::Swipe(Dir::Left), "swipe left|left swipe karo"),
        (Command::Swipe(Dir::Right), "swipe right|right swipe karo"),
        (Command::Key("back"), "back|go back|peeche jao|piche jao|wapas jao|back karo|पीछे जाओ|वापस जाओ"),
        (Command::Key("home"), "home|go home|go to home|go to home screen|home jao|home screen par jao|होम पर जाओ|होम जाओ"),
        (Command::Key("recents"), "show recents|recent apps|show recent apps|recent apps dikhao"),
        (Command::Key("notifications"), "show notifications|open notifications|notifications dikhao|नोटिफिकेशन दिखाओ"),
        (Command::Key("screenshot"), "take a screenshot|take screenshot|screenshot|screenshot lo|screenshot le lo|स्क्रीनशॉट लो"),
        (Command::Torch(true), "torch on|turn on the torch|turn on torch|flashlight on|turn on the flashlight|torch jalao|torch chalu karo|टॉर्च जलाओ|टॉर्च चालू करो"),
        (Command::Torch(false), "torch off|turn off the torch|turn off torch|flashlight off|turn off the flashlight|torch band karo|torch bujhao|टॉर्च बंद करो"),
        (Command::Volume("up"), "volume up|increase volume|increase the volume|volume badhao|awaaz badhao|आवाज़ बढ़ाओ|आवाज बढ़ाओ"),
        (Command::Volume("down"), "volume down|decrease volume|decrease the volume|lower the volume|volume kam karo|awaaz kam karo|आवाज़ कम करो|आवाज कम करो"),
        (Command::Volume("mute"), "mute|mute volume|mute the phone"),
        (Command::Media("pause"), "pause|pause music|pause the music|pause the song|stop the music|music roko|gaana roko|music band karo|gaana band karo|गाना बंद करो|गाना रोको"),
        (Command::Media("play"), "resume|resume music|resume the music|play music|gaana chalao|music chalao|गाना चलाओ"),
        (Command::Media("next"), "next song|next track|skip song|skip this song|agla gaana|अगला गाना"),
        (Command::Media("previous"), "previous song|previous track|pichla gaana|पिछला गाना"),
        (Command::Camera("selfie"), "open selfie camera|selfie camera kholo"),
    ]
}

/// The app named in "open youtube", "youtube kholo" and the like.
fn wanted_app(s: &str) -> Option<&str> {
    let before = ["open ", "launch "].iter().find_map(|p| s.strip_prefix(p));
    let after = [
        " kholo",
        " khol do",
        " chalu karo",
        " open karo",
        " खोलो",
        " खोल दो",
    ]
    .iter()
    .find_map(|p| s.strip_suffix(p));
    before.or(after)
}

/// The command for a request that needs no thinking. `apps` are the installed ones; only a
/// name that is one of them is opened.
pub fn instant(request: &str, apps: &[String]) -> Option<Command> {
    let s = bare(request);
    for (command, phrases) in fixed() {
        if phrases.split('|').any(|p| p == s) {
            return Some(command);
        }
    }
    let wanted = wanted_app(&s)?;
    let wanted = wanted.strip_prefix("the ").unwrap_or(wanted);
    let wanted = wanted.strip_suffix(" app").unwrap_or(wanted);
    let squeeze = |a: &str| a.to_lowercase().replace(' ', "");
    apps.iter()
        .find(|a| squeeze(a) == squeeze(wanted))
        .map(|a| Command::Open(a.clone()))
}
