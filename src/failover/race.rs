//! Two models at once: when the first stays silent, the next is asked as well, and the one that
//! says something first does the work.

use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::task::Poll;
use std::time::Duration;

use super::chain::Triggers;
use crate::domain::Message;
use crate::providers::errors::ErrorClass;
use crate::state::stream::{once, Failure, Outcome, Partial, Pause, Route, Switch};
use crate::state::Ctx;

/// Silence after which the next model is asked as well. Good ones may think for a while.
const SILENCE: Duration = Duration::from_secs(40);

/// What is known of one of the two.
#[derive(Debug, Default)]
struct Lane {
    began: AtomicBool,
    left: AtomicBool,
}

impl Lane {
    /// It said something, so the other one is not needed.
    fn begins(&self) {
        self.began.store(true, Relaxed);
    }

    /// Its own model gave up, and it would now ask the one that runs beside it already.
    fn leaves(&self) {
        self.left.store(true, Relaxed);
    }

    fn has_begun(&self) -> bool {
        self.began.load(Relaxed)
    }
}

type Turn<'a, T, E> = Pin<Box<dyn Future<Output = Result<T, E>> + 'a>>;

/// Runs `first`, and `second` beside it once `wait` has gone by without a word. `true` when the
/// second one did it. The other is given up at once.
async fn race<T, E>(
    (first, a): (Turn<'_, T, E>, &Lane),
    (second, b): (Turn<'_, T, E>, &Lane),
    wait: Duration,
) -> (bool, Result<T, E>) {
    let (mut first, mut second) = (Some(first), Some(second));
    let mut late = Box::pin(tokio::time::sleep(wait));
    let mut both = false;
    poll_fn(|cx| {
        if b.has_begun() || (both && a.left.load(Relaxed) && !a.has_begun() && second.is_some()) {
            first = None;
        }
        if let Some(turn) = first.as_mut() {
            if let Poll::Ready(done) = turn.as_mut().poll(cx) {
                if done.is_ok() || !both || second.is_none() || a.has_begun() {
                    return Poll::Ready((false, done));
                }
                first = None;
            }
        }
        if a.has_begun() {
            second = None;
            return Poll::Pending;
        }
        both = both || late.as_mut().poll(cx).is_ready();
        if both {
            if let Some(turn) = second.as_mut() {
                if let Poll::Ready(done) = turn.as_mut().poll(cx) {
                    if done.is_ok() || first.is_none() || b.has_begun() {
                        return Poll::Ready((true, done));
                    }
                    second = None;
                }
            }
        }
        if b.has_begun() {
            first = None;
        }
        Poll::Pending
    })
    .await
}

/// Runs the turn over the models in order; for large work the next model starts beside the first when that stays silent.
pub async fn beside(
    ctx: &Ctx,
    asked: Vec<Route>,
    more: bool,
    path: &[Message],
    system: Option<&str>,
    triggers: Triggers,
    on_partial: &mut impl FnMut(Partial),
) -> Result<Outcome, Box<Failure>> {
    if triggers.patience == 0 || asked.len() < 2 {
        return once(ctx, asked, more, path, system, triggers, on_partial).await;
    }
    let (a, b) = (Lane::default(), Lane::default());
    let from = asked[0].profile.clone();
    let rest = asked[1..].to_vec();
    let show = Mutex::new(on_partial);
    let tell = |p: Partial| {
        if let Ok(mut show) = show.lock() {
            show(p);
        }
    };
    let says = |p: &Partial| !p.text.is_empty() || !p.reasoning.is_empty();
    let mut one = |p: Partial| {
        match says(&p) {
            true => a.begins(),
            false if p.pause == Pause::None => a.leaves(),
            false => {}
        }
        tell(p);
    };
    let mut two = |p: Partial| {
        if says(&p) {
            b.begins();
        }
        if b.has_begun() {
            tell(p);
        }
    };
    let first = once(ctx, asked, more, path, system, triggers, &mut one);
    let second = once(ctx, rest, more, path, system, triggers, &mut two);
    let (other, mut done) = race((Box::pin(first), &a), (Box::pin(second), &b), SILENCE).await;
    if let (true, Ok(out)) = (other, &mut done) {
        let (to, class) = (out.profile.clone(), ErrorClass::Server);
        out.switches = vec![Switch { from, to, class }];
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAIT: Duration = Duration::from_millis(40);

    /// Says something after `speaks` ms and ends 60 ms later.
    fn turn(speaks: u64, ok: bool, lane: &Lane) -> Turn<'_, u64, u64> {
        Box::pin(async move {
            tokio::time::sleep(Duration::from_millis(speaks)).await;
            if ok {
                lane.begins();
                tokio::time::sleep(Duration::from_millis(60)).await;
                Ok(speaks)
            } else {
                Err(speaks)
            }
        })
    }

    async fn run(first: (u64, bool), second: (u64, bool)) -> (bool, Result<u64, u64>) {
        let (a, b) = (Lane::default(), Lane::default());
        let one = turn(first.0, first.1, &a);
        let two = turn(second.0, second.1, &b);
        race((one, &a), (two, &b), WAIT).await
    }

    #[tokio::test]
    async fn the_first_to_speak_does_the_work() {
        // Quick enough: the second is never asked.
        assert_eq!(run((5, true), (1, true)).await, (false, Ok(5)));
        // Silent for too long.
        assert_eq!(run((900, true), (5, true)).await, (true, Ok(5)));
        // It speaks up just before the other.
        assert_eq!(run((60, true), (900, true)).await, (false, Ok(60)));
        // One of them fails while the other still works.
        assert_eq!(run((60, false), (90, true)).await, (true, Ok(90)));
        assert_eq!(run((200, true), (5, false)).await, (false, Ok(200)));
        // An early failure is told at once.
        assert_eq!(run((5, false), (1, true)).await, (false, Err(5)));
    }
}
