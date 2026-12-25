//! The microphone and the voice while a task runs.

use serde_json::json;

use super::super::{bench, lock, Say};
use super::busy;
use crate::pilot::hands::Event;
use crate::pilot::live::KEY_FOLLOW_UP;

#[test]
fn it_listens_while_the_task_runs() {
    let b = bench(vec![Say::Hang("torch on\n"), Say::Text("done \"Blue.\"")]);
    b.set(KEY_FOLLOW_UP, true);
    b.pilot.request("order the red shirt");
    b.until(|l| l.steps.first().is_some_and(|s| s.ok == Some(true)));
    let listens = || b.phone.of("listen");
    b.quiet();
    assert_eq!(listens().len(), 1);
    assert_eq!(listens()[0], json!({"soft": true, "beside": true}));
    b.pilot.on_event(Event::Listening);
    assert!(b.pilot.snapshot().ears);
    b.quiet();
    assert_eq!(listens().len(), 1, "it is open already");
    b.pilot.on_event(Event::Silence);
    b.quiet();
    assert_eq!(listens().len(), 2);
    // A song, a call or a dark screen closes it.
    b.pilot.on_event(Event::Silence);
    for why in ["sound", "hush", "locked"] {
        lock(&b.phone.state)[why] = json!(true);
        b.quiet();
        assert_eq!(listens().len(), 2, "{why}");
        lock(&b.phone.state)[why] = json!(false);
    }
    b.quiet();
    assert_eq!(listens().len(), 3);
    b.pilot.on_event(Event::Heard("no, the blue one".into()));
    assert_eq!(b.finished().reply, "Blue.");
    // And after the task, as part of the same talk.
    b.quiet();
    assert_eq!(listens().len(), 4);
}

#[test]
fn only_who_wants_it_is_listened_to() {
    let b = busy(Vec::new());
    b.quiet();
    assert!(b.phone.of("listen").is_empty());
    b.pilot.stop();
}

#[test]
fn that_is_all_ends_the_listening_and_not_the_task() {
    let b = bench(vec![Say::Slow("done \"Ordered.\"")]);
    b.set(KEY_FOLLOW_UP, true);
    b.pilot.request("order the red shirt");
    b.thinking();
    b.pilot.on_event(Event::Heard("that's all, thanks".into()));
    assert_eq!(b.finished().reply, "Ordered.");
    b.quiet();
    b.quiet();
    assert!(b.phone.of("listen").is_empty());
}

#[test]
fn it_stops_talking_when_the_person_speaks_and_can_finish_later() {
    let b = bench(vec![Say::Text(
        "done \"First sentence of a story. Second sentence of it.\"",
    )]);
    b.pilot.request("tell me about cows");
    b.finished();
    assert!(b.phone.of("hush").is_empty());
    b.pilot.request("what is 2 plus 2");
    assert_eq!(b.phone.of("hush")[0], json!({"only": "voice"}));
    b.finished();

    let b = bench(vec![Say::Text("done \"One. Two.\"")]);
    b.pilot.request("tell me about cows");
    b.finished();
    b.pilot.on_event(Event::Wake);
    b.pilot.on_event(Event::Heard("go on".into()));
    assert_eq!(b.spoken(), ["One. Two.", "One. Two."]);
    assert_eq!(b.asked().len(), 1);
}

#[test]
fn a_slow_beginning_gets_a_word_and_a_fast_one_none() {
    let b = bench(vec![Say::Hang("")]);
    b.pilot.request("open my newest photo");
    b.hears("On it.");
    assert_eq!(b.spoken().len(), 1);
    b.pilot.stop();
    let b = bench(vec![Say::Slow("done \"Here.\"")]);
    b.pilot.request("open my newest photo");
    b.finished();
    assert_eq!(b.spoken(), ["Here."]);
}

#[test]
fn a_voice_cuts_in_and_a_noise_does_not_for_long() {
    let b = bench(vec![
        Say::Text("done \"One. Two.\""),
        Say::Text("done \"Three.\""),
    ]);
    b.set(KEY_FOLLOW_UP, true);
    b.pilot.request("tell me about cows");
    b.finished();
    let cuts = || -> Vec<bool> {
        let said = b.phone.of("say");
        said.iter().map(|d| d["cut"] == json!(true)).collect()
    };
    assert_eq!(cuts(), [true]);
    // A door slams: it falls silent, hears nothing and says the rest.
    b.pilot.on_event(Event::Cut);
    b.pilot.on_event(Event::Listening);
    b.pilot.on_event(Event::Silence);
    assert_eq!(b.spoken(), ["One. Two.", "One. Two."]);
    assert_eq!(cuts(), [true, false], "not a second time");
    // Then the person speaks.
    b.pilot.on_event(Event::Wake);
    b.pilot.on_event(Event::Listening);
    b.pilot.on_event(Event::Heard("tell me about goats".into()));
    assert_eq!(b.finished().reply, "Three.");
    assert_eq!(cuts(), [true, false, true]);
}

#[test]
fn its_own_voice_cannot_answer_a_question_for_leave() {
    let b = bench(vec![Say::Text("call \"Ravi\"\n")]);
    b.set(KEY_FOLLOW_UP, true);
    b.pilot.request("call Ravi");
    b.until(|l| l.question.is_some());
    b.quiet();
    let said = b.phone.of("say");
    assert!(!said.is_empty());
    assert!(said.iter().all(|d| d["cut"] == json!(false)));
    b.pilot.stop();
}
