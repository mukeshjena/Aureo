//! One provider of a check: what it offers, and which of it works.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use tokio::task::JoinSet;

use super::check::{change, State};
use super::ops::{self, Conn};
use super::pace::{Pace, GAP};
use crate::providers::client::ClientError;
use crate::providers::errors::ErrorClass;
use crate::providers::models::list_models;
use crate::services::profile_cfg::store;
use crate::services::provider_groups::{merge_rows, ModelRow, ProbeStatus, ProviderGroup};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::profiles;

/// A model that worked this many seconds ago is not asked again: a check that was stopped goes
/// on where it was, and small daily limits last longer.
const FRESH: i64 = 600;
/// How often one model may run into a limit before it is left as it is.
const PUT_OFF: u8 = 3;
/// A used-up amount that comes back within so many seconds is worth waiting for.
const SOON: u64 = 60;
/// Requests in a row that do not even reach the provider.
const LOST: u32 = 4;
/// What follows from an answer.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    On,
    Off,
    /// Not working, unless the whole provider turns out to be away.
    Doubt,
    /// Once more, without a limit to the length: some models need room to think, and others do
    /// not know the option.
    Again,
    /// After a pause.
    Later(Option<u64>),
    /// The amount for this one model is used up, but soon there is more.
    Refill(u64),
    /// The request did not get there.
    Lost,
}

/// A model that is still to be tried.
struct Turn {
    row: ModelRow,
    /// Already asked once without a result, so now without a limit to the length.
    open: bool,
    waits: u8,
    after: Instant,
}

fn verdict(got: &Result<u128, ClientError>, first: bool) -> Verdict {
    match got {
        Ok(_) => Verdict::On,
        Err(ClientError::Http {
            class: ErrorClass::RateLimit,
            retry_after,
            ..
        }) => Verdict::Later(*retry_after),
        Err(ClientError::Http {
            class: ErrorClass::Quota,
            retry_after: Some(s),
            ..
        }) if *s <= SOON => Verdict::Refill(*s),
        Err(ClientError::Http {
            status: 401..=404, ..
        }) => Verdict::Off,
        Err(ClientError::Http {
            class: ErrorClass::Quota | ErrorClass::Auth,
            ..
        }) => Verdict::Off,
        Err(ClientError::Network(_)) if !first => Verdict::Lost,
        // Whoever is silent for so long is no help in a chat either.
        Err(ClientError::Timeout) => Verdict::Doubt,
        Err(_) if first => Verdict::Again,
        Err(e) if e.class() == ErrorClass::Server => Verdict::Doubt,
        Err(_) => Verdict::Off,
    }
}

/// Lists and tries the models of one provider.
pub(super) async fn one(ctx: &Ctx, at: usize, g: &ProviderGroup, pace: &mut Pace) {
    let Some(conn) = Conn::of(ctx, &g.members) else {
        let n = g.members.len();
        change(at, |r| (r.state, r.kept) = (State::NoKey, n));
        return;
    };
    change(at, |r| r.state = State::Listing);
    let mut list = list_models(&conn.preset, &conn.base_url, &conn.key).await;
    if let Err(ClientError::Http {
        class: ErrorClass::RateLimit,
        retry_after,
        ..
    }) = &list
    {
        pace.limited(Instant::now(), *retry_after);
        tokio::time::sleep(pace.rest(Instant::now()).unwrap_or_default()).await;
        list = list_models(&conn.preset, &conn.base_url, &conn.key).await;
    }
    let list = match list {
        Ok((list, _)) => list,
        Err(ClientError::Network(_)) => {
            let n = g.members.len();
            change(at, |r| (r.state, r.kept) = (State::Away, n));
            return;
        }
        // Some offer no list; the models that are saved can still be tried.
        Err(_) => Vec::new(),
    };
    ops::save_list_prices(ctx, &g.members, &list);
    let group = g.members.first().map(ops::group_id).unwrap_or_default();
    let before = store::load_probes(&ctx.db, &ctx.owner_id, &group);
    let rows = merge_rows(&g.members, &list);
    change(at, |r| (r.state, r.total) = (State::Testing, rows.len()));
    let mut queue: VecDeque<Turn> = VecDeque::new();
    for row in rows {
        let known = before.get(&row.id);
        if known.is_some_and(|p| p.ok_ms.is_some() && now_secs() - p.ts < FRESH) {
            settle(ctx, g, &conn, &row, true);
            change(at, |r| r.on += 1);
        } else {
            queue.push_back(Turn {
                row,
                open: false,
                waits: 0,
                after: Instant::now(),
            });
        }
    }
    let end = all_of(ctx, at, g, &conn, &group, queue, pace).await;
    change(at, |r| {
        r.kept = r.total.saturating_sub(r.on + r.off);
        r.state = end;
    });
}

