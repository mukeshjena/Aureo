use super::instant::{instant, is_stop};
use super::*;

fn read(line: &str) -> Command {
    match parse_line(line) {
        Line::Command(c) => c,
        other => panic!("{line:?} gave {other:?}"),
    }
}

fn unknown(line: &str) {
    assert!(matches!(parse_line(line), Line::Unknown(_)), "{line:?}");
}

#[test]
fn messy_lines_are_understood() {
    let tap = Command::Tap(Spot::Item(5));
    for line in [
        "tap 5",
        "tap #5",
        "click #5",
        "- Tap #5",
        "2. tap #5",
        "3) `tap #5`",
        "**tap #5**",
        "TAP: #5",
        "tap(5)",
        "tap [5]",
        "tap item 5",
        "tap #5 \"Send\"",
        "  \u{2022} tap #5",
    ] {
        assert_eq!(read(line), tap, "{line}");
    }
    assert_eq!(read("tap 100 200"), Command::Tap(Spot::At(100, 200)));
    assert_eq!(read("hold 10, 20"), Command::Hold(Spot::At(10, 20)));
    let hi = |n| Command::Type {
        n,
        text: "hi there".into(),
    };
    assert_eq!(read("type #3 \"hi there\""), hi(Some(3)));
    assert_eq!(read("type 3 \u{201c}hi there\u{201d}"), hi(Some(3)));
    assert_eq!(read("type hi there"), hi(None));
    assert_eq!(read("type \"hi there"), hi(None));
    assert_eq!(
        read("type \"she said \\\"ok\\\"\\nbye\""),
        Command::Type {
            n: None,
            text: "she said \"ok\"\nbye".into()
        }
    );
    assert_eq!(read("type 2 apples"), {
        Command::Type {
            n: None,
            text: "2 apples".into(),
        }
    });
    let wa = Command::Whatsapp {
        who: "Ravi Kumar".into(),
        text: "I'm late".into(),
    };
    assert_eq!(read("whatsapp \"Ravi Kumar\" \"I'm late\""), wa);
    assert_eq!(read("whatsapp Ravi Kumar \"I'm late\""), wa);
    assert_eq!(read("whatsapp 'Ravi Kumar' 'I'm late'"), wa);
    assert_eq!(
        read("sms Mom on my way"),
        Command::Sms {
            who: "Mom".into(),
            text: "on my way".into()
        }
    );
    assert_eq!(read("open \"YouTube\""), Command::Open("YouTube".into()));
    assert_eq!(read("open youtube."), Command::Open("youtube".into()));
    assert_eq!(
        read("open example.com/a"),
        Command::Link("https://example.com/a".into())
    );
    assert_eq!(read("open tel:12345"), Command::Link("tel:12345".into()));
    assert_eq!(
        read("Scroll DOWN"),
        Command::Scroll {
            dir: Dir::Down,
            n: None
        }
    );
    assert_eq!(
        read("scroll up #4"),
        Command::Scroll {
            dir: Dir::Up,
            n: Some(4)
        }
    );
    assert_eq!(read("swipe left"), Command::Swipe(Dir::Left));
    assert_eq!(read("swipe 1 2 3 4"), Command::SwipeAt([1, 2, 3, 4]));
    assert_eq!(read("press Back"), Command::Key("back"));
    assert_eq!(read("call Mom"), Command::Call("Mom".into()));
    assert_eq!(
        read("play \"lofi beats\" \"Spotify\""),
        Command::Play {
            query: "lofi beats".into(),
            app: Some("Spotify".into())
        }
    );
    assert_eq!(read("media next"), Command::Media("next"));
    assert_eq!(read("volume 40%"), Command::VolumeTo(40));
    assert_eq!(read("volume mute"), Command::Volume("mute"));
    assert_eq!(read("torch off"), Command::Torch(false));
    assert_eq!(
        read("alarm 7:30 pm \"gym\""),
        Command::Alarm {
            hour: 19,
            minute: 30,
            label: "gym".into()
        }
    );
    assert_eq!(
        read("timer 1h30m \"rice\""),
        Command::Timer {
            seconds: 5400,
            label: "rice".into()
        }
    );
    assert_eq!(
        read("timer 10 minutes"),
        Command::Timer {
            seconds: 600,
            label: String::new()
        }
    );
    assert_eq!(
        read("event \"Dentist\" \"2026-12-24 10:00\" 30"),
        Command::Event {
            title: "Dentist".into(),
            at: (2026, 12, 24, 10, 0),
            minutes: 30
        }
    );
    assert_eq!(read("settings wifi"), Command::Settings("wifi"));
    assert_eq!(read("selfie"), Command::Camera("selfie"));
    assert_eq!(read("wait 2s"), Command::Wait(2000));
    assert_eq!(
        read("ask \"Which Ravi?\" [\"Ravi K\", \"Ravi S\"]"),
        Command::Ask {
            question: "Which Ravi?".into(),
            options: vec!["Ravi K".into(), "Ravi S".into()]
        }
    );
    assert_eq!(read("done I sent it."), Command::Done("I sent it.".into()));
}

