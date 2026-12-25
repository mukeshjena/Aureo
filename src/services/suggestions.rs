//! Greetings and starter ideas for an empty chat, written by the model. One request fills a
//! batch that many new chats draw from, so it costs little of the daily allowance.

use serde::{Deserialize, Serialize};

/// How long a batch is used before a new one is asked for.
pub const FRESH_SECS: i64 = 3 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Greeting {
    pub hello: String,
    pub question: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Idea {
    pub emoji: String,
    pub title: String,
    pub about: String,
    /// Text placed in the message box when the card is tapped.
    pub prompt: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Batch {
    pub greetings: Vec<Greeting>,
    pub ideas: Vec<Idea>,
    /// When it was written, and for which part of the day.
    #[serde(default)]
    pub made: i64,
    #[serde(default)]
    pub part: String,
}

impl Batch {
    pub fn stale(&self, now: i64, part: &str) -> bool {
        now - self.made > FRESH_SECS || self.part != part
    }

    /// The greeting and the idea for chat session number `session`; the next session
    /// gets the next ones.
    pub fn pick(&self, session: usize) -> (Option<Greeting>, Option<Idea>) {
        (
            self.greetings
                .get(session % self.greetings.len().max(1))
                .map(|g| greeting(&natural(&g.hello), &g.question)),
            self.ideas.get(session % self.ideas.len().max(1)).cloned(),
        )
    }
}

pub fn part_of_day(hour: u32) -> &'static str {
    match hour {
        5..=11 => "morning",
        12..=16 => "afternoon",
        17..=22 => "evening",
        _ => "late night",
    }
}

/// "Good late night" is not something people say, but models write it, and "Good night" is a
/// goodbye.
fn natural(hello: &str) -> String {
    for odd in ["good late night", "good night", "good midnight"] {
        if let Some(rest) = hello
            .get(odd.len()..)
            .filter(|_| hello.to_lowercase().starts_with(odd))
        {
            return format!("Good evening{rest}");
        }
    }
    hello.to_string()
}

fn greeting(hello: &str, question: &str) -> Greeting {
    Greeting {
        hello: hello.to_string(),
        question: question.to_string(),
    }
}

fn idea(emoji: &str, title: &str, about: &str, prompt: &str) -> Idea {
    Idea {
        emoji: emoji.to_string(),
        title: title.to_string(),
        about: about.to_string(),
        prompt: format!("{} ", prompt.trim_end()),
    }
}

/// Built-in cards for the time of day, shown when no model can write new ones.
pub fn defaults(part: &str) -> Batch {
    let (hello, question) = match part {
        "morning" => (
            "Good morning \u{2600}\u{fe0f}",
            "What\u{2019}s on your mind?",
        ),
        "afternoon" => ("Good afternoon", "What are you working on?"),
        "evening" => ("Good evening \u{1f319}", "How can I help tonight?"),
        _ => ("Hey, night owl \u{1f971}", "What\u{2019}s keeping you up?"),
    };
    let first = match part {
        "morning" => idea(
            "",
            "Plan my day",
            "Turn a to-do list into a schedule",
            "Plan my day around:",
        ),
        "afternoon" => idea(
            "",
            "Unblock a task",
            "Get past what is slowing you down",
            "I am stuck on",
        ),
        "evening" => idea(
            "",
            "Wrap up the day",
            "Summarise what got done",
            "Help me summarise my day:",
        ),
        _ => idea(
            "",
            "Think it through",
            "Talk over what is on your mind",
            "I keep thinking about",
        ),
    };
    Batch {
        greetings: vec![greeting(hello, question)],
        ideas: vec![
            first,
            idea(
                "",
                "Debug an error",
                "Paste it and get the cause and a fix",
                "Help me debug this error:",
            ),
            idea(
                "",
                "Write code",
                "Describe a function and get it written",
                "Write a function that",
            ),
            idea(
                "",
                "Explain a topic",
                "Any subject, in simple terms",
                "Explain in simple terms:",
            ),
        ],
        made: 0,
        part: part.to_string(),
    }
}

/// The request for a new batch, one card per line so cards can show as they arrive.
/// `salt` keeps successive batches from repeating.
pub fn prompt(part: &str, salt: i64) -> String {
    format!(
        "Write the start screen of a chat assistant for the {part}. Output only these lines, fields \
separated by |, nothing else. First 4 idea lines, then 4 greeting lines, then 4 more idea lines.\n\
I|one emoji|title of up to 4 words|up to 6 words about it|the opening words the user would send\n\
G|natural greeting of up to 4 words|question of up to 7 words\n\
Spread the ideas across very different subjects such as coding, writing, learning, planning, \
cooking, travel, health, money and fun. Be specific and surprising. Variation number {salt}."
    )
}

/// Reads the lines of a reply. While it is still arriving, the unfinished last line is left out.
pub fn parse(reply: &str, finished: bool) -> Batch {
    let whole = if finished {
        reply
    } else {
        reply.rfind('\n').map_or("", |end| &reply[..end])
    };
    let mut batch = Batch::default();
    for line in whole.lines() {
        let mut f: Vec<&str> = line.split('|').map(str::trim).collect();
        // Models often leave the leading tag out; the number of fields tells the line apart.
        if matches!(f.first(), Some(&("I" | "G"))) {
            f.remove(0);
        }
        match f.as_slice() {
            [hello, question] if !hello.is_empty() => {
                batch.greetings.push(greeting(hello, question));
            }
            [emoji, title, about, prompt] if !title.is_empty() && !prompt.is_empty() => {
                batch.ideas.push(idea(emoji, title, about, prompt));
            }
            _ => {}
        }
    }
    batch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_read_as_they_arrive_and_each_session_gets_the_next_card() {
        let mut reply = String::from("Sure!\nG|Hi|Well?\n");
        for i in 0..8 {
            reply.push_str(&format!("I|x|t{i}|about|Tell me\n"));
        }
        reply.push_str("I|x|half|abo");
        let early = parse(&reply, false);
        assert_eq!(early.ideas.len(), 8);
        let title = |n| early.pick(n).1.expect("idea").title;
        assert_eq!(
            (title(0), title(1), title(8)),
            ("t0".into(), "t1".into(), "t0".into())
        );
        assert_eq!(early.pick(3).0.expect("greeting").hello, "Hi");
        assert_eq!(early.pick(0).1.expect("idea").prompt, "Tell me ");
        for (odd, said) in [
            ("Good late night.", "Good evening."),
            ("good night, Sam", "Good evening, Sam"),
            ("Hey, night owl \u{1f971}", "Hey, night owl \u{1f971}"),
        ] {
            assert_eq!(natural(odd), said);
        }
        // Lines without their tags are read too.
        let bare = parse("Hi|Well?\n\u{1f9ea}|Title|about|Tell me", true);
        assert_eq!((bare.greetings.len(), bare.ideas.len()), (1, 1));
        for part in ["morning", "afternoon", "evening", "late night"] {
            assert!(defaults(part).pick(5).1.is_some() && defaults(part).pick(5).0.is_some());
        }
        assert!(parse("no cards here", true).pick(0).1.is_none());
        assert!(early.stale(FRESH_SECS + 1, ""));
    }

    #[test]
    fn every_hour_has_a_part_of_day() {
        assert_eq!(
            [2, 5, 12, 17, 23].map(part_of_day),
            [
                "late night",
                "morning",
                "afternoon",
                "evening",
                "late night"
            ]
        );
    }
}
