//! Text for the inline notice shown when failover switches models.

use std::collections::HashMap;

use crate::config::strings;
use crate::domain::{Message, MessageKind};
use crate::providers::errors::ErrorClass;

/// Human reason for a switch.
pub fn reason(class: ErrorClass) -> &'static str {
    match class {
        ErrorClass::Quota => strings::REASON_QUOTA,
        ErrorClass::RateLimit => strings::REASON_RATE,
        ErrorClass::Auth => strings::REASON_AUTH,
        ErrorClass::TooLarge => strings::REASON_LARGE,
        ErrorClass::Server | ErrorClass::Other => strings::REASON_SERVER,
    }
}

/// Text of a switch with its reason.
pub fn told(from: &str, to: &str, why: &str) -> String {
    format!("{from}{ARROW}{to}{WHY}{why}")
}

/// Text of a switch, e.g. "A → B · credits exhausted".
pub fn switch_text(from: &str, to: &str, class: ErrorClass) -> String {
    told(from, to, reason(class))
}

/// A stored notice as it is shown; chats from before keep their longer sentences.
pub fn short(stored: &str) -> String {
    let old = || {
        let rest = stored.strip_prefix("Switched from ")?;
        let (names, why) = rest.split_once(". Reason: ")?;
        let (from, to) = names.split_once(" to ")?;
        let why = why.split(". ").next().unwrap_or(why);
        Some(format!("{from} \u{2192} {to} \u{b7} {why}"))
    };
    old().unwrap_or_else(|| stored.trim_end_matches('.').to_string())
}

/// Between the names of two models.
pub const ARROW: &str = " \u{2192} ";
const WHY: &str = " \u{b7} ";

/// Two switches in a row as one, from the first model to the last, with the reason why the
/// first one gave way. Empty when it ends where it began, `None` when either is no switch.
pub fn joined(before: &str, after: &str) -> Option<String> {
    // The name of a model may have a dot of its own, a reason has none.
    let parts = |s: &str| {
        let (from, rest) = s.split_once(ARROW)?;
        let known = [
            strings::REASON_QUOTA,
            strings::REASON_RATE,
            strings::REASON_AUTH,
            strings::REASON_SERVER,
            strings::REASON_LARGE,
            strings::PICKED_NO_KEY,
            strings::STRONGER,
        ];
        let why = known.iter().find(|w| rest.ends_with(&format!("{WHY}{w}")));
        let to = why.map_or(rest, |w| &rest[..rest.len() - w.len() - WHY.len()]);
        Some((from.to_string(), to.to_string(), why.copied()))
    };
    let (from, _, first) = parts(before)?;
    let (_, to, last) = parts(after)?;
    if from == to {
        return Some(String::new());
    }
    let why = first.or(last).map(|w| format!("{WHY}{w}"));
    Some(format!("{from}{ARROW}{to}{}", why.unwrap_or_default()))
}

/// The line at every stored notice. Several switches before one reply leave only one line.
pub fn lines(messages: &[Message]) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut last: Option<String> = None;
    for m in messages {
        if m.kind != MessageKind::Notice {
            last = None;
            continue;
        }
        let mut words = short(&m.content);
        if let Some(id) = &last {
            if let Some(one) = out.get(id).and_then(|l| joined(l, &words)) {
                out.remove(id);
                words = one;
            }
        }
        out.insert(m.id.clone(), words);
        last = Some(m.id.clone());
    }
    out
}

/// Where the person changed the model between replies: the message each line goes above, and
/// the line for the end of the chat. Automatic switches have a stored notice of their own.
pub fn picks(
    messages: &[Message],
    names: &[(String, String)],
    selected: Option<&str>,
) -> (HashMap<String, String>, Option<String>) {
    let line = |from: &str, to: &str| {
        let name = |id: &str| names.iter().find(|(i, _)| i == id).map(|(_, n)| n);
        Some(format!("{} \u{2192} {}", name(from)?, name(to)?))
    };
    let mut above = HashMap::new();
    let (mut last, mut ask) = (None::<&str>, None::<&str>);
    // The last reply came from a model that stood in for the picked one.
    let mut stood_in = false;
    let mut noted = false;
    for m in messages {
        match m.kind {
            MessageKind::User => {
                ask = Some(&m.id);
                noted = false;
            }
            MessageKind::Notice => noted = true,
            MessageKind::Assistant => {
                let Some(by) = m.profile_id.as_deref() else {
                    continue;
                };
                if let Some(from) = last.filter(|l| *l != by && !noted && !stood_in) {
                    if let Some(words) = line(from, by) {
                        above.insert(ask.unwrap_or(&m.id).to_string(), words);
                    }
                }
                (last, stood_in, ask) = (Some(by), noted, None);
            }
        }
    }
    let next = last
        .zip(selected)
        .filter(|(from, to)| from != to && !stood_in && !noted)
        .and_then(|(from, to)| line(from, to));
    match (next, ask) {
        // Asked and not answered yet: the change belongs above the question.
        (Some(words), Some(id)) => {
            above.insert(id.to_string(), words);
            (above, None)
        }
        (next, _) => (above, next),
    }
}

