//! The conversation: listening again, waiting, doing it again and saying goodbye.

use super::{bench, lock, Say};
use crate::pilot::hands::Event;
use crate::pilot::live::{State, KEY_FOLLOW_UP};
use crate::storage::repos::routines;

#[test]
fn the_conversation_goes_on_until_it_is_quiet() {
    let b = bench(Vec::new());
    b.set(KEY_FOLLOW_UP, true);
    b.pilot.request("what is 12 times 8");
    assert_eq!(b.finished().reply, "That is 96.");
    let listens = || b.phone.of("listen").len();
    b.quiet();
    assert_eq!(listens(), 1, "also after an answer without a model");
    assert_eq!(b.phone.of("listen")[0]["soft"], true);
    // Some silence is looking at the answer or thinking; after that it is over.
    for round in 2..=4 {
        b.pilot.on_event(Event::Silence);
        b.quiet();
        assert_eq!(listens(), round);
    }
    b.pilot.on_event(Event::Silence);
    b.quiet();
    b.quiet();
    assert_eq!(listens(), 4);
    assert_eq!(b.pilot.snapshot().state, State::Idle);

    b.pilot.request("what is 2 plus 2");
    b.finished();
    b.quiet();
    b.pilot.on_event(Event::Heard("that's all, thanks".into()));
    b.quiet();
    b.quiet();
    assert_eq!(listens(), 5);
    assert_eq!(b.spoken().last().map(String::as_str), Some("Okay."));
}

#[test]
fn wait_holds_the_task_and_go_on_goes_on() {
    let b = bench(vec![
        Say::Slow("torch on\ndone \"It is on.\""),
        Say::Text("done \"no\""),
    ]);
    b.pilot.request("please light the room for me");
    b.thinking();
    b.pilot.on_event(Event::Heard("wait a minute".into()));
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(b.phone.acts().is_empty() && b.pilot.snapshot().running);
    b.pilot.on_event(Event::Heard("go on".into()));
    assert_eq!(b.finished().reply, "It is on.");
    assert_eq!(b.phone.acts(), ["torch:true"]);
}

#[test]
fn again_does_the_last_request_again() {
    let b = bench(vec![
        Say::Text("done \"Heads.\""),
        Say::Text("done \"Tails.\""),
    ]);
    b.pilot.request("toss a coin");
    b.finished();
    b.pilot.request("phir se");
    let live = b.finished();
    assert_eq!(
        (live.request.as_str(), live.reply.as_str()),
        ("toss a coin", "Tails.")
    );
}

#[test]
fn small_things_do_not_disturb_a_task() {
    let b = bench(vec![Say::Slow("done \"Found.\"")]);
    b.pilot.request("find Ravi");
    b.thinking();
    b.pilot.request("a bit louder");
    b.pilot.request("what is 3 times 3");
    let live = b.finished();
    assert_eq!(
        (live.request.as_str(), live.reply.as_str()),
        ("find Ravi", "Found.")
    );
    let began = std::time::Instant::now();
    while !b.spoken().iter().any(|s| s == "That is 9.") {
        assert!(began.elapsed().as_secs() < 5);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(b.phone.acts(), ["volume:up"]);
    assert_eq!(b.asked().len(), 1);
}

#[test]
fn a_reply_with_new_words_does_not_wait_for_a_slow_search() {
    let b = bench(vec![
        Say::Text("find \"slow thing\""),
        Say::Text("done \"It is a cat.\""),
        Say::Text("done \"Nothing found.\""),
    ]);
    *lock(&b.desk.slow) = 600;
    b.pilot.request("what is the slow thing");
    b.until(|l| l.steps.len() == 1);
    std::thread::sleep(std::time::Duration::from_millis(50));
    b.pilot.request("and what purrs");
    let live = b.finished();
    assert_eq!(live.reply, "It is a cat.\nNothing found.");
    assert!(b.asked()[1].contains("Still being looked up"));
}

#[test]
fn routines_chats_and_pages_by_voice() {
    let b = bench(vec![
        Say::Text("routine \"News\" 08:00 weekdays \"read me the news\"\ndone \"Saved.\""),
        Say::Text("routine delete \"news\"\npage memory\ndone \"Gone.\""),
        Say::Text("chat \"Why is the sky blue?\"\ndone \"\""),
    ]);
    let all = || routines::list(&b.ctx.db, &b.ctx.owner_id).expect("list");
    b.pilot.request("every weekday at 8 read me the news");
    b.finished();
    let saved = all();
    assert_eq!(
        (saved.len(), saved[0].at, saved[0].days),
        (1, Some(480), routines::WORKDAYS)
    );
    b.pilot
        .request("delete the news routine and open the memory page");
    b.finished();
    assert!(all().is_empty());
    assert_eq!(b.phone.of("app")[0]["go"], "page:memory");
    b.pilot.request("start a chat about why the sky is blue");
    b.finished();
    assert_eq!(b.phone.of("app")[1]["go"], "chat:c1");
}
