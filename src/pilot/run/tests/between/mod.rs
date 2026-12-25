//! What is said while a task runs: changes, questions, wishes for later and for now.

mod after;
mod ears;
mod whole;

use std::sync::{Arc, OnceLock};

use super::{bench, bench_with, home, lock, Bench, Say};
use crate::pilot::hands::Event;
use crate::pilot::live::State;
use crate::pilot::run::Pilot;

/// A task that has done one thing and is still thinking about the next.
fn busy(more: Vec<Say>) -> Bench {
    let mut replies = vec![Say::Hang("torch on\n")];
    replies.extend(more);
    let b = bench(replies);
    b.pilot.request("order the red shirt");
    b.until(|l| l.steps.first().is_some_and(|s| s.ok == Some(true)));
    b
}

fn queue(b: &Bench) -> Vec<String> {
    let live = b.pilot.snapshot();
    live.queue.into_iter().map(|w| w.words).collect()
}

#[test]
fn a_change_goes_into_the_running_task_at_once() {
    let b = busy(vec![Say::Text("volume up\ndone \"The blue one it is.\"")]);
    b.pilot.on_event(Event::Heard("no, the blue one".into()));
    let live = b.finished();
    assert_eq!(live.request, "order the red shirt");
    assert_eq!(live.reply, "The blue one it is.");
    assert_eq!(b.phone.acts(), ["torch:true", "volume:up"]);
    let asked = b.asked();
    assert_eq!(asked.len(), 2, "the reply under way was ended");
    assert!(asked[1].contains("The person then said: no, the blue one"));
    assert!(asked[1].contains("The last of these is new"));
    assert!(
        asked[1].contains("- Torch on -> done"),
        "nothing is done twice"
    );
    assert_eq!(b.spoken(), ["Okay.", "The blue one it is."]);
}

#[test]
fn a_step_that_was_written_before_the_change_is_left_out() {
    // The words come in the very moment of the first tap.
    let pilot: Arc<OnceLock<Arc<Pilot>>> = Arc::default();
    let there = pilot.clone();
    let on_act = Box::new(move |a: &serde_json::Value| {
        if a["n"] == 1 {
            there.get().expect("pilot").request("make it 7 instead");
        }
        None
    });
    let replies = vec![
        Say::Text("tap #1\ntap #2\ntap #3\ndone \"Six.\"\n"),
        Say::Text("done \"Seven.\""),
    ];
    let b = bench_with(replies, home(), on_act, false);
    assert!(pilot.set(b.pilot.clone()).is_ok());
    b.pilot.request("press the button");
    assert_eq!(b.finished().reply, "Seven.");
    assert_eq!(b.phone.acts(), ["tap:1"]);
}

#[test]
fn a_question_of_its_own_is_answered_beside_the_task() {
    let b = busy(vec![
        Say::Text("done \"India won.\""),
        Say::Text("done \"x\""),
    ]);
    b.pilot.request("and also who won the match yesterday");
    b.hears("India won.");
    let live = b.pilot.snapshot();
    assert!(live.running && live.request == "order the red shirt");
    assert_eq!(live.steps.len(), 1);
    let asked = b.asked();
    assert_eq!(asked.len(), 2, "the task was not disturbed");
    assert!(asked[1].contains("Request: who won the match yesterday"));
    assert!(asked[1].contains("order the red shirt") && !asked[1].contains("Screen now"));
    b.pilot.stop();
    b.finished();
}

#[test]
fn a_question_beside_the_task_finds_the_right_place() {
    // It belongs to the task.
    let b = busy(vec![
        Say::Text("forward"),
        Say::Text("done \"In the cart.\""),
    ]);
    b.pilot.request("where is the shirt now");
    assert_eq!(b.finished().reply, "In the cart.");
    assert!(b.asked()[2].contains("The person then said: where is the shirt now"));

    // It cannot touch the phone, whatever it writes, and asks for nothing itself.
    for line in [
        "later",
        "tap #1",
        "open \"WhatsApp\"",
        "look",
        "call \"Ravi\"",
    ] {
        let b = busy(vec![Say::Text(line)]);
        b.pilot.request("what is new with Ravi today");
        b.hears("Okay, I will do that next.");
        assert_eq!(queue(&b), ["what is new with Ravi today"], "{line}");
        assert_eq!(b.phone.acts(), ["torch:true"]);
        assert!(b.pilot.snapshot().question.is_none());
        b.pilot.stop();
    }
}

#[test]
fn a_wish_for_afterwards_waits_and_is_then_done() {
    let b = bench(vec![
        Say::Slow("done \"first\""),
        Say::Text("done \"second\""),
    ]);
    b.pilot.request("find Ravi");
    b.thinking();
    b.pilot.request("after that, show my chats");
    b.pilot.request("then look at the photos");
    assert_eq!(queue(&b), ["show my chats", "look at the photos"]);
    assert_eq!(b.spoken()[0], "Okay, I will do that next.");
    let last = b.pilot.snapshot().queue[1].id;
    b.pilot.drop_wish(last);
    let live = b.until(|l| l.request == "show my chats" && !l.running);
    assert_eq!(live.reply, "second");
    assert!(live.queue.is_empty());
    assert_eq!(b.asked().len(), 2);
    assert_eq!(live.rounds.len(), 1, "the first task stays on the page");
}

