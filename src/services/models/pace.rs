//! How fast one provider may be asked: more at once while it answers, a pause and fewer at once
//! as soon as it says that it is too much.

use std::time::{Duration, Instant};

/// Asked at the same time in the beginning, and at most.
const LANES: usize = 4;
const MOST_LANES: usize = 8;
/// Good answers in a row before one more is asked at the same time.
const STEADY: u32 = 6;
/// Between two requests, so they never arrive as one burst.
pub const GAP: Duration = Duration::from_millis(120);
/// The first pause when the provider names none; each further one is twice as long.
const PAUSE: u64 = 5;
/// No pause is longer.
const MOST_PAUSE: u64 = 60;
/// Pauses in a row without a good answer between them, before the rest is left alone.
const PATIENCE: u32 = 5;

#[derive(Debug)]
pub struct Pace {
    lanes: usize,
    good: u32,
    strikes: u32,
    until: Option<Instant>,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            lanes: LANES,
            good: 0,
            strikes: 0,
            until: None,
        }
    }
}

impl Pace {
    /// How many may be asked at the same time.
    pub fn lanes(&self) -> usize {
        self.lanes
    }

    /// How long nothing may be asked.
    pub fn rest(&self, now: Instant) -> Option<Duration> {
        let left = self.until?.saturating_duration_since(now);
        (!left.is_zero()).then_some(left)
    }

    /// The provider answered, whatever it said.
    pub fn answered(&mut self) {
        self.strikes = 0;
        self.good += 1;
        if self.good.is_multiple_of(STEADY) && self.lanes < MOST_LANES {
            self.lanes += 1;
        }
    }

    /// It was too much. `hint` is the pause the provider asks for, in seconds.
    pub fn limited(&mut self, now: Instant, hint: Option<u64>) {
        // Those that were on their way together count as one.
        if self.rest(now).is_none() {
            self.strikes += 1;
            self.lanes = (self.lanes / 2).max(1);
            self.good = 0;
        }
        let own = PAUSE << self.strikes.saturating_sub(1).min(4);
        let wait = hint.unwrap_or(own).clamp(1, MOST_PAUSE);
        let end = now + Duration::from_secs(wait);
        self.until = Some(self.until.map_or(end, |u| u.max(end)));
    }

    /// The provider lets nothing through any more.
    pub fn over(&self) -> bool {
        self.strikes >= PATIENCE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_at_once_while_it_goes_well() {
        let mut p = Pace::default();
        for _ in 0..STEADY {
            p.answered();
        }
        assert_eq!(p.lanes(), LANES + 1);
        for _ in 0..200 {
            p.answered();
        }
        assert_eq!(p.lanes(), MOST_LANES);
    }

    #[test]
    fn a_limit_brings_a_pause_and_fewer_at_once() {
        let (mut p, now) = (Pace::default(), Instant::now());
        p.limited(now, Some(7));
        p.limited(now, Some(3));
        p.limited(now, None);
        assert_eq!(p.lanes(), LANES / 2);
        assert_eq!(p.rest(now), Some(Duration::from_secs(7)));
        assert_eq!(p.rest(now + Duration::from_secs(8)), None);
        // What a provider asks for is followed up to a point.
        p.limited(now + Duration::from_secs(8), Some(4000));
        let left = p.rest(now + Duration::from_secs(8));
        assert_eq!(left, Some(Duration::from_secs(MOST_PAUSE)));
        assert_eq!(p.lanes(), 1);
    }

    #[test]
    fn it_ends_when_nothing_gets_through() {
        let (mut p, mut now) = (Pace::default(), Instant::now());
        for _ in 0..PATIENCE {
            assert!(!p.over());
            p.limited(now, None);
            now += Duration::from_secs(MOST_PAUSE + 1);
        }
        assert!(p.over());
        p.answered();
        assert!(!p.over());
    }
}
