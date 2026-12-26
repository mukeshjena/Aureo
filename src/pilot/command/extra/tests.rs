use super::{App, Device};
use crate::pilot::command::{label, parse_line, Command, Line};
use crate::storage::repos::routines::{EVERY_DAY, WORKDAYS};

fn app(line: &str) -> App {
    match parse_line(line) {
        Line::Command(Command::App(a)) => a,
        other => panic!("{line:?} gave {other:?}"),
    }
}

fn device(line: &str) -> Device {
    match parse_line(line) {
        Line::Command(Command::Device(d)) => d,
        other => panic!("{line:?} gave {other:?}"),
    }
}

#[test]
fn work_in_the_app_is_understood() {
    assert_eq!(
        app("find \"gold price today\""),
        App::Find("gold price today".into())
    );
    assert_eq!(
        app("- read https://a.b/c"),
        App::Read("https://a.b/c".into())
    );
    assert_eq!(app("read screen"), App::ReadScreen);
    assert_eq!(app("project list"), App::Projects);
    assert_eq!(
        app("code \"To-do\" \"make a to-do app with \\\"dark\\\" mode\""),
        App::Code {
            project: "To-do".into(),
            task: "make a to-do app with \"dark\" mode".into()
        }
    );
    assert_eq!(app("code status"), App::Status);
    assert_eq!(app("code stop"), App::Halt);
    assert_eq!(app("code open"), App::Show);
    assert_eq!(
        app("code tell \"use dark colours\""),
        App::Tell("use dark colours".into())
    );
    assert_eq!(
        app("run \"npm test\" \"Shop\""),
        App::Run {
            line: "npm test".into(),
            project: Some("Shop".into())
        }
    );
    assert_eq!(
        app("routine \"News\" 08:00 weekdays \"read me the news\""),
        App::Routine {
            name: "News".into(),
            at: Some(480),
            cue: "",
            days: WORKDAYS,
            request: "read me the news".into()
        }
    );
    let days = |line| match app(line) {
        App::Routine { days, .. } => days,
        other => panic!("{other:?}"),
    };
    assert_eq!(days("routine \"A\" 21:30 daily \"b\""), EVERY_DAY);
    assert_eq!(days("routine \"A\" 21:30 mon,wed \"b\""), 0b101);
    let cue = |line| match app(line) {
        App::Routine { at, cue, .. } => (at, cue),
        other => panic!("{other:?}"),
    };
    let when = "routine \"A\" when charging \"silence the phone\"";
    assert_eq!(cue(when), (None, "charging"));
    assert_eq!(app("inbox"), App::Inbox);
    assert_eq!(
        app("answer 2 \"Ravi\" \"on my way\""),
        App::Answer {
            n: 2,
            who: "Ravi".into(),
            text: "on my way".into()
        }
    );
    assert_eq!(app("routine list"), App::Routines);
    assert_eq!(
        app("routine delete \"News\""),
        App::DropRoutine("News".into())
    );
    assert_eq!(app("page memory"), App::Page("memory"));
    assert_eq!(app("page terminal"), App::Page("terminal"));
    assert_eq!(app("page flora"), App::Page("pilot"));
    assert_eq!(app("page swift"), App::Page("code"));
    assert_eq!(app("page aureo"), App::Page("chats"));
    assert_eq!(app("chat \"why is the sky blue\""), {
        App::Chat("why is the sky blue".into())
    });
}

#[test]
fn more_of_android_is_understood() {
    assert_eq!(device("brightness 40%"), Device::Bright(40));
    assert_eq!(device("brightness up"), Device::BrightBy("up"));
    assert_eq!(device("ringer silent"), Device::Ringer("silent"));
    assert_eq!(device("dnd on"), Device::Quiet(true));
    assert_eq!(device("rotate auto"), Device::Rotate("auto"));
    assert_eq!(device("clear recents"), Device::Sweep);
    assert_eq!(
        device("navigate \"India Gate\" walk"),
        Device::Way {
            to: "India Gate".into(),
            by: "walk"
        }
    );
    assert_eq!(device("map \"pizza\"").act()["to"], "pizza");
    assert_eq!(
        parse_line("navigate \"India Gate\""),
        Line::Command(Command::Navigate("India Gate".into()))
    );
    assert_eq!(
        parse_line("scroll to \"Privacy\""),
        Line::Command(Command::Seek("Privacy".into()))
    );
}

#[test]
fn sentences_are_not_commands() {
    for line in [
        "Read the screen first",
        "Find Ravi in the list",
        "find the best pizza",
        "Run the tests",
        "Make a note of it",
        "code it in Rust",
        "code \"only a project\"",
        "Page not found",
        "chat with Ravi",
        "share it with Ravi",
        "clear the box",
        "routine \"A\" 25:00 daily \"b\"",
        "routine \"A\" 08:00 someday \"b\"",
        "scroll to the bottom",
    ] {
        let read = parse_line(line);
        assert!(matches!(read, Line::Unknown(_)), "{line:?} gave {read:?}");
    }
}

#[test]
fn every_command_has_words() {
    for line in [
        "find \"a\"",
        "read https://www.a.b/c",
        "make \"a table\"",
        "dnd off",
        "rotate portrait",
        "share \"x\"",
    ] {
        let Line::Command(c) = parse_line(line) else {
            panic!("{line}");
        };
        assert!(!label(&c, None).is_empty());
    }
}
