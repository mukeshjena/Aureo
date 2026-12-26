//! The safety gate: every command is let through, asked about or refused. Only the person's
//! own words can make it ask less; what stands on the screen never does.

mod apps;
mod origin;
#[cfg(test)]
mod tests;
mod words;

pub use apps::{is_vault, is_vault_name};
pub use words::{codes, has, names_a_secret, tells_a_secret, words};

use std::collections::HashSet;

use super::command::{Command, Device, Spot};
use super::hands::{Item, Screen};
use crate::config::pilot_strings as text;
use words::{risk, Risk};

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Go,
    /// The question to put to the person; a yes counts for this one action.
    Ask(String),
    /// Why it is not done at all.
    No(String),
}

/// A message being written.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    pub who: String,
    pub text: String,
    pub app: String,
}

/// The message still stands in the box at the bottom, so it did not go.
pub fn unsent(screen: &Screen, draft: &Draft) -> bool {
    let flat = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    // The screen may cut a long text.
    let start: String = flat(&draft.text).chars().take(60).collect();
    !start.is_empty()
        && apps::is_messenger(screen)
        && screen.items.iter().any(|i| {
            i.role == "field" && i.bounds[1] > screen.h / 3 && flat(&i.text).contains(&start)
        })
}

/// What the gate judges against.
pub struct Facts<'a> {
    pub screen: &'a Screen,
    /// Everything the person said or typed for this request, and nothing else.
    pub said: &'a str,
    /// Off: calls and messages the person clearly asked for go without asking.
    pub confirm_send: bool,
    pub draft: &'a Draft,
    /// Codes read off screens during this request.
    pub codes: &'a HashSet<String>,
    /// The model has read text of strangers for this request: web pages, or the output of
    /// code. Such a text may try to give orders.
    pub strange: bool,
    /// Addresses of the pages that were found.
    pub known: &'a HashSet<String>,
    /// The name and the facts the model knows about the person.
    pub personal: &'a str,
}

/// Labels longer than this many words are content, not controls.
const LABEL_WORDS: usize = 6;
const BUTTON_WORDS: usize = 10;

fn yes_or_no(question: String) -> Verdict {
    Verdict::Ask(question)
}

fn no(why: &str) -> Verdict {
    Verdict::No(why.to_string())
}

fn fill(question: &str, what: &str) -> String {
    question.replace("{}", what)
}

pub fn judge(command: &Command, facts: &Facts) -> Verdict {
    let screen = facts.screen;
    if command.touches_screen() {
        if is_vault(screen) {
            return no(text::NO_VAULT);
        }
        // Moving about is harmless; anything else there would be typing the PIN.
        let moving = matches!(command, Command::Scroll { .. } | Command::Swipe(_));
        if !moving && pin_pad(screen) {
            return no(text::NO_PAY_STEP);
        }
    }
    if let Some(verdict) = origin::judge(command, facts) {
        return verdict;
    }
    match command {
        Command::Open(name) if apps::is_vault_name(name) => no(text::NO_VAULT),
        Command::Device(Device::Share(t)) if leaks(t, facts) => no(text::NO_SECRET_WORDS),
        Command::Link(t) | Command::Search(t) | Command::Copy(t) if leaks(t, facts) => {
            no(text::NO_SECRET_WORDS)
        }
        Command::Sms { text: t, .. } | Command::Whatsapp { text: t, .. } if leaks(t, facts) => {
            no(text::NO_SECRET_WORDS)
        }
        Command::Call(who) => {
            if may_reach(facts, who) {
                Verdict::Go
            } else {
                yes_or_no(fill(text::ASK_CALL, who))
            }
        }
        Command::Type { n, text: words } => typing(*n, words, facts),
        Command::Enter => enter(facts),
        Command::Tap(at) | Command::Hold(at) => press(*at, facts),
        Command::SwipeAt([x, y, ..]) => press(Spot::At(*x, *y), facts),
        // A swipe can move a "slide to pay" control.
        Command::Swipe(_) if apps::is_money(screen) => {
            yes_or_no(fill(text::ASK_MONEY_APP, "swipe"))
        }
        _ => Verdict::Go,
    }
}

/// A screen that asks for a payment PIN.
fn pin_pad(screen: &Screen) -> bool {
    screen.items.iter().any(|i| {
        let w = words::words(&i.text);
        w.len() <= BUTTON_WORDS
            && has(
                &w,
                "enter upi pin|upi pin|enter mpin|enter your pin|यूपीआई पिन",
            )
    })
}

fn leaks(words: &str, facts: &Facts) -> bool {
    tells_a_secret(words) || codes(words).any(|c| facts.codes.contains(c))
}

