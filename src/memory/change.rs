//! What a model answers when it is asked for changes to the facts, and which of them count.
//! Small models are careless with form, so reading is lenient; checking is strict.

use crate::pilot::{has, names_a_secret, words};
use crate::storage::repos::memory::{Change, Fact};

/// Changes one look can make, and how many facts it can remove when nobody asked for that.
const MOST_CHANGES: usize = 6;
const MOST_REMOVED: usize = 3;
/// Characters of a fact.
const SHORTEST: usize = 4;
pub const LONGEST: usize = 200;

/// A change as the model wrote it; facts go by their number in the list it was given.
#[derive(Debug, Clone, PartialEq)]
pub enum Wish {
    Add(String),
    Update(usize, String),
    Remove(usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Verb {
    Add,
    Update,
    Remove,
}

const VERBS: [(&str, Verb); 13] = [
    ("add", Verb::Add),
    ("new", Verb::Add),
    ("remember", Verb::Add),
    ("store", Verb::Add),
    ("update", Verb::Update),
    ("change", Verb::Update),
    ("replace", Verb::Update),
    ("correct", Verb::Update),
    ("edit", Verb::Update),
    ("remove", Verb::Remove),
    ("delete", Verb::Remove),
    ("forget", Verb::Remove),
    ("drop", Verb::Remove),
];

/// A sentence without quotes, marks and a repeated label.
fn tidy(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut text = text.trim_matches(|c: char| {
        c.is_whitespace() || matches!(c, '"' | '`' | '*' | ':' | '-' | '\u{201c}' | '\u{201d}')
    });
    for label in ["fact:", "new fact:"] {
        if text
            .get(..label.len())
            .is_some_and(|h| h.eq_ignore_ascii_case(label))
        {
            text = text[label.len()..].trim();
        }
    }
    text.to_string()
}

fn wish(line: &str) -> Option<Wish> {
    // Bullets and the numbers of a list the model made around its answer.
    let line = line.replace("**", "");
    let line = line.trim_start_matches(|c: char| {
        c.is_whitespace()
            || c.is_ascii_digit()
            || matches!(c, '-' | '*' | '.' | ')' | '\u{2022}' | '`' | '>')
    });
    let end = line
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(line.len());
    let (head, rest) = line.split_at(end);
    let verb = VERBS
        .iter()
        .find(|(v, _)| head.eq_ignore_ascii_case(v))
        .map(|(_, verb)| *verb)?;
    if verb == Verb::Add {
        // "Add more detail" in a sentence of the model is no change.
        let marked = rest.trim_start().starts_with([':', '-']) || head == head.to_uppercase();
        return marked.then(|| Wish::Add(tidy(rest)));
    }
    let at = rest.find(|c: char| c.is_ascii_digit())?;
    // Only "fact", "#", "(" and the like may stand between the word and the number.
    if rest[..at].chars().filter(|c| c.is_alphabetic()).count() > 4 {
        return None;
    }
    let rest = &rest[at..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let number = rest[..end].parse().ok()?;
    if verb == Verb::Remove {
        return Some(Wish::Remove(number));
    }
    let text = rest[end..].trim_start_matches([']', ')', '.', ':', '-', ' ', '\u{2192}', '>', '=']);
    // Some write the old wording too.
    let text = ["->", "=>", "\u{2192}"]
        .iter()
        .find_map(|a| text.split_once(a).map(|(_, new)| new))
        .unwrap_or(text);
    Some(Wish::Update(number, tidy(text)))
}

/// The changes in a reply, one per line. Everything else in it is passed over.
pub fn parse(reply: &str) -> Vec<Wish> {
    let answer = reply.rsplit("</think>").next().unwrap_or(reply);
    answer.lines().filter_map(wish).collect()
}

const KEY_HEADS: [&str; 13] = [
    "sk-",
    "pk-",
    "ghp_",
    "gho_",
    "github_pat_",
    "akia",
    "aiza",
    "xoxb",
    "xoxp",
    "hf_",
    "glpat-",
    "npm_",
    "eyj",
];
const KEY_WORDS: &str = "api key|secret key|private key|access key|access token|auth token|\
bearer token|recovery code|recovery phrase|seed phrase|recovery key|passphrase|passwd|pwd|\
card number|security number|credentials|login code|passkey";

/// A piece of text that looks like a key: long, and letters and digits mixed.
fn keylike(token: &str) -> bool {
    let token = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let low = token.to_ascii_lowercase();
    if token.len() >= 12 && KEY_HEADS.iter().any(|h| low.starts_with(h)) {
        return true;
    }
    // Names of projects are long too, but made of short parts.
    token.split(['-', '_', '/', '+', '=']).any(|part| {
        let count = |is: fn(&char) -> bool| part.chars().filter(is).count();
        part.len() >= 16
            && part.chars().all(|c| c.is_ascii_alphanumeric())
            && count(char::is_ascii_digit) >= 3
            && count(char::is_ascii_alphabetic) >= 3
    })
}

/// The digits of each number in a text, read across spaces and dashes.
fn numbers(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for c in text.chars() {
        if c.is_ascii_digit() {
            if let Some(n) = out.last_mut() {
                n.push(c);
            }
        } else if !matches!(c, ' ' | '-') {
            out.push(String::new());
        }
    }
    out.retain(|n| !n.is_empty());
    out
}

/// A number with the check digit of payment cards.
fn card(number: &str) -> bool {
    if !(13..=19).contains(&number.len()) {
        return false;
    }
    let sum: u32 = number
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let d = u32::from(b - b'0');
            match i % 2 {
                0 => d,
                _ if d > 4 => d * 2 - 9,
                _ => d * 2,
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// Passwords, codes, keys and card numbers. Never stored, whoever asks for it.
pub fn secret(text: &str) -> bool {
    names_a_secret(text)
        || has(&words(text), KEY_WORDS)
        || text.contains("-----BEGIN")
        || text.split_whitespace().any(keylike)
        || numbers(text).iter().any(|n| card(n))
}

/// Private matters that are kept only when the person asked for exactly that.
const PRIVATE: &str = "diabetes|diabetic|cancer|tumor|tumour|hiv|aids|depression|depressed|\
anxiety|bipolar|adhd|autism|autistic|asthma|epilepsy|allergy|allergic|allergies|pregnant|\
pregnancy|miscarriage|disease|disorder|illness|diagnosed|diagnosis|medication|medicine|\
medicines|therapy|therapist|psychiatrist|surgery|disability|disabled|blood pressure|\
mental health|health|sick|addiction|alcoholic|suicidal|\
religion|religious|hindu|muslim|christian|sikh|jewish|jain|buddhist|atheist|caste|brahmin|\
dalit|politics|political|votes|voted|\
gay|lesbian|bisexual|transgender|queer|sexual|sexuality|\
aadhaar|aadhar|pan card|pan number|passport|driving licence|driving license|voter id|\
bank account|account number|ifsc|iban|upi id|salary|debt|loan|\
home address|street address|criminal|arrested|\
बीमारी|बीमार|मधुमेह|डायबिटीज|कैंसर|दवा|धर्म|जाति|आधार";

/// The private matters a text touches.
fn private(text: &str) -> Vec<String> {
    let have = words(text);
    let mut found: Vec<String> = PRIVATE
        .split('|')
        .filter(|p| has(&have, p))
        .map(str::to_string)
        .collect();
    // Phone, account and identity numbers.
    found.extend(numbers(text).into_iter().filter(|n| n.len() >= 9));
    found
}

/// The text of a fact as it may be stored, or nothing. `asked` is what the person asked to be
/// remembered, word for word.
pub fn sound(text: &str, asked: &str) -> Option<String> {
    let text = tidy(text);
    let length = text.chars().count();
    let marks = text
        .chars()
        .any(|c| c.is_control() || matches!(c, '<' | '>' | '\u{27e6}' | '\u{27e7}'));
    let empty = ["none", "nothing", "n/a", "no changes", "no change"]
        .iter()
        .any(|w| text.trim_end_matches('.').eq_ignore_ascii_case(w));
    if !(SHORTEST..=LONGEST).contains(&length) || marks || empty || secret(&text) {
        return None;
    }
    let allowed = private(asked);
    private(&text)
        .iter()
        .all(|p| allowed.contains(p))
        .then_some(text)
}

/// What the person asked for in the messages looked at.
#[derive(Debug, Clone, Default)]
pub struct Asked {
    /// The texts they wanted remembered.
    pub remember: String,
    /// They wanted something forgotten.
    pub forget: bool,
}

/// The wishes that count, tied to the facts they mean.
pub fn checked(wishes: Vec<Wish>, facts: &[Fact], asked: &Asked) -> Vec<Change> {
    let fact = |n: usize| n.checked_sub(1).and_then(|i| facts.get(i));
    let mut touched = Vec::new();
    let mut removed = 0;
    let mut out = Vec::new();
    for wish in wishes {
        if out.len() >= MOST_CHANGES {
            break;
        }
        let change = match wish {
            Wish::Add(text) => sound(&text, &asked.remember).map(Change::Add),
            Wish::Update(n, text) => fact(n).and_then(|f| {
                // What the fact says already was allowed before.
                let known = format!("{}\n{}", asked.remember, f.text);
                let text = sound(&text, &known)?;
                Some(Change::Update {
                    id: f.id.clone(),
                    was: f.text.clone(),
                    text,
                })
            }),
            Wish::Remove(n) => fact(n)
                .filter(|_| asked.forget || removed < MOST_REMOVED)
                .map(|f| Change::Remove {
                    id: f.id.clone(),
                    was: f.text.clone(),
                }),
        };
        let Some(change) = change else { continue };
        if let Change::Update { id, .. } | Change::Remove { id, .. } = &change {
            // The first word on a fact counts.
            if touched.contains(id) {
                continue;
            }
            touched.push(id.clone());
        }
        removed += usize::from(matches!(change, Change::Remove { .. }));
        out.push(change);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::repos::memory::Origin;

    fn facts(texts: &[&str]) -> Vec<Fact> {
        texts
            .iter()
            .enumerate()
            .map(|(i, t)| Fact {
                id: i.to_string(),
                text: (*t).into(),
                created_at: 0,
                updated_at: 0,
                origin: Origin::Chat,
            })
            .collect()
    }

    #[test]
    fn careless_answers_are_still_read() {
        let reply = "<think>ADD: no\nmaybe</think>Here are the changes:\n\
1. **ADD:** \"Works at a bank\"\n- update #3: Lives in Goa\n* UPDATE [2] - Has 2 dogs\n\
Remove fact 1\nDELETE 4.\nCHANGE 5: Likes tea -> Likes coffee\n\
Add more detail if you can.\nNOTHING";
        assert_eq!(
            parse(reply),
            [
                Wish::Add("Works at a bank".into()),
                Wish::Update(3, "Lives in Goa".into()),
                Wish::Update(2, "Has 2 dogs".into()),
                Wish::Remove(1),
                Wish::Remove(4),
                Wish::Update(5, "Likes coffee".into()),
            ]
        );
        assert_eq!(parse("NOTHING"), []);
        assert_eq!(parse("There is nothing to change here."), []);
    }

    #[test]
    fn changes_need_a_fact_and_count_once() {
        let known = facts(&["Lives in Pune", "Likes tea"]);
        let wishes = vec![
            Wish::Update(1, "Lives in Goa".into()),
            Wish::Remove(1),
            Wish::Remove(7),
            Wish::Remove(0),
        ];
        let got = checked(wishes, &known, &Asked::default());
        assert_eq!(got.len(), 1);
        assert!(matches!(&got[0], Change::Update { was, .. } if was == "Lives in Pune"));
    }

    #[test]
    fn one_look_changes_only_a_little() {
        let known = facts(&["Fact aa", "Fact bb", "Fact cc", "Fact dd", "Fact ee"]);
        let all = || (1..=5).map(Wish::Remove).collect::<Vec<_>>();
        let quiet = checked(all(), &known, &Asked::default());
        assert_eq!(quiet.len(), MOST_REMOVED);
        let asked = Asked {
            forget: true,
            ..Asked::default()
        };
        assert_eq!(checked(all(), &known, &asked).len(), 5);
        let many = (0..20).map(|n| Wish::Add(format!("Likes game {n}")));
        let got = checked(many.collect(), &known, &Asked::default());
        assert_eq!(got.len(), MOST_CHANGES);
    }

    #[test]
    fn secrets_are_never_kept() {
        for text in [
            "The password is hunter2",
            "OTP is 482913",
            "Uses the key sk-abcdefghij12345",
            concat!("Token ghp_", "16C7e42F292c6912E7710c838347Ae178B4a"),
            "Card 4111 1111 1111 1111",
            "Server a8f5f167f44f4964e6c998dee827110c",
        ] {
            assert_eq!(sound(text, text), None, "{text}");
        }
        assert!(sound("Works on github.com/acme/shop-frontend", "").is_some());
        assert!(sound("Works on acme-shop-frontend-2024-v2", "").is_some());
    }

    #[test]
    fn private_matters_need_to_be_asked_for() {
        assert_eq!(sound("Is diabetic", ""), None);
        assert!(sound("Is diabetic", "I'm diabetic").is_some());
        assert_eq!(sound("Is diabetic and depressed", "I'm diabetic"), None);
        assert_eq!(sound("Phone number is 98765 43210", ""), None);
        assert!(sound("Phone number is 98765 43210", "my number is 9876543210").is_some());
        // A fact that was allowed once can be worded anew.
        let known = facts(&["Is diabetic"]);
        let wish = vec![Wish::Update(1, "Is diabetic and avoids sugar".into())];
        assert_eq!(checked(wish, &known, &Asked::default()).len(), 1);
    }

    #[test]
    fn a_fact_is_one_short_plain_line() {
        assert_eq!(
            sound("  \"Likes\n tea\" ", "").as_deref(),
            Some("Likes tea")
        );
        assert_eq!(sound("None.", ""), None);
        assert_eq!(sound(&"word ".repeat(60), ""), None);
        assert_eq!(sound("Likes <aureo:run>", ""), None);
    }
}
