//! What a single line of a roadmap is. Every way small models are known to write it counts.

use super::plain_name;
use crate::agent::protocol::ask::listed;

/// "**Phase 2 -** Name" as the name alone.
pub fn phase_name(text: &str) -> String {
    let text = text.replace("**", "").replace('`', "");
    let text = text.trim();
    let lower = text.to_lowercase();
    let rest = if lower.starts_with("phase ") {
        &text["phase ".len()..]
    } else {
        text
    };
    let bare = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let cut = bare
        .trim_start()
        .strip_prefix([':', '.', ')', '-', '\u{2013}', '\u{2014}']);
    match cut {
        Some(name) if bare.len() < rest.len() => name.trim().to_string(),
        _ => text.to_string(),
    }
}

/// The phases written on one line.
pub fn phases_in(line: &str) -> Vec<String> {
    let by = ["|", "\u{2192}", "->", ";", ","]
        .into_iter()
        .find(|by| line.contains(by))
        .unwrap_or("|");
    line.split(by)
        .map(phase_name)
        .filter(|p| !p.is_empty())
        .collect()
}

/// The words behind "phases:".
pub fn phases_line(line: &str) -> Option<&str> {
    let line = line.trim_start_matches(['*', '#', '-', ' ']);
    let word = line.get(.."phases".len())?;
    let rest = line["phases".len()..].trim_start_matches('*').trim_start();
    let rest = rest
        .strip_prefix(':')
        .filter(|_| word.eq_ignore_ascii_case("phases"))?;
    Some(rest.trim_start_matches('*').trim())
}

/// The phases on a line whose first word was put into another language: "Phasen: A | B".
pub fn other_phases(line: &str) -> Option<&str> {
    let found = line.contains(" | ") && !line.starts_with('|') && !line.contains('`');
    found.then(|| line.split_once(": ").map_or(line, |(_, rest)| rest))
}

/// Level and words of a heading.
pub fn heading(line: &str) -> Option<(usize, String)> {
    let level = line.chars().take_while(|c| *c == '#').count();
    let words = line[level..].strip_prefix([' ', '\t'])?;
    if !(1..=6).contains(&level) {
        return None;
    }
    let words = words.trim().trim_end_matches('#').replace("**", "");
    let words = words.trim();
    let words = ["[ ] ", "[x] "]
        .iter()
        .find_map(|b| words.strip_prefix(b))
        .unwrap_or(words);
    Some((level, words.trim().to_string()))
}

/// "1. Variables" or "Topic 1: Variables" as "Variables".
pub fn topic_title(words: &str) -> String {
    let lower = words.to_lowercase();
    let rest = if lower.starts_with("topic ") {
        &words["topic ".len()..]
    } else {
        words
    };
    let bare = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let cut = bare.strip_prefix([':', '.', ')']);
    match cut {
        // "3.5 Generics" is a title of its own.
        Some(t) if bare.len() < rest.len() && t.starts_with(' ') => t.trim().to_string(),
        _ => words.to_string(),
    }
}

/// A heading over the questions, which is no topic.
pub fn over_quiz(title: &str) -> bool {
    let title = plain_name(title);
    [
        "quiz",
        "quickquiz",
        "quizquestions",
        "questions",
        "test",
        "knowledgecheck",
        "checkyourself",
    ]
    .contains(&title.as_str())
}

/// The words of a line that asks a question: "? What", "Q1: What", "**Question 2.** What".
pub fn question(line: &str) -> Option<String> {
    if let Some(rest) = line.strip_prefix('?') {
        // "??" is an operator.
        let rest = Some(rest).filter(|r| !r.starts_with('?'))?;
        return (!rest.trim().is_empty()).then(|| rest.trim().to_string());
    }
    let bare = line.replace("**", "");
    let lower = bare.to_ascii_lowercase();
    let word = ["question", "q"]
        .into_iter()
        .find(|w| lower.starts_with(w))?;
    let rest = bare[word.len()..].trim_start();
    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let after = after.strip_prefix([':', '.', ')'])?.trim();
    (!after.is_empty()).then(|| after.to_string())
}

/// An option and whether it is marked as the right one.
pub fn option(line: &str) -> Option<(String, bool)> {
    let t = line.trim();
    // "- [x] words", "1. [X] words" or "+ words".
    let ticked = t.find("[x]").or_else(|| t.find("[X]"));
    let mut right = ticked.is_some_and(|i| i < 5) || t.starts_with("+ ");
    let plus = t.strip_prefix("+ ");
    let words = plus
        .or_else(|| listed(t))
        .or_else(|| lettered(t).map(|(_, w)| w))?;
    let words = ["[x] ", "[X] ", "[ ] "]
        .iter()
        .find_map(|b| words.strip_prefix(b))
        .unwrap_or(words)
        .trim();
    let lower = words.to_lowercase();
    let mut end = words.len();
    for mark in [
        "(correct)",
        "(right)",
        "(correct answer)",
        "\u{2713}",
        "\u{2714}",
        "\u{2705}",
    ] {
        if lower.len() == words.len() && lower.ends_with(mark) {
            (end, right) = (words.len() - mark.len(), true);
        }
    }
    let words = words[..end].trim();
    let words = lettered(words).map_or(words, |(_, w)| w);
    (!words.is_empty()).then(|| (words.to_string(), right))
}

/// "B) words" as the letter and the words.
pub fn lettered(line: &str) -> Option<(usize, &str)> {
    let line = line.trim_start_matches("**");
    let letter = line.chars().next().filter(char::is_ascii_alphabetic)?;
    let rest = line[1..]
        .strip_prefix([')', '.'])
        .filter(|r| r.starts_with([' ', '*']))?;
    let at = (letter.to_ascii_lowercase() as usize) - ('a' as usize);
    Some((at, rest.trim_matches('*').trim()))
}

/// What a line such as "Answer: B" says.
pub fn told_answer(line: &str) -> Option<String> {
    let bare = line.trim_start_matches("- ").replace("**", "");
    let lower = bare.to_ascii_lowercase();
    ["answer:", "correct answer:", "correct:", "right answer:"]
        .iter()
        .find(|w| lower.starts_with(**w))
        .map(|w| bare[w.len()..].trim().to_string())
}

/// The words of an explanation: "! Because", "Why: because".
pub fn because(line: &str) -> Option<String> {
    let bare = line.trim_start_matches("- ").replace("**", "");
    if line.starts_with("![") {
        return None;
    }
    if let Some(rest) = bare.strip_prefix(['!', '>']) {
        return Some(rest.trim().to_string());
    }
    let lower = bare.to_ascii_lowercase();
    ["why:", "explanation:", "reason:"]
        .iter()
        .find(|w| lower.starts_with(**w))
        .map(|w| bare[w.len()..].trim().to_string())
}