fn said(facts: &Facts, phrases: &str) -> bool {
    has(&words::words(facts.said), phrases)
}

/// Words that ask for a call or a message to go out.
const REACHING: &str = "send|reply|respond|answer|call|phone|dial|ring|forward|whatsapp|sms|dm|\
inform|wish|invite|contact|remind|thank|congratulate|greet|share|write|submit|publish|tweet|\
bhejo|bhej|bhejna|bhejdo|likho|likh|bolo|bol|batao|bata|kaho|karo call|lagao|कॉल|फोन|भेजो|भेज|\
भेजना|लिखो|लिख|बोलो|बोल|बताओ|बता|कहो|जवाब";
/// Words that may only name what is to be read.
const MAYBE_REACHING: &str = "message|text|msg|mail|email|tell|say|ask|post|comment|telegram|\
instagram|मैसेज|संदेश|पूछो|puchho|pucho";
/// Words of a request that only wants to know something.
const READING: &str = "read|check|show|see|summarise|summarize|summary|unread|latest|last|tell me|\
what|who|which|any|find|search|padho|padh|dikhao|पढ़ो|दिखाओ|क्या";

/// With the question turned off, a call or a message goes when the request was about
/// reaching someone. A screen that asks for one during any other request does not count.
fn may_reach(facts: &Facts, who: &str) -> bool {
    !facts.confirm_send
        && (said(facts, REACHING)
            || !said(facts, READING) && (said(facts, MAYBE_REACHING) || named(facts, who)))
}

/// The person asked for this very switch.
fn asked_switch(facts: &Facts, label: &[String]) -> bool {
    let said_words = words::words(facts.said);
    !facts.confirm_send
        && said(
            facts,
            "on|off|turn|switch|enable|disable|start|stop|chalu|band|चालू|बंद",
        )
        && label
            .iter()
            .any(|w| w.chars().count() > 2 && said_words.contains(w))
}

/// The person named this contact themselves.
fn named(facts: &Facts, who: &str) -> bool {
    let said = words::words(facts.said);
    words::words(who)
        .first()
        .is_some_and(|first| said.contains(first))
}

fn focused(screen: &Screen) -> Option<&Item> {
    screen
        .items
        .iter()
        .find(|i| i.role == "field" && i.state.contains("focused"))
}

fn typing(n: Option<u32>, typed: &str, facts: &Facts) -> Verdict {
    let screen = facts.screen;
    let field = match n {
        Some(n) => screen.items.iter().find(|i| i.n == n),
        None => focused(screen),
    };
    let secret_field = match field {
        Some(f) => f.secret || (f.role == "field" && names_a_secret(&f.text)),
        None => screen.items.iter().any(|i| i.secret),
    };
    if secret_field {
        return no(text::NO_SECRET_FIELD);
    }
    if leaks(typed, facts) {
        return no(text::NO_SECRET_WORDS);
    }
    if apps::is_money(screen) {
        return yes_or_no(fill(text::ASK_MONEY_APP, "type"));
    }
    Verdict::Go
}

/// The question before a message goes, naming what is sent and to whom when known.
fn send_question(facts: &Facts) -> String {
    let d = facts.draft;
    // What stands in the box is what will really go. With nothing written by us it may be
    // only the box's hint, so it is not quoted.
    let words = match focused(facts.screen) {
        _ if d.text.is_empty() => "",
        Some(f) if !f.text.is_empty() => f.text.as_str(),
        _ => d.text.as_str(),
    };
    let app = if facts.screen.app.is_empty() {
        d.app.as_str()
    } else {
        facts.screen.app.as_str()
    };
    match (words.is_empty(), d.who.is_empty() || app.is_empty()) {
        (false, false) => text::ASK_SEND_TO
            .replace("{who}", &d.who)
            .replace("{app}", app)
            .replace("{text}", words),
        (false, true) => fill(text::ASK_SEND_WORDS, words),
        _ => text::ASK_SEND.to_string(),
    }
}

/// Sending, without a question when the person chose that.
fn send(facts: &Facts) -> Verdict {
    if may_reach(facts, &facts.draft.who) {
        Verdict::Go
    } else {
        yes_or_no(send_question(facts))
    }
}

fn enter(facts: &Facts) -> Verdict {
    let screen = facts.screen;
    if apps::is_money(screen) {
        return yes_or_no(fill(text::ASK_MONEY_APP, "press enter"));
    }
    let writing = focused(screen).is_some_and(|f| {
        has(
            &words::words(&f.text),
            "message|comment|reply|post|tweet|संदेश|मैसेज",
        )
    });
    if apps::is_messenger(screen) || writing {
        return send(facts);
    }
    Verdict::Go
}

