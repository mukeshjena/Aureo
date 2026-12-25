//! Hands that notice when a step did nothing, that search by scrolling, and that give up
//! kindly.

use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use super::{bench, bench_with, home, lock, screen, Say};
use crate::config::pilot_strings as text;
use crate::pilot::live::State;

#[test]
fn a_step_without_effect_is_noticed() {
    let b = bench(vec![Say::Text("tap #1\n"), Say::Text("done \"ok\"")]);
    b.pilot.request("press the phone button");
    b.finished();
    assert!(b.asked()[1].contains("looks the same as before"));

    let there = Box::new(|_: &_| {
        Some(screen(
            "com.other",
            &[("button", "A"), ("text", "B"), ("text", "C")],
        ))
    });
    let b = bench_with(vec![Say::Text("tap #1\n")], home(), there, false);
    b.pilot.request("press the phone button");
    b.finished();
    assert!(!b.asked()[1].contains("looks the same as before"));
}

#[test]
fn something_further_down_is_found_by_scrolling() {
    let pages = AtomicUsize::new(0);
    let on_act = Box::new(move |a: &serde_json::Value| {
        let n = pages.fetch_add(1, Ordering::SeqCst);
        assert_eq!(a["do"], "scroll");
        let last = if n == 2 { "Blood group" } else { "Something" };
        let label = format!("Row {n}");
        Some(screen(
            "com.health",
            &[("text", &label), ("text", "x"), ("text", last)],
        ))
    });
    let b = bench_with(
        vec![
            Say::Text("scroll to \"blood\"\ntap #1\n"),
            Say::Text("done \"ok\""),
        ],
        home(),
        on_act,
        false,
    );
    b.pilot.request("scroll down to my blood group");
    let live = b.finished();
    assert_eq!(b.phone.acts().len(), 3);
    assert_eq!(live.steps.len(), 1);
    assert!(b.asked()[1].contains("Blood group"));

    // A list that does not move is tried once more, for it may still be opening; then it stops.
    let b = bench(vec![Say::Text("scroll to \"nothing\"\n")]);
    b.pilot.request("scroll to nothing");
    b.finished();
    assert_eq!(b.phone.acts().len(), 2);
    assert!(b.asked()[1].contains("not found"));
}

#[test]
fn all_text_of_a_page_can_be_read_and_codes_stay() {
    let b = bench(vec![
        Say::Text("read screen\n"),
        Say::Text("share \"483920\"\n"),
        Say::Text("done \"It is about pages.\""),
    ]);
    b.pilot.request("summarise this page");
    assert_eq!(b.finished().reply, "It is about pages.");
    assert!(b.asked()[1].contains("All of the page."));
    assert!(b.phone.acts().is_empty(), "the code is not shared");
}

#[test]
fn giving_up_tells_how_far_it_came() {
    let mut replies: Vec<Say> = (0..4).map(|_| Say::Text("tap #1\n")).collect();
    replies.push(Say::Text(
        "tap #2\nfail \"I got as far as the phone app.\"\n",
    ));
    let b = bench(replies);
    b.pilot.request("press it");
    let live = b.finished();
    assert_eq!(live.state, State::Failed);
    assert_eq!(live.reply, "I got as far as the phone app.");
    assert_eq!(b.phone.acts(), ["tap:1", "tap:1"]);
}

#[test]
fn without_the_service_only_the_screen_is_out_of_reach() {
    let b = bench(vec![Say::Text("tap #1\n")]);
    lock(&b.phone.state)["service"] = json!(false);
    b.pilot.request("press the first button");
    let live = b.finished();
    assert_eq!(
        (live.state, live.reply.as_str()),
        (State::Failed, text::NO_SERVICE)
    );
    assert!(b.phone.of("screen").is_empty());
    b.pilot.request("scroll down");
    assert_eq!(b.finished().reply, text::NO_SERVICE);
    b.pilot.request("what is 5 plus 5");
    assert_eq!(b.finished().reply, "That is 10.");
}
