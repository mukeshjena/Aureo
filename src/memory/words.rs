//! What can be told from the words alone, without a model: whether a message says something
//! about the person, and the plain orders to remember or forget something.

use std::collections::BTreeSet;

use crate::pilot::words;
use crate::storage::repos::memory::meaning;

/// What the person asked of the memory in so many words.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    Remember(String),
    Forget(String),
    ForgetAll,
}

/// The words of a message without code, which says nothing about the person.
pub fn prose(text: &str) -> String {
    text.split("```")
        .step_by(2)
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\u{2019}', "'")
}

/// Ways to ask for something that use "me" and "I" without telling anything.
const ASKING: [&str; 22] = [
    "tell me",
    "give me",
    "show me",
    "help me",
    "teach me",
    "send me",
    "write me",
    "make me",
    "let me know",
    "explain to me",
    "how do i",
    "how can i",
    "how should i",
    "how would i",
    "what do i",
    "what should i",
    "where do i",
    "can i",
    "could i",
    "should i",
    "do i",
    "may i",
];

const ABOUT_ONESELF: &str = "i|i'm|im|i've|i'd|i'll|my|mine|me|myself|we|we're|our|\
always|never|prefer|remember|forget|memory|yaad|bhool|bhul|\
mera|meri|mere|mujhe|mujhko|mujhse|maine|hum|humara|hamara|hamari|hamare|\
मैं|मैंने|मेरा|मेरी|मेरे|मुझे|मुझको|मुझसे|हम|हमारा|हमारी|हमारे|याद|भूल";

/// Words that make "main" the Hindi "I" and not the English "main".
const HINDI: &str = "hu|hun|hoon|hai|hain|mein|ka|ki|ke|ko|se|aur|nahi|rehta|rehti|karta|karti|\
kaam|naam|chahta|chahti|raha|rahi";

/// True when a message may say something about the person that is worth a closer look.
pub fn personal(text: &str) -> bool {
    let mut plain = words(&prose(text)).join(" ");
    for phrase in ASKING {
        plain = format!(" {plain} ").replace(&format!(" {phrase} "), " ");
    }
    let have = words(&plain);
    let hindi_i = have.iter().any(|w| w == "main") && crate::pilot::has(&have, HINDI);
    hindi_i || crate::pilot::has(&have, ABOUT_ONESELF)
}

/// Titles whose dot does not end a sentence.
const TITLES: [&str; 7] = ["dr", "mr", "mrs", "ms", "st", "prof", "no"];

/// The sentences of a text, without what ends them, and whether each was a question.
fn sentences(text: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut now = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let ends = match c {
            '\n' | '!' | '?' | '\u{964}' => true,
            '.' => {
                let last = now.rsplit([' ', '.']).next().unwrap_or_default();
                let title = TITLES.contains(&last.to_lowercase().as_str());
                !title && chars.peek().is_none_or(|n| n.is_whitespace())
            }
            _ => false,
        };
        if !ends {
            now.push(c);
            continue;
        }
        out.push((std::mem::take(&mut now), c == '?'));
    }
    out.push((now, false));
    out.iter()
        .map(|(s, asks)| {
            let s = s.trim().trim_end_matches([',', ';', ':', '-']);
            (s.trim().to_string(), *asks)
        })
        .filter(|(s, _)| !s.is_empty())
        .collect()
}

/// Politeness and links before an order.
const LEAD: [&str; 16] = [
    "please ",
    "pls ",
    "plz ",
    "hey ",
    "hi ",
    "ok ",
    "okay ",
    "and ",
    "also ",
    "so ",
    "now ",
    "just ",
    "can you ",
    "could you ",
    "will you ",
    "aureo ",
];

/// Orders that take what follows as it is.
const REMEMBER: [&str; 24] = [
    "remember that ",
    "remember this: ",
    "remember this, ",
    "remember: ",
    "keep in mind that ",
    "keep in mind: ",
    "don't forget that ",
    "do not forget that ",
    "make a note that ",
    "save to memory: ",
    "save to memory that ",
    "save to your memory that ",
    "add to memory: ",
    "add to memory that ",
    "add to your memory that ",
    "yaad rakhna ki ",
    "yaad rakhna ke ",
    "yaad rakho ki ",
    "yaad rakhna ",
    "yaad rakho ",
    "याद रखना कि ",
    "याद रखो कि ",
    "याद रखना ",
    "याद रखो ",
];
/// Orders that count only when the person goes on about themselves.
const REMEMBER_MINE: [&str; 4] = ["remember ", "note that ", "don't forget ", "keep in mind "];
/// The same at the end of what is to be kept.
const REMEMBER_AFTER: [&str; 9] = [
    " remember that",
    " remember this",
    " please remember",
    " keep that in mind",
    " yaad rakhna",
    " yaad rakho",
    " याद रखना",
    " याद रखो",
    " याद रखें",
];
/// "Remember that time we ..." tells a story; it is no order.
const STORY: [&str; 9] = [
    "time ",
    "day ",
    "one ",
    "when ",
    "movie ",
    "guy ",
    "song ",
    "you said ",
    "we talked ",
];
const MINE: [&str; 15] = [
    "i ",
    "i'm ",
    "i've ",
    "i'd ",
    "my ",
    "me ",
    "we ",
    "our ",
    "mera ",
    "meri ",
    "mere ",
    "main ",
    "मेरा ",
    "मेरी ",
    "मैं ",
];

