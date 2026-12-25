//! A whole conversation, with everything in it.

use super::super::Say;
use super::{busy, queue};
use crate::pilot::hands::Event;
use crate::pilot::live::State;

#[test]
fn a_conversation_from_start_to_stop() {
    let b = busy(vec![
        // After the change.
        Say::Hang("say \"The blue one is in the cart.\"\nvolume up\n"),
        // Beside it.
        Say::Text("done \"It will rain.\""),
        // The next task.
        Say::Hang("torch off\n"),
    ]);
    let say = |words: &str| b.pilot.on_event(Event::Heard(words.into()));
    say("no, the blue one");
    b.hears("The blue one is in the cart.");
    b.until(|l| l.steps.len() == 2 && l.steps[1].ok == Some(true));
    say("what are you doing");
    b.hears("Still on it. So far: Torch on, Volume up.");
    say("aur haan, what's the weather in Delhi tomorrow");
    b.hears("It will rain.");
    say("uske baad photos dikhao");
    b.hears("Theek hai, yeh iske baad karenge.");
    assert_eq!(queue(&b), ["photos dikhao"]);
    say("how far are you");
    b.hears("Still on it. So far: Torch on, Volume up. After that: photos dikhao.");
    assert_eq!(b.asked().len(), 3);

    let live = b.pilot.snapshot();
    let said: Vec<(bool, &str, usize)> = live
        .lines
        .iter()
        .map(|l| (l.mine, l.text.as_str(), l.after))
        .collect();
    assert_eq!(
        said[..6],
        [
            (true, "order the red shirt", 0),
            (true, "no, the blue one", 1),
            (false, "Okay.", 1),
            (false, "The blue one is in the cart.", 1),
            (true, "what are you doing", 2),
            (false, "Still on it. So far: Torch on, Volume up.", 2),
        ]
    );
    say("stop");
    let live = b.finished();
    assert_eq!(live.state, State::Idle);
    assert!(live.queue.is_empty(), "stop means everything");
    assert_eq!(b.phone.acts(), ["torch:true", "volume:up"]);
}
