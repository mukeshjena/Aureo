//! The talk goes on after a task, and around a question that is open.

use super::super::{bench, bench_with, home, screen, Bench, OnAct, Say};
use crate::pilot::hands::Event;
use crate::pilot::live::State;

/// A phone where a message is written and then sent with the third item.
fn messaging(replies: Vec<Say>) -> Bench {
    let on_act: OnAct = Box::new(|a| match a["do"].as_str() {
        Some("text") => {
            let words = a["text"].as_str().unwrap_or_default();
            Some(screen(
                "com.whatsapp",
                &[("text", "Ravi"), ("field", words), ("button", "Send")],
            ))
        }
        Some("tap") => Some(screen("com.whatsapp", &[("text", "Ravi"), ("text", "ok")])),
        _ => None,
    });
    bench_with(replies, home(), on_act, false)
}

#[test]
fn a_change_of_a_message_is_asked_about_again() {
    let b = messaging(vec![
        Say::Text("whatsapp \"Ravi\" \"I am late\"\n"),
        Say::Text("tap #3\n"),
        Say::Text("whatsapp \"Ravi\" \"Ten minutes late\"\n"),
        Say::Text("tap #3\n"),
        Say::Text("done \"Sent.\""),
    ]);
    b.pilot.request("message Ravi on WhatsApp that I am late");
    assert_eq!(b.question(), "Send “I am late” to Ravi on WhatsApp?");
    b.pilot
        .on_event(Event::Heard("no, say ten minutes late".into()));
    let new = b.until(|l| {
        let asked = l.question.as_ref();
        asked.is_some_and(|q| q.text.contains("Ten minutes"))
    });
    assert_eq!(new.state, State::Asking);
    assert_eq!(
        b.phone.acts(),
        ["text:Ravi", "text:Ravi"],
        "nothing was sent on the first question"
    );
    assert!(b.asked()[2].contains("The person then said: no, say ten minutes late"));
    b.pilot.on_event(Event::Heard("yes".into()));
    assert_eq!(b.finished().reply, "Sent.");
    assert_eq!(b.phone.acts().last().map(String::as_str), Some("tap:3"));
}

#[test]
fn a_question_stays_open_while_something_else_is_said() {
    let b = messaging(vec![
        Say::Text("whatsapp \"Ravi\" \"I am late\"\n"),
        Say::Text("tap #3\n"),
        Say::Text("done \"Sunny.\""),
        Say::Text("done \"Sent.\""),
    ]);
    b.pilot.request("message Ravi on WhatsApp that I am late");
    b.question();
    b.pilot
        .on_event(Event::Heard("what's the weather in Delhi".into()));
    b.hears("Sunny.");
    b.pilot.on_event(Event::Heard("a bit louder".into()));
    b.pilot.on_event(Event::Heard("wait".into()));
    b.pilot.on_event(Event::Heard("what are you doing".into()));
    let live = b.pilot.snapshot();
    assert!(live.running && live.question.is_some_and(|q| q.confirm));
    assert!(!b.phone.acts().iter().any(|a| a.starts_with("tap")));
    b.pilot.answer(true);
    assert_eq!(b.finished().reply, "Sent.");
}

#[test]
fn an_answer_goes_to_the_question_that_was_asked() {
    let b = bench(vec![
        Say::Text("ask \"Which size?\"\n"),
        Say::Text("done \"Large.\""),
    ]);
    b.pilot.request("order the shirt");
    b.question();
    b.pilot.on_event(Event::Heard("the second one".into()));
    assert_eq!(b.finished().reply, "Large.");
    assert!(b.asked()[1].contains("- asked: Which size?\n- the person said: the second one"));
}

#[test]
fn a_follow_up_knows_what_was_done() {
    let b = bench(vec![
        Say::Text("open \"WhatsApp\"\n"),
        Say::Text("done \"Here are the chats.\""),
        Say::Text("done \"And here.\""),
    ]);
    b.pilot.request("show my chats");
    b.finished();
    b.pilot.request("do the same for Ravi");
    let live = b.finished();
    let asked = &b.asked()[2];
    assert!(asked.contains("- asked: show my chats -> Here are the chats."));
    assert!(asked.contains("steps: Opened WhatsApp"));
    assert!(asked.contains("Screen now"), "it is about the phone again");
    // Both tasks stand on the page as one conversation.
    assert_eq!(live.rounds.len(), 1);
    let said: Vec<&str> = live.rounds[0]
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(said, ["show my chats", "Here are the chats."]);
    assert_eq!(live.rounds[0].steps.len(), 1);
    assert_eq!(live.rounds[0].lines[1].after, 1);
    b.pilot.forget_talk();
    let live = b.pilot.snapshot();
    assert!(live.rounds.is_empty() && live.lines.is_empty() && live.request.is_empty());
    b.pilot.request("and Ravi");
    b.finished();
    assert!(!b.asked()[3].contains("Earlier:"));
}

#[test]
fn the_last_step_is_taken_back() {
    let b = bench(Vec::new());
    b.pilot.request("turn on the torch");
    b.finished();
    b.pilot.request("undo that");
    b.finished();
    assert_eq!(b.phone.acts(), ["torch:true", "torch:false"]);
    assert!(b.asked().is_empty());
    // What cannot be taken back by itself is left to the model, which knows the steps.
    b.pilot.request("set a timer for 5 minutes");
    b.finished();
    b.pilot.request("undo that");
    b.finished();
    assert!(b.asked()[0].contains("steps: Set a timer for 5:00"));
}

#[test]
fn thanks_need_no_model_and_okay_may_be_an_answer() {
    let b = bench(vec![
        Say::Text("done \"Shall I also water the roses?\""),
        Say::Text("done \"Done.\""),
    ]);
    b.pilot.request("tell me about the garden");
    b.finished();
    b.pilot.request("thank you");
    b.hears("You are welcome.");
    assert_eq!(b.asked().len(), 1);
    b.pilot.request("okay");
    b.finished();
    assert_eq!(b.asked().len(), 2);
    b.pilot.request("okay");
    assert_eq!(b.asked().len(), 2, "this time it answers nothing");
}

#[test]
fn a_secret_leaves_the_page_with_its_task() {
    let secret = screen("com.example", &[("field", "Password")]);
    let replies = vec![
        Say::Text("type #1 \"hunter2\"\n"),
        Say::Text("fail \"I cannot.\""),
    ];
    let b = bench_with(replies, secret, Box::new(|_| None), false);
    b.pilot.request("type my password hunter2");
    b.finished();
    b.pilot.request("what is 2 plus 2");
    b.finished();
    let live = b.pilot.snapshot();
    assert!(!format!("{:?}", live.rounds).contains("hunter2"));
}