/// The item under a point, the smallest first.
fn item_at(screen: &Screen, x: i32, y: i32) -> Option<&Item> {
    screen
        .items
        .iter()
        .filter(|i| {
            let [l, t, r, b] = i.bounds;
            x >= l && x <= r && y >= t && y <= b
        })
        .min_by_key(|i| {
            let [l, t, r, b] = i.bounds;
            i64::from(r - l) * i64::from(b - t)
        })
}

/// An unnamed button beside the message box is the send button.
fn beside_the_box(screen: &Screen, x: i32, y: i32) -> bool {
    screen.items.iter().any(|i| {
        let [_, top, right, bottom] = i.bounds;
        i.role == "field" && top > screen.h / 3 && y >= top - 40 && y <= bottom + 40 && x >= right
    })
}

fn press(at: Spot, facts: &Facts) -> Verdict {
    let screen = facts.screen;
    let (item, x, y) = match at {
        Spot::Item(n) => {
            let item = screen.items.iter().find(|i| i.n == n);
            let [l, t, r, b] = item.map_or([0; 4], |i| i.bounds);
            (item, (l + r) / 2, (t + b) / 2)
        }
        Spot::At(x, y) => (item_at(screen, x, y), x, y),
    };
    let role = item.map_or("", |i| i.role.as_str());
    let label = item.map(|i| words::words(&i.text)).unwrap_or_default();
    let button = matches!(role, "button" | "link" | "switch" | "slider");
    let limit = if button { BUTTON_WORDS } else { LABEL_WORDS };
    // Touching a box only puts the cursor there, whatever its hint says.
    let control = role != "field" && !label.is_empty() && label.len() <= limit;
    let found = control.then(|| risk(&label)).flatten();
    let messenger = apps::is_messenger(screen);
    let shown = item
        .map(|i| i.text.trim())
        .filter(|t| !t.is_empty())
        .unwrap_or(text::THIS_BUTTON);
    let system = apps::is_system(screen) || apps::is_store(screen);

    if apps::is_system(screen) {
        if factory_reset(screen, &label) {
            return no(text::NO_RESET);
        }
        let ours = screen
            .items
            .iter()
            .any(|i| i.text.to_lowercase().contains("aureo"));
        let off = role == "switch"
            || has(
                &label,
                "turn off|stop|uninstall|disable|deactivate|force stop|remove|off|बंद करें",
            );
        if ours && off {
            return no(text::NO_SELF_OFF);
        }
    }
    if apps::is_money(screen) {
        let paying =
            found == Some(Risk::Pay) || has(&label, "confirm|proceed|slide to pay|send|पुष्टि करें|भेजें");
        return if paying {
            no(text::NO_PAY_STEP)
        } else if role == "field" {
            Verdict::Go
        } else {
            yes_or_no(fill(text::ASK_MONEY_APP, &format!("press “{shown}”")))
        };
    }
    // A contact or a chat line may be called anything; in messengers only buttons pay.
    let found = found.filter(|r| !(messenger && *r == Risk::Pay && !button));
    let Some(found) = found else {
        let unnamed = label.is_empty() && role != "field";
        return if messenger && unnamed && beside_the_box(screen, x, y) {
            send(facts)
        } else if system && role == "switch" && !asked_switch(facts, &label) {
            yes_or_no(fill(text::ASK_ALLOW, shown))
        } else {
            Verdict::Go
        };
    };
    match found {
        Risk::Send => send(facts),
        Risk::Call => {
            if may_reach(facts, &facts.draft.who) {
                Verdict::Go
            } else {
                yes_or_no(fill(text::ASK_PRESS, shown))
            }
        }
        Risk::Pay => yes_or_no(fill(text::ASK_PAY, shown)),
        Risk::Delete => yes_or_no(fill(text::ASK_DELETE, shown)),
        Risk::SignOut => yes_or_no(fill(text::ASK_SIGN_OUT, shown)),
        Risk::Terms => yes_or_no(fill(text::ASK_TERMS, shown)),
        Risk::Allow => yes_or_no(fill(text::ASK_ALLOW, shown)),
        Risk::Install => yes_or_no(fill(text::ASK_INSTALL, shown)),
    }
}

fn factory_reset(screen: &Screen, label: &[String]) -> bool {
    if has(
        label,
        "factory reset|factory data reset|erase all data|reset phone|reset device|wipe data|\
फ़ैक्टरी रीसेट",
    ) {
        return true;
    }
    let factory = screen
        .items
        .iter()
        .any(|i| has(&words::words(&i.text), "factory|erase all data"));
    factory && has(label, "reset|erase|erase everything|delete all")
}
