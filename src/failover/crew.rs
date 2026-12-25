//! Who may answer in which round. For large work a much weaker model steps in only after the
//! better ones, which are often just busy for a moment, were asked again a few times.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Seconds a model that could not be reached is asked after all the others.
pub const UNREACHED: u64 = 120;
/// The longest rest of a model that is full again and again.
const LONGEST: u64 = 900;
/// Until when each of them is left alone, and how many times in a row it was.
static RESTING: LazyLock<Mutex<HashMap<String, (Instant, u32)>>> = LazyLock::new(Mutex::default);

/// The model answered, so it is at work again.
pub fn reached(id: &str) {
    if let Ok(mut all) = RESTING.lock() {
        all.remove(id);
    }
}

/// Leaves the model alone for a while: it could not be reached, or has too many requests. Each
/// time in a row doubles it.
pub fn rest(id: &str, secs: u64) {
    if let Ok(mut all) = RESTING.lock() {
        let before = all.get(id).map_or(0, |(_, times)| *times);
        let until = Instant::now() + Duration::from_secs(longer(secs, before));
        all.insert(id.to_string(), (until, before + 1));
    }
}

fn longer(secs: u64, before: u32) -> u64 {
    let most = secs.max(LONGEST);
    secs.saturating_mul(1 << before.min(6)).min(most)
}

/// Whether it had trouble a moment ago, so that others go first.
pub fn rests(id: &str) -> bool {
    let all = RESTING.lock();
    all.is_ok_and(|all| {
        all.get(id)
            .is_some_and(|(until, _)| Instant::now() < *until)
    })
}

/// Pilot and all chats together, as places where a model works.
pub const PILOT: &str = "pilot";
pub const CHATS: &str = "chats";

/// The model that answers at each place, with the one that was picked there.
type AtWork = HashMap<String, (Option<String>, String)>;
static AT_WORK: LazyLock<Mutex<AtWork>> = LazyLock::new(Mutex::default);
/// Rises whenever another model takes over.
static CHANGES: AtomicU32 = AtomicU32::new(0);

/// The model `by` answers at these places now; empty while nobody does.
pub fn answers(places: &[&str], picked: Option<&str>, by: &str) {
    let Ok(mut all) = AT_WORK.lock() else { return };
    let new = (picked.map(str::to_string), by.to_string());
    for place in places {
        if !by.is_empty() && all.get(*place) != Some(&new) {
            all.insert(place.to_string(), new.clone());
            CHANGES.fetch_add(1, Relaxed);
        }
    }
}

/// The model that answered last at this place, unless another one was picked since.
pub fn answering(place: &str, picked: Option<&str>) -> Option<String> {
    let all = AT_WORK.lock().ok()?;
    let (before, by) = all.get(place)?;
    (before.as_deref() == picked).then(|| by.clone())
}

/// The person picked a model for these places: it is shown there until another one steps in.
pub fn picked_anew(places: &[&str]) {
    if let Ok(mut all) = AT_WORK.lock() {
        all.retain(|place, _| !places.contains(&place.as_str()));
        CHANGES.fetch_add(1, Relaxed);
    }
}

pub fn changes() -> u32 {
    CHANGES.load(Relaxed)
}

/// Rounds after which every model takes part.
pub const ROUNDS: usize = BEHIND.len();

/// Points a model may be behind the best one, round by round. After that all are asked.
const BEHIND: [u32; 3] = [110, 160, 220];

/// Which of the models, given by their skill in the order of asking, take part in this round.
/// The first one always does: the person picked it, or it does the work already.
pub fn takes_part(skills: &[u32], round: usize) -> Vec<bool> {
    let best = skills.iter().copied().max().unwrap_or_default();
    let least = BEHIND.get(round).map_or(0, |b| best.saturating_sub(*b));
    let part = |(i, s): (usize, &u32)| i == 0 || *s >= least;
    skills.iter().enumerate().map(part).collect()
}

#[cfg(test)]
mod tests {
    use super::{answering, answers, longer, picked_anew, reached, rest, rests, takes_part};

    #[test]
    fn the_model_that_stepped_in_is_shown_until_another_is_picked() {
        let now = |picked| answering("test.place", picked);
        assert_eq!(now(Some("a")), None);
        answers(&["test.place"], Some("a"), "");
        assert_eq!(now(Some("a")), None);
        answers(&["test.place"], Some("a"), "b");
        assert_eq!(now(Some("a")).as_deref(), Some("b"));
        assert_eq!(now(Some("c")), None);
        answers(&["test.place"], Some("a"), "a");
        assert_eq!(now(Some("a")).as_deref(), Some("a"));
        picked_anew(&["test.other"]);
        assert_eq!(now(Some("a")).as_deref(), Some("a"));
        picked_anew(&["test.place"]);
        assert_eq!(now(Some("a")), None);
    }

    #[test]
    fn weak_models_wait_for_later_rounds() {
        let skills = [1060, 1314, 1210, 1170, 1108];
        let who = |round| -> Vec<u32> {
            let part = takes_part(&skills, round);
            let both = skills.iter().zip(part);
            both.filter(|(_, p)| *p).map(|(s, _)| *s).collect()
        };
        assert_eq!(who(0), [1060, 1314, 1210]);
        assert_eq!(who(1), [1060, 1314, 1210, 1170]);
        assert_eq!(who(3), skills);
        assert!(takes_part(&[], 0).is_empty());
    }

    #[test]
    fn a_model_out_of_reach_rests_until_it_answers() {
        assert!(!rests("far"));
        rest("far", 60);
        assert!(rests("far") && !rests("near"));
        reached("far");
        assert!(!rests("far"));
        rest("far", 0);
        assert!(!rests("far"));
        assert_eq!([longer(40, 0), longer(40, 1), longer(40, 9)], [40, 80, 900]);
    }
}