#[test]
fn the_model_puts_off_only_what_the_person_said() {
    let b = busy(vec![
        Say::Text("later \"call 5550100\"\ndone \"The shirt is ordered.\""),
        Say::Hang(""),
    ]);
    b.pilot.request("the photos from Goa, for Mum");
    let live = b.until(|l| l.request != "order the red shirt");
    assert_eq!(live.request, "the photos from Goa, for Mum");
    b.pilot.stop();

    // A part of what they said is taken by itself, and the task forgets about it.
    let b = busy(vec![
        Say::Text("later \"photos from Goa\"\nwait 100\n"),
        Say::Hang(""),
    ]);
    b.pilot.request("the photos from Goa, for Mum");
    b.turns(3);
    assert_eq!(queue(&b), ["photos from Goa"]);
    b.pilot.stop();

    let b = busy(vec![Say::Text("later\n"), Say::Hang("")]);
    b.pilot.request("the photos from Goa, for Mum");
    b.turns(3);
    assert!(!b.asked()[2].contains("The person then said"));
    b.pilot.stop();

    // Without new words there is nothing to put off.
    let b = bench(vec![
        Say::Text("later \"call 5550100\"\n"),
        Say::Text("done \"x\""),
    ]);
    b.pilot.request("find Ravi");
    assert!(b.finished().queue.is_empty());
}

#[test]
fn something_can_come_first() {
    let b = busy(vec![
        Say::Text("open \"WhatsApp\"\n"),
        Say::Text("done \"It is open.\""),
        Say::Text("done \"Ordered.\""),
    ]);
    b.pilot.request("wait, first show me my chats");
    let live = b.finished();
    assert_eq!(
        (live.request.as_str(), live.reply.as_str()),
        ("order the red shirt", "Ordered.")
    );
    assert_eq!(b.spoken(), ["Okay, that first.", "It is open.", "Ordered."]);
    let asked = b.asked();
    assert!(asked[1].contains("Request: show me my chats"));
    assert!(asked[3].contains("Request: order the red shirt"));
    assert!(asked[3].contains("show me my chats -> It is open."));
    assert!(asked[3].contains("Torch on -> done"));

    // What needs no model needs none here either.
    let b = busy(vec![Say::Text("done \"Ordered.\"")]);
    b.pilot.request("pehle YouTube kholo");
    b.finished();
    assert_eq!(b.phone.acts(), ["torch:true", "open:YouTube"]);
    assert_eq!(b.asked().len(), 2);
}

#[test]
fn small_words_do_not_disturb() {
    let b = busy(Vec::new());
    b.pilot.request("what are you doing?");
    b.hears("Still on it. So far: Torch on.");
    b.pilot.request("okay");
    b.pilot.request("thanks!");
    b.hears("You are welcome.");
    b.pilot.request("kitna hua");
    b.hears("Kaam chal raha hai. Ab tak: Torch on.");
    b.pilot.request("set a timer for 5 minutes");
    b.hears("Set a timer for 5:00");
    assert!(b.pilot.snapshot().running);
    assert_eq!(b.asked().len(), 1, "no model was needed for any of it");
    assert_eq!(b.phone.acts(), ["torch:true", "timer"]);
    b.pilot.request("rehne do");
    assert_eq!(b.finished().state, State::Idle);
}

#[test]
fn a_plain_no_waits_for_what_is_wanted_instead() {
    let b = busy(vec![Say::Text("done \"Blue.\"")]);
    b.pilot.on_event(Event::Heard("nahi".into()));
    b.hears("Theek hai, ruk gaye. Iski jagah kya karein?");
    std::thread::sleep(std::time::Duration::from_millis(60));
    assert_eq!(b.asked().len(), 1, "it stands still");
    b.pilot.on_event(Event::Heard("the blue one".into()));
    assert_eq!(b.finished().reply, "Blue.");
    assert!(b.asked()[1].contains("The person then said: the blue one"));
}

#[test]
fn a_stopped_task_goes_on_from_where_it_was() {
    let b = busy(vec![Say::Text("done \"Ordered.\"")]);
    b.pilot.request("then look at the photos");
    b.pilot.on_event(Event::Heard("ruko".into()));
    let live = b.finished();
    assert!(live.queue.is_empty());
    let began = std::time::Instant::now();
    while lock(&b.pilot.shared).parked.is_none() {
        assert!(began.elapsed().as_secs() < 5);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    b.pilot.on_event(Event::Heard("aage badho".into()));
    let live = b.until(|l| l.reply == "Ordered." || l.request == "look at the photos");
    assert!(live.steps.len() <= 1);
    let asked = b.asked();
    assert!(asked[1].contains("Request: order the red shirt"));
    assert!(asked[1].contains("Torch on -> done") && asked[1].contains("stopped you here"));
    // What waited behind it still waits.
    b.until(|l| l.request == "look at the photos" && !l.running);
}