const FORGET_ALL: &str = "forget me|forget everything|forget all|\
forget everything about me|forget all about me|forget everything you know about me|\
forget all you know about me|forget what you know about me|forget everything you know|\
forget everything you remember about me|clear your memory|clear my memory|wipe your memory|\
erase your memory|delete your memory|delete all memories|delete all your memories|\
mere baare mein sab bhool jao|mere bare me sab bhul jao|sab kuch bhool jao|\
मेरे बारे में सब भूल जाओ|मेरे बारे में सब कुछ भूल जाओ";
/// Said alone they may mean the talk and not the memory.
const UNSURE: &str = "forget me|forget everything|forget all|sab kuch bhool jao";

const FORGET: [&str; 14] = [
    "forget the fact that ",
    "forget everything you know about ",
    "forget what you know about ",
    "forget everything about ",
    "forget what i told you about ",
    "forget that ",
    "forget about ",
    "forget ",
    "bhool jao ki ",
    "bhool jao ",
    "bhul jao ki ",
    "bhul jao ",
    "भूल जाओ कि ",
    "भूल जाओ ",
];
/// Orders that name the memory itself, so what follows need not be about "my" something.
const FORGET_SURE: usize = 3;
const FORGET_AFTER: [&str; 4] = [" bhool jao", " bhul jao", " भूल जाओ", " भूल जाइए"];
const OUT_OF_MEMORY: [&str; 4] = [
    " from your memory",
    " from my memory",
    " from memory",
    " from the memory",
];

fn starts<'a>(text: &'a str, low: &str, heads: &[&str]) -> Option<(usize, &'a str)> {
    // Lower case is ASCII only, so both texts have the same places.
    let at = heads.iter().position(|h| low.starts_with(h))?;
    Some((at, text[heads[at].len()..].trim()))
}

fn begins_with(low: &str, heads: &[&str]) -> bool {
    heads.iter().any(|h| format!("{low} ").starts_with(h))
}

/// What is to be kept, as a sentence of its own. One word tells nothing.
fn kept(text: &str) -> Option<String> {
    let text = text.trim().trim_matches(['"', ',', ':']).trim();
    if text.split_whitespace().count() < 2 {
        return None;
    }
    let mut chars = text.chars();
    let first = chars.next()?.to_uppercase().collect::<String>();
    Some(first + chars.as_str())
}

fn order(sentence: &str) -> Option<Order> {
    let mut text = sentence.trim();
    while let Some(lead) = {
        let low = text.to_ascii_lowercase();
        LEAD.iter().find(|l| low.starts_with(*l)).map(|l| l.len())
    } {
        text = text[lead..].trim_start();
    }
    let low = text.to_ascii_lowercase();
    if FORGET_ALL.split('|').any(|p| p == low) {
        return (!UNSURE.split('|').any(|p| p == low)).then_some(Order::ForgetAll);
    }
    if let Some((_, rest)) = starts(text, &low, &["remove ", "delete ", "erase "]) {
        let rest_low = rest.to_ascii_lowercase();
        let end = OUT_OF_MEMORY.iter().find(|e| rest_low.ends_with(*e))?;
        return Some(Order::Forget(rest[..rest.len() - end.len()].to_string()));
    }
    if let Some((_, rest)) = starts(text, &low, &REMEMBER) {
        let story = begins_with(&rest.to_ascii_lowercase(), &STORY);
        return kept(rest).filter(|_| !story).map(Order::Remember);
    }
    if let Some((_, rest)) = starts(text, &low, &REMEMBER_MINE) {
        let mine = begins_with(&rest.to_ascii_lowercase(), &MINE);
        return kept(rest).filter(|_| mine).map(Order::Remember);
    }
    if let Some((which, rest)) = starts(text, &low, &FORGET) {
        let mine = which < FORGET_SURE || begins_with(&rest.to_ascii_lowercase(), &MINE);
        return mine.then(|| Order::Forget(rest.to_string()));
    }
    if let Some(end) = REMEMBER_AFTER.iter().find(|e| low.ends_with(*e)) {
        return kept(&text[..text.len() - end.len()]).map(Order::Remember);
    }
    let end = FORGET_AFTER.iter().find(|e| low.ends_with(*e))?;
    let rest = &text[..text.len() - end.len()];
    begins_with(&rest.to_ascii_lowercase(), &MINE).then(|| Order::Forget(rest.to_string()))
}