/// Names shown for one reason; the rest is counted.
const NAMED: usize = 3;

/// Inline error when every profile failed: for each reason the models it stopped.
pub fn all_failed_text(failed: &[(String, ErrorClass)]) -> String {
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for (name, class) in failed {
        let why = reason(*class);
        match groups.iter_mut().find(|(w, _)| *w == why) {
            Some((_, names)) => names.push(name),
            None => groups.push((why, vec![name])),
        }
    }
    let list = groups.iter().map(|(why, names)| {
        let shown = names[..names.len().min(NAMED)].join(", ");
        match names.len().saturating_sub(NAMED) {
            0 => format!("{shown}: {why}"),
            n => format!("{shown} +{n}: {why}"),
        }
    });
    let list: Vec<String> = list.collect();
    format!("{}. {}.", strings::ALL_FAILED, list.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_failed_lists_each_profile_with_reason() {
        let t = all_failed_text(&[
            ("A".to_string(), ErrorClass::Quota),
            ("B".to_string(), ErrorClass::Server),
            ("C".to_string(), ErrorClass::Quota),
            ("D".to_string(), ErrorClass::Quota),
            ("E".to_string(), ErrorClass::Quota),
        ]);
        assert_eq!(
            t,
            "Every model failed. A, C, D +1: credits exhausted; B: server error or timeout."
        );
    }

    #[test]
    fn notice_names_both_models_and_reason() {
        let t = switch_text("A", "B", ErrorClass::Quota);
        assert_eq!(t, "A \u{2192} B \u{b7} credits exhausted");
        let old = "Switched from A to B. Reason: credits exhausted. Context kept.";
        assert_eq!(short(old), t);
        assert_eq!(short("A has no saved key."), "A has no saved key");
    }

    fn m(id: &str, kind: MessageKind, by: Option<&str>) -> Message {
        Message {
            id: id.into(),
            chat_id: String::new(),
            parent_id: None,
            kind,
            content: String::new(),
            reasoning: String::new(),
            profile_id: by.map(str::to_string),
            tokens_in: None,
            tokens_out: None,
            interrupted: false,
            truncated: false,
            created_at: 0,
            first_token_ms: None,
            total_ms: None,
        }
    }

    #[test]
    fn several_switches_before_a_reply_are_one_line() {
        use MessageKind::{Assistant, Notice, User};
        let note = |id: &str, words: &str| Message {
            content: words.into(),
            ..m(id, Notice, None)
        };
        let list = [
            m("1", User, None),
            note("2", &switch_text("A", "B", ErrorClass::Quota)),
            note("3", &switch_text("B", "C", ErrorClass::Server)),
            note("4", "C has no saved key."),
            m("5", Assistant, Some("c")),
            note("6", &switch_text("C", "D", ErrorClass::RateLimit)),
        ];
        let l = lines(&list);
        assert_eq!(l.len(), 3);
        assert_eq!(l["3"], "A \u{2192} C \u{b7} credits exhausted");
        let large = switch_text("A", "B", ErrorClass::TooLarge);
        let key = switch_text("B", "C", ErrorClass::Auth);
        let one = joined(&large, &key);
        assert_eq!(
            one.as_deref(),
            Some("A \u{2192} C \u{b7} request too large")
        );
        let back = switch_text("X \u{b7} y", "A", ErrorClass::Quota);
        assert_eq!(joined("A \u{2192} X \u{b7} y", &back).as_deref(), Some(""));
        assert_eq!(l["4"], "C has no saved key");
        assert!(l["6"].starts_with("C "));
    }

    #[test]
    fn a_picked_model_is_marked_where_it_takes_over() {
        use MessageKind::{Assistant, Notice, User};
        let names = [("a", "A"), ("b", "B")].map(|(i, n)| (i.to_string(), n.to_string()));
        let mut list = vec![
            m("1", User, None),
            m("2", Assistant, Some("a")),
            m("3", User, None),
            m("4", Assistant, Some("b")),
        ];
        let (above, next) = picks(&list, &names, Some("b"));
        assert_eq!(above.get("3").map(String::as_str), Some("A \u{2192} B"));
        assert!(above.len() == 1 && next.is_none());
        // Picked but not used yet, then asked.
        let (_, next) = picks(&list, &names, Some("a"));
        assert_eq!(next.as_deref(), Some("B \u{2192} A"));
        list.push(m("5", User, None));
        let (above, next) = picks(&list, &names, Some("a"));
        assert!(above.contains_key("5") && next.is_none());
        // An automatic switch speaks for itself.
        list.extend([m("6", Notice, None), m("7", Assistant, Some("a"))]);
        let (above, next) = picks(&list, &names, Some("b"));
        assert!(!above.contains_key("5") && next.is_none());
    }
}
