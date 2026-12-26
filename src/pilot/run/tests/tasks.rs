//! Whole requests on the phone, from the words to the last step.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{bench, bench_with, home, lock, screen, Bench, OnAct, Say};
use crate::config::pilot_strings as text;
use crate::pilot::hands::Event;
use crate::pilot::live::{State, KEY_FOLLOW_UP};
use crate::storage::repos::{routines, settings};

fn chat() -> Value {
    screen(
        "com.whatsapp",
        &[("text", "Ravi"), ("field", "I am late"), ("button", "Send")],
    )
}

fn messaging(replies: Vec<Say>) -> Bench {
    let on_act: OnAct = Box::new(|a| match a["do"].as_str() {
        Some("text") => Some(chat()),
        Some("tap") => Some(screen(
            "com.whatsapp",
            &[("text", "Ravi"), ("text", "I am late")],
        )),
        _ => None,
    });
    bench_with(replies, home(), on_act, false)
}

const WRITE: &str = "whatsapp \"Ravi\" \"I am late\"\n";

#[test]
fn a_message_is_written_asked_about_and_sent() {
    let b = messaging(vec![
        Say::Text(WRITE),
        Say::Text("tap #3"),
        Say::Text("done \"I sent it to Ravi.\""),
    ]);
    b.pilot.request("message Ravi on WhatsApp that I am late");
    assert_eq!(b.question(), "Send “I am late” to Ravi on WhatsApp?");
    b.until(|l| l.state == State::Asking);
    assert_eq!(b.phone.acts(), ["text:Ravi"], "nothing sent before the yes");
    // Something unclear does not decide; a yes in Hindi does.
    b.pilot.on_event(Event::Heard("hmm what".into()));
    assert!(b.pilot.snapshot().question.is_some());
    b.pilot.on_event(Event::Heard("haan bhej do".into()));
    let live = b.finished();
    assert_eq!(b.phone.acts(), ["text:Ravi", "tap:3"]);
    assert_eq!(live.state, State::Done);
    assert_eq!(live.reply, "I sent it to Ravi.");
    assert!(live.steps.iter().all(|s| s.ok == Some(true)));
    assert_eq!(
        b.phone.of("confirm")[0]["text"],
        "Send “I am late” to Ravi on WhatsApp?"
    );
    let said: Vec<Value> = b.phone.of("say");
    assert_eq!(
        said.last().map(|v| v["text"].clone()),
        Some(json!("I sent it to Ravi."))
    );
    let kept = b.history();
    assert!(kept[0].ok && kept[0].steps.contains("Wrote on WhatsApp to Ravi"));
    assert!(!kept[0].steps.contains("Send"), "no screen text is kept");

    // A follow-up knows what came before.
    b.pilot.request("tell him sorry too");
    b.finished();
    let asked = lock(&b.model.asked);
    let last = asked.last().map(String::as_str).unwrap_or_default();
    assert!(last.contains("Earlier:") && last.contains("I sent it to Ravi."));
}

#[test]
fn a_no_ends_the_request() {
    let b = messaging(vec![Say::Text(WRITE), Say::Text("tap #3\n")]);
    b.pilot.request("write to Ravi");
    b.question();
    b.pilot.answer(false);
    let live = b.finished();
    assert_eq!(live.reply, text::DECLINED);
    assert_eq!(live.state, State::Cancelled);
    assert!(!b.history()[0].ok);
    assert!(b.history()[0].steps.contains(text::NOT_DONE));
    assert_eq!(b.phone.acts(), ["text:Ravi"]);
    assert!(!b.history()[0].steps.contains("late"));
}