/// The orders to the memory in a message, in their order. Questions are none.
pub fn orders(text: &str) -> Vec<Order> {
    sentences(&prose(text))
        .iter()
        .filter(|(_, asks)| !asks)
        .filter_map(|(s, _)| order(s))
        .collect()
}

/// Words of a request to forget that name nothing.
const VAGUE: [&str; 33] = [
    "that", "this", "it", "about", "what", "you", "me", "to", "in", "at", "of", "on", "for", "and",
    "am", "do", "was", "have", "has", "had", "said", "told", "last", "previous", "question",
    "message", "ki", "ka", "hai", "all", "mera", "meri", "mere",
];

/// The facts a request to forget is about. Nothing when that is not clear: a model reads the
/// request again later and decides with more care.
pub fn meant<'a>(request: &str, facts: &[&'a str]) -> Vec<&'a str> {
    let want: BTreeSet<String> = meaning(&prose(request))
        .into_iter()
        .filter(|w| !VAGUE.contains(&w.as_str()))
        .collect();
    if want.is_empty() {
        return Vec::new();
    }
    let found: Vec<&str> = facts
        .iter()
        .copied()
        .filter(|f| {
            let have = meaning(f);
            let hits = want.iter().filter(|w| have.contains(*w)).count();
            hits == want.len() || (hits >= 2 && hits * 10 >= want.len() * 6)
        })
        .collect();
    // One word that fits several facts does not say which of them.
    let clear = found.len() <= 1 || (want.len() >= 2 && found.len() <= 3);
    if clear {
        found
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keeps(text: &str) -> Option<String> {
        match orders(text).into_iter().next() {
            Some(Order::Remember(t)) => Some(t),
            _ => None,
        }
    }

    #[test]
    fn personal_messages_are_told_from_plain_questions() {
        for yes in [
            "I work at a bank",
            "my sister is visiting",
            "call me Ravi",
            "Main Pune mein rehta hoon",
            "mujhe chai pasand hai",
            "मैं दिल्ली में रहता हूँ",
            "Always use tabs",
        ] {
            assert!(personal(yes), "{yes}");
        }
        for no in [
            "What is the capital of France?",
            "tell me a joke",
            "How do I sort a list in Rust?",
            "the main function does not compile",
            "fix this:\n```\nlet my = i;\n```",
        ] {
            assert!(!personal(no), "{no}");
        }
    }

    #[test]
    fn orders_to_remember_are_taken_in_the_persons_words() {
        let t = "Please remember that my sister is called Rhea. Now plan her party.";
        assert_eq!(keeps(t).as_deref(), Some("My sister is called Rhea"));
        assert_eq!(
            keeps("remember I'm allergic to nuts").as_deref(),
            Some("I'm allergic to nuts")
        );
        assert_eq!(
            keeps("My doctor is Dr. Rao, remember that.").as_deref(),
            Some("My doctor is Dr. Rao")
        );
        assert_eq!(
            keeps("yaad rakhna ki mera naam Ravi hai").as_deref(),
            Some("Mera naam Ravi hai")
        );
        assert_eq!(
            keeps("मेरा नाम रवि है याद रखना").as_deref(),
            Some("मेरा नाम रवि है")
        );
    }

    #[test]
    fn talk_about_remembering_is_no_order() {
        for no in [
            "Do you remember that my name is Ravi?",
            "remember that time we went to Goa",
            "I can't remember the name of that song",
            "Remember to close the file",
            "remember that",
            "forget it",
            "forget that idea",
            "Forget about Python, use Rust",
            "forget everything",
        ] {
            assert_eq!(orders(no), [], "{no}");
        }
    }

    #[test]
    fn orders_to_forget_are_understood() {
        let is = |t: &str, want: &str| {
            assert_eq!(orders(t), [Order::Forget(want.into())], "{t}");
        };
        is("Forget that I like tea", "I like tea");
        is("forget my address", "my address");
        is("Forget what you know about Acme", "Acme");
        is("remove my birthday from your memory", "my birthday");
        is("mera address bhool jao", "mera address");
        for all in [
            "Forget everything about me.",
            "please forget everything you know about me",
            "मेरे बारे में सब भूल जाओ",
        ] {
            assert_eq!(orders(all), [Order::ForgetAll], "{all}");
        }
    }

    #[test]
    fn only_clear_requests_pick_facts() {
        let facts = [
            "Likes green tea",
            "Sister's name is Rhea",
            "Brother's name is Amit",
            "Lives in Pune",
        ];
        assert_eq!(meant("I like tea", &facts), ["Likes green tea"]);
        assert_eq!(meant("that I live in Pune", &facts), ["Lives in Pune"]);
        // Two facts hold a name; which one is meant is not clear.
        assert!(meant("my name", &facts).is_empty());
        assert!(meant("my last question", &facts).is_empty());
    }
}
