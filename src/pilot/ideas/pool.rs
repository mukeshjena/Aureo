//! Built-in suggestions, for when no model has written any yet.

use super::{pack, Block, Board, Idea, Kind, Shape, Size};

/// Suggestions taken of each kind.
const EACH: usize = 3;
/// Ways to put a board together.
const PLANS: [&[(Shape, usize)]; 10] = [
    &[(Shape::Bento, 7), (Shape::Duo, 2)],
    &[(Shape::Hero, 1), (Shape::Bento, 6)],
    &[(Shape::Chips, 3), (Shape::Bento, 6)],
    &[(Shape::Hero, 1), (Shape::Duo, 2), (Shape::List, 3)],
    &[(Shape::Mosaic, 3), (Shape::Rail, 5)],
    &[(Shape::Duo, 2), (Shape::Chips, 4), (Shape::Rail, 3)],
    &[(Shape::Rail, 4), (Shape::Grid, 4)],
    &[(Shape::Hero, 1), (Shape::Chips, 5), (Shape::Duo, 2)],
    &[(Shape::Grid, 4), (Shape::List, 3)],
    &[(Shape::Chips, 3), (Shape::Mosaic, 3), (Shape::List, 3)],
];

const ASK: [(&str, &str); 24] = [
    ("chart", "What is the gold price today?"),
    ("bulb", "Explain inflation in simple words"),
    ("globe", "What is in the news today?"),
    ("sun", "Do I need an umbrella today?"),
    ("star", "Tell me something surprising about space"),
    ("search", "Which phones came out this month?"),
    ("bulb", "Why do we dream?"),
    ("list", "Give me three quick dinner ideas"),
    (
        "globe",
        "Which countries can I visit in winter for little money?",
    ),
    ("chart", "How do I start saving with a small salary?"),
    ("bulb", "Teach me one new word"),
    ("star", "What happened on this day in history?"),
    ("search", "Which films are worth watching this week?"),
    ("moon", "How can I fall asleep faster?"),
    ("bolt", "Give me a ten-minute workout"),
    ("chat", "Tell me a joke I have not heard"),
    ("bulb", "How does the internet reach my phone?"),
    ("globe", "How many people live on Earth now?"),
    ("list", "What should I pack for two days away?"),
    ("chart", "How much water should I drink a day?"),
    ("star", "Give me a riddle to solve"),
    ("search", "What is new in AI this week?"),
    ("bulb", "Explain black holes like I am ten"),
    ("chat", "How do I say thank you in five languages?"),
];

const MAKE: [(&str, &str); 22] = [
    ("app", "Make a to-do app"),
    ("file", "Make a one-page PDF about healthy breakfasts"),
    ("bell", "Every weekday at 8 read me the news"),
    ("play", "Make a snake game I can play"),
    ("chart", "Make a sheet to track my spending"),
    ("picture", "Make slides about the solar system"),
    ("app", "Make a tip calculator"),
    ("list", "Make a weekly meal plan as a PDF"),
    ("play", "Make a memory card game"),
    ("clock", "Make a focus timer app"),
    ("file", "Make a simple invoice as a PDF"),
    ("globe", "Make a web page about Kyoto"),
    ("bulb", "Make a quiz about world capitals"),
    ("app", "Make a water reminder app"),
    ("chart", "Make a sheet for my gym progress"),
    ("picture", "Make slides that explain solar power"),
    ("play", "Make a tic-tac-toe game"),
    ("file", "Make a packing list as a PDF"),
    ("app", "Make a unit converter"),
    ("moon", "Every night at 10 remind me to sleep"),
    ("code", "Make a small page that shows a clock"),
    ("list", "Make a study plan for one month as a PDF"),
];

const PHONE: [(&str, &str); 22] = [
    ("music", "Play lofi music on YouTube"),
    ("clock", "Set an alarm for 7 in the morning"),
    ("map", "Show caf\u{e9}s near me on the map"),
    ("bolt", "Turn on the torch"),
    ("clock", "Set a timer for 10 minutes"),
    ("sun", "Turn the brightness down to 30"),
    ("camera", "Open the camera"),
    ("map", "Find a pharmacy near me"),
    ("speaker", "Set the volume to 40"),
    ("play", "Find a cooking video on YouTube"),
    ("bell", "Turn on do not disturb"),
    ("map", "Show parks near me on the map"),
    ("music", "Play calm piano music on YouTube"),
    ("clock", "Set a timer for a 20-minute nap"),
    ("phone", "How full is my battery?"),
    ("map", "Show petrol stations near me"),
    ("play", "Find a yoga video for beginners on YouTube"),
    ("app", "Open the calculator"),
    ("phone", "Open the Wi-Fi settings"),
    ("speaker", "Put the phone on vibrate"),
    ("music", "Play rain sounds on YouTube"),
    ("app", "Open the calendar"),
];