#[test]
fn stop_ends_at_once() {
    let b = bench(vec![Say::Hang("torch on\n")]);
    b.pilot.request("do a few things");
    b.until(|l| l.steps.len() == 1 && l.steps[0].ok.is_some());
    b.pilot.on_event(Event::Heard("ruko".into()));
    let live = b.finished();
    assert_eq!(
        (live.state, live.reply.as_str()),
        (State::Idle, text::STOPPED)
    );
    assert_eq!(b.phone.acts(), ["torch:true"]);
    assert!(!b.phone.of("hush").is_empty());
    let began = Instant::now();
    while b.history().is_empty() {
        assert!(began.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(b.history()[0].outcome, text::STOPPED);
}

#[test]
fn stop_while_a_question_is_open_sends_nothing() {
    let b = messaging(vec![Say::Text(WRITE), Say::Text("tap #3\n")]);
    b.pilot.request("write to Ravi");
    b.question();
    b.pilot.on_event(Event::Stop);
    let live = b.finished();
    assert!(live.question.is_none());
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(b.phone.acts(), ["text:Ravi"]);
}

#[test]
fn numbers_are_dropped_once_the_screen_is_another() {
    let b = bench(vec![Say::Text("open \"WhatsApp\"\ntap #1\ndone \"x\"\n")]);
    b.pilot.request("show my chats");
    b.finished();
    assert_eq!(b.phone.acts(), ["open:WhatsApp"]);

    // A tap that leads to another window does the same.
    let on_act: OnAct = Box::new(|_| Some(screen("com.other", &[("button", "A")])));
    let b = bench_with(vec![Say::Text("tap #1\ntap #2\n")], home(), on_act, false);
    b.pilot.request("go there");
    b.finished();
    assert_eq!(b.phone.acts(), ["tap:1"]);
}

#[test]
fn a_reply_made_again_does_nothing_twice() {
    let b = bench(vec![Say::Steps(vec![
        "torch on\n",
        "tor",
        "torch on\nvolume up\n",
    ])]);
    b.pilot.request("light and sound");
    b.finished();
    assert_eq!(b.phone.acts(), ["torch:true"]);
}

#[test]
fn going_round_is_told_once_and_then_ends() {
    let b = bench((0..6).map(|_| Say::Text("tap #1\n")).collect());
    b.pilot.request("press it");
    let live = b.finished();
    assert_eq!(
        (live.state, live.reply.as_str()),
        (State::Failed, text::GOING_ROUND)
    );
    assert_eq!(b.phone.acts(), ["tap:1", "tap:1"]);
    assert!(lock(&b.model.asked)[3].contains("try another way"));
}

#[test]
fn a_model_that_cannot_see_goes_on_without_pictures() {
    let empty = screen("game", &[]);
    let replies = vec![Say::Text("swipe up\n"), Say::Text("done \"ok\"")];
    let b = bench_with(replies, empty, Box::new(|_| None), true);
    b.pilot.request("play the game");
    let live = b.finished();
    assert_eq!(live.state, State::Done);
    assert_eq!(b.phone.of("shot").len(), 1);
    let asked = lock(&b.model.asked);
    assert!(asked[0].contains("data:image") && !asked[1].contains("data:image"));
    assert!(!asked[2].contains("data:image") && asked[2].contains("cannot see pictures"));
}

#[test]
fn plain_requests_need_no_model_and_secrets_stay_out() {
    let b = bench(Vec::new());
    b.pilot.request("torch on");
    assert_eq!(b.finished().state, State::Done);
    assert_eq!(b.phone.acts(), ["torch:true"]);
    assert!(lock(&b.model.asked).is_empty());
    assert_eq!(b.phone.of("say").len(), 1);
    // What can be seen at once is not talked about.
    b.pilot.request("scroll down");
    b.finished();
    assert_eq!(b.phone.of("say").len(), 1);

    let secret = screen("com.example", &[("field", "Password")]);
    let replies = vec![
        Say::Text("type #1 \"hunter2\"\ndone \"typed\"\n"),
        Say::Text("fail \"I cannot type passwords.\""),
    ];
    let b = bench_with(replies, secret, Box::new(|_| None), false);
    b.pilot.request("type my password hunter2");
    let live = b.finished();
    assert_eq!(live.state, State::Failed);
    assert!(b.phone.acts().is_empty());
    let kept = b.history();
    assert_eq!(kept[0].request, text::PRIVATE);
    assert!(!kept[0].steps.contains("hunter2"));
}

#[test]
fn a_question_is_answered_in_words_and_more_can_be_added() {
    let b = bench(vec![
        Say::Text("ask \"Which Ravi?\" \"Ravi K\" \"Ravi S\"\ntorch on\n"),
        Say::Text("done \"ok\""),
    ]);
    settings::set_bool(&b.ctx.db, &b.ctx.owner_id, KEY_FOLLOW_UP, true).expect("set");
    b.pilot.request("find Ravi");
    assert_eq!(b.question(), "Which Ravi?");
    b.pilot.on_event(Event::Spoke);
    b.pilot.tick();
    assert_eq!(b.phone.of("listen").len(), 1);
    b.pilot.on_event(Event::Heard("Ravi K".into()));
    b.finished();
    assert!(b.phone.acts().is_empty(), "the rest of that reply is left");
    assert!(lock(&b.model.asked)[1].contains("The person then said: Ravi K"));
    // The follow-up listens once the last words are spoken.
    b.pilot.on_event(Event::Spoke);
    b.pilot.tick();
    assert_eq!(b.phone.of("listen").len(), 2);

    let b = bench(vec![Say::Hang(""), Say::Text("done \"ok\"")]);
    b.pilot.request("first");
    b.thinking();
    b.pilot.request("and also this");
    assert_eq!(lock(&b.pilot.shared).inbox, ["and also this"]);
    b.pilot.stop();
    b.pilot.request("next one");
    assert_eq!(b.finished().request, "next one");
}

#[test]
fn what_is_added_while_it_finishes_is_still_done() {
    let b = bench(vec![
        Say::Slow("done \"ok\""),
        Say::Text("torch on\ndone \"both\""),
    ]);
    b.pilot.request("first");
    b.thinking();
    b.pilot.request("and the torch");
    let live = b.finished();
    assert_eq!(
        (live.request.as_str(), live.reply.as_str()),
        ("first", "both")
    );
    assert_eq!(b.phone.acts(), ["torch:true"]);
}

#[test]
fn it_never_listens_over_music() {
    for (request, sound, listens) in [
        ("find Ravi", false, 1),
        ("find Ravi", true, 0),
        ("play some music", false, 0),
    ] {
        let b = bench(vec![Say::Text("done \"ok\"")]);
        settings::set_bool(&b.ctx.db, &b.ctx.owner_id, KEY_FOLLOW_UP, true).expect("set");
        lock(&b.phone.state)["sound"] = json!(sound);
        b.pilot.request(request);
        b.finished();
        b.pilot.on_event(Event::Spoke);
        b.pilot.tick();
        assert_eq!(b.phone.of("listen").len(), listens, "{request} {sound}");
    }
}

#[test]
fn a_model_that_stumbles_is_asked_again() {
    let b = bench(vec![Say::Text("done \"here\"")]);
    *lock(&b.model.broken) = 2;
    b.pilot.request("find Ravi");
    assert_eq!(b.finished().reply, "here");
    let b = bench(vec![Say::Text("done \"here\"")]);
    *lock(&b.model.broken) = 9;
    b.pilot.request("find Ravi");
    let live = b.finished();
    assert_eq!(
        (live.state, live.reply.as_str()),
        (State::Failed, "the line dropped")
    );
    assert_eq!(lock(&b.model.asked).len(), 3);
}

#[test]
fn a_routine_waits_for_the_task_before_it() {
    let b = bench(vec![
        Say::Slow("done \"first\""),
        Say::Text("done \"second\""),
    ]);
    let r = routines::Routine {
        id: "r1".into(),
        name: "Morning".into(),
        request: "tell me the weather".into(),
        at: None,
        days: routines::EVERY_DAY,
        on: true,
        cue: String::new(),
        created_at: 1,
    };
    routines::save(&b.ctx.db, &b.ctx.owner_id, &r).expect("save");
    b.pilot.request("find Ravi");
    b.pilot.on_event(Event::Routine("r1".into()));
    b.pilot.tick();
    assert_eq!(b.finished().reply, "first");
    // On a busy computer it also said that it is on it, and each line ends on its own.
    b.pilot.on_event(Event::Spoke);
    b.pilot.on_event(Event::Spoke);
    b.pilot.tick();
    let live = b.until(|l| l.request == "tell me the weather" && !l.running);
    assert_eq!(live.reply, "second");
}
