//! The words on buttons, in English and Hindi, and what pressing them would do.

/// What pressing a control would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Risk {
    Pay,
    Delete,
    SignOut,
    Terms,
    Allow,
    Install,
    Send,
    Call,
}

/// Lower-case words without punctuation. Split only at spaces and marks, because the vowel
/// signs of Hindi do not count as letters.
pub fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| {
            c.is_whitespace()
                || (c.is_ascii_punctuation() && c != '\'')
                || matches!(
                    c,
                    '\u{964}' | '\u{201c}' | '\u{201d}' | '\u{2026}' | '\u{2022}'
                )
        })
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// True when any of the `|` separated phrases stands in `have` as whole words.
pub fn has(have: &[String], phrases: &str) -> bool {
    phrases.split('|').any(|phrase| {
        let want: Vec<&str> = phrase.split(' ').collect();
        have.windows(want.len())
            .any(|w| w.iter().zip(&want).all(|(a, b)| a == b))
    })
}

const PAY: &str = "pay|make payment|confirm payment|place order|place your order|order now|\
confirm order|confirm booking|confirm and pay|buy|buy now|purchase|transfer|transfer now|\
send money|donate|subscribe|recharge now|upi pin|भुगतान|भुगतान करें|पे करें|खरीदें|\
ऑर्डर करें|पैसे भेजें";
const DELETE: &str = "delete|remove|uninstall|reset|erase|discard|trash|unfriend|clear data|\
clear all|clear history|clear chat|clear chats|clear storage|clear cache|clear conversation|\
move to bin|empty bin|wipe|format|डिलीट|हटाएं|हटाएँ|हटाओ|मिटाएं|अनइंस्टॉल|रीसेट";
const SIGN_OUT: &str = "sign out|log out|logout|signout|deactivate account|साइन आउट|लॉग आउट";
const TERMS: &str = "i agree|agree|agree and continue|accept|accept all|accept and continue|\
सहमत|सहमत हूं|सहमत हूँ|स्वीकार|स्वीकार करें";
const ALLOW: &str = "allow|allow all|while using the app|while using this app|only this time|\
grant|turn off|disable|deactivate|अनुमति दें|अनुमति|बंद करें";
const INSTALL: &str = "install|install anyway|इंस्टॉल|इंस्टॉल करें";
const SEND: &str = "send|post|share|submit|reply|publish|tweet|retweet|repost|forward|\
भेजें|भेजो|भेज दें|पोस्ट करें|शेयर करें|जवाब दें";
const CALL: &str = "call|voice call|video call|dial|redial|कॉल|कॉल करें|वीडियो कॉल";

/// The risk of a control with this label, worst first.
pub fn risk(label: &[String]) -> Option<Risk> {
    // Send and call words also stand in ordinary sentences: on a button they lead, or the
    // label is very short.
    let leads = |phrases: &str| {
        phrases.split('|').any(|p| {
            let want: Vec<&str> = p.split(' ').collect();
            let starts = label.len() >= want.len() && label.iter().zip(&want).all(|(a, b)| a == b);
            starts || (label.len() <= 3 && has(label, p))
        })
    };
    let found = [
        (Risk::Pay, PAY),
        (Risk::Delete, DELETE),
        (Risk::SignOut, SIGN_OUT),
        (Risk::Terms, TERMS),
        (Risk::Allow, ALLOW),
        (Risk::Install, INSTALL),
    ]
    .into_iter()
    .find(|(_, phrases)| has(label, phrases))
    .map(|(risk, _)| risk);
    found.or_else(|| {
        if leads(SEND) {
            Some(Risk::Send)
        } else if leads(CALL) && !has(label, "call log|call history|call settings") {
            Some(Risk::Call)
        } else {
            None
        }
    })
}

const SECRET: &str = "otp|one time password|password|passcode|pin|upi pin|mpin|cvv|\
verification code|security code|login code|पासवर्ड|ओटीपी|पिन";

/// True when the label of a field or screen is about a password or code.
pub fn names_a_secret(text: &str) -> bool {
    has(&words(text), SECRET)
}

/// Runs of 4 to 8 digits.
pub fn codes(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|run| (4..=8).contains(&run.len()))
}

/// True when the text itself hands on a password or code.
pub fn tells_a_secret(text: &str) -> bool {
    if !names_a_secret(text) {
        return false;
    }
    let lower = text.to_lowercase();
    let digits = lower
        .split(|c: char| !c.is_ascii_digit())
        .any(|run| run.len() >= 3);
    let spelled = words(&lower).windows(2).any(|w| {
        matches!(
            w[0].as_str(),
            "otp" | "password" | "passcode" | "pin" | "cvv" | "code"
        ) && matches!(w[1].as_str(), "is" | "hai")
    });
    let labelled = [
        "password:",
        "passcode:",
        "pin:",
        "otp:",
        "code:",
        "password =",
    ]
    .iter()
    .any(|m| lower.contains(m));
    digits || spelled || labelled
}