fn titles(part: &str) -> [(&'static str, &'static str); 4] {
    match part {
        "morning" => [
            ("Good morning", "What shall we do first?"),
            ("A fresh start", "Small things that make the day easier"),
            ("Up and running", "Say it, and it is on its way"),
            ("Morning ideas", "Pick one while the coffee gets ready"),
        ],
        "afternoon" => [
            ("Good afternoon", "How can I help?"),
            ("Take a breather", "Let me do the next thing"),
            ("Halfway there", "Something useful, or something fun"),
            ("Lean back", "One tap and I am on it"),
        ],
        "evening" => [
            ("Good evening", "What shall we do tonight?"),
            ("Slow down", "Ideas for the rest of the day"),
            ("Time for you", "Music, a game, or something new"),
            ("One more thing", "Then the day is done"),
        ],
        _ => [
            ("Still awake?", "Quiet things for quiet hours"),
            ("Night owl", "What is on your mind?"),
            ("Night thoughts", "Ask what you always wanted to know"),
            ("After midnight", "I am awake too"),
        ],
    }
}

/// A board of built-in ones: those not seen lately first, from a place that `dice` decides, put
/// together in another way than `last`.
pub fn mix(part: &str, seen: &[String], last: &[Shape], dice: u64) -> Board {
    let take = |kind: Kind, all: &[(&str, &str)], salt: u64| {
        let from = (dice.wrapping_mul(2_654_435_761).wrapping_add(salt) >> 5) as usize % all.len();
        // Steps that share no divisor with the length reach every one of them.
        let mut order: Vec<_> = (0..all.len())
            .map(|i| all[(from + i * 5) % all.len()])
            .collect();
        order.sort_by_key(|(_, text)| seen.iter().rposition(|s| s == text).map_or(0, |at| at + 1));
        let idea = |(icon, text): (&str, &str)| Idea {
            kind,
            icon: icon.to_string(),
            text: text.to_string(),
            size: Size::Small,
        };
        order.into_iter().take(EACH).map(idea).collect::<Vec<_>>()
    };
    let kinds = [
        take(Kind::Ask, &ASK, 0),
        take(Kind::Make, &MAKE, 977),
        take(Kind::Phone, &PHONE, 3_331),
    ];
    // One of each kind after the other, so every block has some of all.
    let mut ideas = (0..EACH).flat_map(|at| kinds.iter().map(move |k| k[at].clone()));
    let same = |plan: &[(Shape, usize)]| plan.iter().map(|p| p.0).eq(last.iter().copied());
    let start = (dice % PLANS.len() as u64) as usize;
    let plan = PLANS
        .iter()
        .cycle()
        .skip(start)
        .find(|p| !same(p))
        .unwrap_or(&PLANS[0]);
    let titles = titles(part);
    let (title, line) = titles[(dice / 7 % titles.len() as u64) as usize];
    let hue = dice / 31 % 360;
    Board {
        title: title.to_string(),
        line: line.to_string(),
        hues: (hue, (hue + 40 + dice / 977 % 80) % 360),
        blocks: plan
            .iter()
            .map(|(shape, n)| {
                let mut ideas: Vec<Idea> = ideas.by_ref().take(*n).collect();
                if *shape == Shape::Bento {
                    // Any row of sizes will do, they are made to fit.
                    for (i, idea) in ideas.iter_mut().enumerate() {
                        let sizes = [Size::Tall, Size::Wide, Size::Small, Size::Tall, Size::Small];
                        idea.size = sizes[(dice >> (i * 3 + 9)) as usize % sizes.len()];
                    }
                    pack(&mut ideas);
                }
                Block {
                    shape: *shape,
                    title: String::new(),
                    ideas,
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ICONS;
    use super::*;

    #[test]
    fn all_are_well_formed() {
        for (icon, text) in ASK.iter().chain(&MAKE).chain(&PHONE) {
            assert!(ICONS.contains(icon), "{icon}");
            assert!(text.len() < 70, "{text}");
        }
        for n in [ASK.len(), MAKE.len(), PHONE.len()] {
            assert!(n % 5 != 0);
        }
        for plan in PLANS {
            assert!(plan.iter().map(|p| p.1).sum::<usize>() <= 3 * EACH);
        }
    }
}
