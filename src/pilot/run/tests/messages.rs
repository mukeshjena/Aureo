//! Messages: nothing goes without a yes, and "sent" is only said when it is true.

use serde_json::{json, Value};

use super::{bench_with, Say};
use crate::config::pilot_strings as text;
use crate::pilot::live::State;

/// A chat with this in its box, and the send button beside it.
fn chat(written: &str) -> Value {
    json!({"app": "Messages", "package": "com.google.android.apps.messaging",
    "w": 1000, "h": 2000, "items": [
        {"n": 1, "role": "button", "text": "Back", "box": [0, 100, 100, 200]},
        {"n": 2, "role": "field", "text": written, "box": [0, 1800, 800, 1900]},
        {"n": 3, "role": "button", "text": "Send SMS", "box": [820, 1800, 980, 1900]},
    ]})
}

#[test]
fn sent_is_not_believed_while_the_text_is_in_the_box() {
    let replies = vec![
        Say::Text("sms \"5550100\" \"hello there\"\n"),
        Say::Text("done \"Sent!\"\n"),
        Say::Text("done \"Sent!\"\n"),
    ];
    let b = bench_with(replies, chat("hello there"), Box::new(|_| None), false);
    b.pilot.request("text 5550100 hello there");
    let live = b.finished();
    assert_eq!(live.state, State::Done);
    assert_eq!(live.reply, text::NOT_SENT);
}

#[test]
fn a_place_without_a_picture_is_refused() {
    let replies = vec![
        Say::Text("sms \"5550100\" \"hello there\"\n"),
        Say::Text("tap 900 925\n"),
        Say::Text("fail \"no\"\n"),
    ];
    let b = bench_with(replies, chat("hello there"), Box::new(|_| None), false);
    b.pilot.request("text 5550100 hello there");
    // The hint for the model is not shown to the person as a step.
    assert_eq!(b.finished().steps.len(), 1);
    assert_eq!(b.phone.acts(), ["text:5550100"]);
}

#[test]
fn a_place_on_a_picture_is_asked_about_like_its_button() {
    let replies = vec![
        Say::Text("sms \"5550100\" \"hello there\"\nlook\n"),
        Say::Text("look\n"),
        Say::Text("tap 900 925\n"),
    ];
    let b = bench_with(replies, chat("hello there"), Box::new(|_| None), false);
    b.pilot.request("text 5550100 hello there");
    assert!(b.question().contains("hello there"));
}

/// An open camera.
fn camera() -> Value {
    json!({"app": "Camera", "package": "com.sec.android.app.camera", "w": 1000, "h": 2000, "items": [
        {"n": 1, "role": "button", "text": "Flash", "box": [0, 100, 100, 200]},
        {"n": 2, "role": "button", "text": "Take picture", "box": [400, 1700, 600, 1900]},
        {"n": 3, "role": "button", "text": "Switch camera", "box": [820, 1700, 980, 1900]},
    ]})
}

#[test]
fn one_picture_is_taken_once() {
    let replies = vec![Say::Text("tap #2\nshutter\ndone \"Taken.\"\n")];
    let b = bench_with(replies, camera(), Box::new(|_| None), false);
    b.pilot.request("take the picture now");
    assert_eq!(b.finished().state, State::Done);
    assert_eq!(b.phone.acts(), ["tap:2"]);
}

#[test]
fn what_was_said_on_the_way_stays() {
    let replies = vec![Say::Text(
        "say \"A cow walks in.\"\ndone \"Hope you smiled!\"\n",
    )];
    let b = bench_with(replies, camera(), Box::new(|_| None), false);
    b.pilot.request("tell me a joke");
    assert_eq!(b.finished().reply, "A cow walks in.\nHope you smiled!");
}

#[test]
fn an_alarm_is_set_once() {
    let replies = vec![
        Say::Text("alarm 06:30 \"Morning\"\n"),
        Say::Text("alarm 06:30\ndone \"Set.\"\n"),
    ];
    let b = bench_with(replies, camera(), Box::new(|_| None), false);
    b.pilot.request("wake me at half past six, will you");
    let live = b.finished();
    assert_eq!(live.reply, "Set.");
    assert_eq!(b.phone.acts().len(), 1);
}