/// Tries what is in the queue, as many at once as the provider bears.
async fn all_of(
    ctx: &Ctx,
    at: usize,
    g: &ProviderGroup,
    conn: &Conn,
    group: &str,
    mut queue: VecDeque<Turn>,
    pace: &mut Pace,
) -> State {
    let mut out = JoinSet::new();
    let mut next = Instant::now();
    let (mut doubts, mut lost): (Vec<ModelRow>, u32) = (Vec::new(), 0);
    // Whether the provider itself gave an answer, and not just what stands in for it.
    let mut there = false;
    loop {
        let now = Instant::now();
        let given_up = pace.over() || lost >= LOST;
        let room = !given_up && !queue.is_empty() && out.len() < pace.lanes();
        let due = queue.iter().map(|t| t.after).min().unwrap_or(now);
        let left = next.max(due).saturating_duration_since(now);
        let wait = pace.rest(now).unwrap_or_default().max(left);
        if room && wait.is_zero() {
            let ready = queue.iter().position(|t| t.after <= now);
            if let Some(turn) = ready.and_then(|i| queue.remove(i)) {
                let conn = conn.clone();
                out.spawn(async move {
                    let got = conn.quick(&turn.row.id, !turn.open).await;
                    (turn, got)
                });
                next = now + GAP;
            }
            continue;
        }
        if !room && out.is_empty() {
            break;
        }
        let (mut turn, got) = tokio::select! {
            Some(end) = out.join_next(), if !out.is_empty() => match end {
                Ok(e) => e,
                Err(_) => continue,
            },
            () = tokio::time::sleep(wait), if room => continue,
        };
        let status = ProbeStatus::from_result(&got);
        let id = turn.row.id.clone();
        let keep = || ops::save_probes(ctx, group, &[(id, status)]);
        let verdict = verdict(&got, !turn.open);
        if verdict != Verdict::Lost {
            lost = 0;
        }
        match verdict {
            Verdict::On => {
                keep();
                (there, _) = (true, pace.answered());
                settle(ctx, g, conn, &turn.row, true);
                change(at, |r| r.on += 1);
            }
            Verdict::Off => {
                keep();
                (there, _) = (true, pace.answered());
                settle(ctx, g, conn, &turn.row, false);
                change(at, |r| r.off += 1);
            }
            Verdict::Doubt => {
                keep();
                doubts.push(turn.row);
                // Counted as unknown until the provider has shown that it is there.
                change(at, |r| r.kept += 1);
            }
            Verdict::Again => {
                turn.open = true;
                queue.push_front(turn);
            }
            Verdict::Refill(wait) if turn.waits == 0 => {
                turn.waits = 1;
                turn.after = Instant::now() + Duration::from_secs(wait);
                queue.push_back(turn);
            }
            Verdict::Refill(_) => {
                keep();
                there = true;
                settle(ctx, g, conn, &turn.row, false);
                change(at, |r| r.off += 1);
            }
            Verdict::Later(hint) => {
                // Those that were on their way when the limit came did not run into it themselves.
                if pace.rest(Instant::now()).is_none() {
                    turn.waits += 1;
                }
                pace.limited(Instant::now(), hint);
                match turn.waits < PUT_OFF {
                    true => queue.push_back(turn),
                    false => change(at, |r| r.kept += 1),
                }
            }
            Verdict::Lost => {
                lost += 1;
                change(at, |r| r.kept += 1);
            }
        }
    }
    if there {
        for row in &doubts {
            settle(ctx, g, conn, row, false);
        }
        change(at, |r| {
            r.off += doubts.len();
            r.kept = r.kept.saturating_sub(doubts.len());
        });
    }
    match () {
        () if pace.over() => State::Limited,
        () if !there && (lost > 0 || !doubts.is_empty()) => State::Away,
        () => State::Done,
    }
}

/// Switches a model the way it was found, unless its provider was removed in the meantime.
fn settle(ctx: &Ctx, g: &ProviderGroup, conn: &Conn, row: &ModelRow, on: bool) {
    let now = ops::load_group(ctx, &g.key);
    let Some(first) = now.first() else { return };
    // The person or an earlier test may have changed it since the list was read.
    let mine: Vec<_> = now.iter().filter(|p| p.model_id == row.id).collect();
    if on && mine.is_empty() {
        let _ = ops::add_model(ctx, first, &conn.key, &row.id);
        return;
    }
    if on {
        for p in mine.iter().filter(|p| p.exhausted_until.is_some()) {
            let _ = profiles::set_exhausted(&ctx.db, &ctx.owner_id, &p.id, None);
        }
        if mine.iter().any(|p| p.enabled) {
            return;
        }
        let _ = profiles::set_enabled(&ctx.db, &ctx.owner_id, &mine[0].id, true);
        return;
    }
    for p in mine.iter().filter(|p| p.enabled) {
        let _ = profiles::set_enabled(&ctx.db, &ctx.owner_id, &p.id, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http(status: u16, class: ErrorClass, retry_after: Option<u64>) -> Result<u128, ClientError> {
        Err(ClientError::Http {
            status,
            class,
            retry_after,
            message: String::new(),
        })
    }

    #[test]
    fn only_a_clear_answer_switches_a_model() {
        assert_eq!(verdict(&Ok(300), true), Verdict::On);
        let gone = http(404, ErrorClass::Other, None);
        assert_eq!(verdict(&gone, true), Verdict::Off);
        let empty = http(402, ErrorClass::Quota, None);
        assert_eq!(verdict(&empty, true), Verdict::Off);
        let busy = http(429, ErrorClass::RateLimit, Some(9));
        assert_eq!(verdict(&busy, false), Verdict::Later(Some(9)));
        // An amount per minute comes back, one per day does not.
        let minute = http(429, ErrorClass::Quota, Some(33));
        assert_eq!(verdict(&minute, true), Verdict::Refill(33));
        let day = http(429, ErrorClass::Quota, Some(3600));
        assert_eq!(verdict(&day, true), Verdict::Off);
        // An option it does not know, or no room to think: asked again in another way.
        let odd = http(400, ErrorClass::Other, None);
        assert_eq!(verdict(&odd, true), Verdict::Again);
        assert_eq!(verdict(&odd, false), Verdict::Off);
        assert_eq!(verdict(&Err(ClientError::Empty), true), Verdict::Again);
        // What may be the fault of the whole provider is decided at the end.
        let down = http(503, ErrorClass::Server, None);
        assert_eq!(verdict(&down, false), Verdict::Doubt);
        let lost = Err(ClientError::Network(String::new()));
        assert_eq!(verdict(&lost, true), Verdict::Again);
        assert_eq!(verdict(&lost, false), Verdict::Lost);
    }
}