#[test]
fn unclear_lines_are_not_guessed() {
    for line in [
        "I will open WhatsApp and look for Ravi.",
        "Open WhatsApp and then find the chat with Ravi",
        "Look at the screen first",
        "tap the send button",
        "tap #5 then type hello",
        "press the green button",
        "settings nothing",
        "scroll to the bottom",
        "swipe",
        "timer soon",
        "alarm 25:00",
        "enter the number",
        "buy #5",
    ] {
        unknown(line);
    }
    for line in ["", "```", "```text", "---"] {
        assert_eq!(parse_line(line), Line::Skip);
    }
}

#[test]
fn an_event_becomes_milliseconds_on_the_phones_clock() {
    let c = read("event \"A\" \"1970-01-02 01:00\"");
    let v = c.act((1, 1), |_| 3600).expect("data");
    assert_eq!(v["start"], 86_400_000);
    assert_eq!(civil_from_days(days_from_civil(2028, 2, 29)), (2028, 2, 29));
    assert_eq!(civil_from_days(0), (1970, 1, 1));
}

#[test]
fn plain_requests_need_no_model() {
    let apps = vec!["YouTube".to_string(), "Google Maps".to_string()];
    let is = |s: &str, c: Command| assert_eq!(instant(s, &apps), Some(c), "{s}");
    is(
        "Scroll down.",
        Command::Scroll {
            dir: Dir::Down,
            n: None,
        },
    );
    is("please go back", Command::Key("back"));
    is("Go home", Command::Key("home"));
    is("open youtube", Command::Open("YouTube".into()));
    is("youtube kholo", Command::Open("YouTube".into()));
    is("open google maps", Command::Open("Google Maps".into()));
    is("torch on", Command::Torch(true));
    is("torch band karo", Command::Torch(false));
    is("volume up", Command::Volume("up"));
    is("pause the music", Command::Media("pause"));
    is("gaana band karo", Command::Media("pause"));
    is("take a screenshot", Command::Key("screenshot"));
    is(
        "नीचे करो",
        Command::Scroll {
            dir: Dir::Down,
            n: None,
        },
    );
    for s in [
        "open youtube and play lofi",
        "open the door",
        "open youtube then search cats",
        "scroll down and tap send",
        "go back to the chat with Ravi",
        "call Mom",
        "send hi to Ravi",
    ] {
        assert_eq!(instant(s, &apps), None, "{s}");
    }
    for s in ["stop", "Stop!", "cancel", "ruko", "band karo", "रुको"] {
        assert!(is_stop(s), "{s}");
    }
    for s in ["torch band karo", "don't stop", "stop the music"] {
        assert!(!is_stop(s), "{s}");
    }
}
