//! Tries the models of all providers in the background: those that work are switched on, those
//! that do not are switched off. What cannot be told, because a provider is out of reach or lets
//! nothing more through, stays the way it was.

use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

use dioxus::prelude::{GlobalSignal, Signal};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::task::AbortHandle;

use super::pace::Pace;
use super::tries::one;
use crate::config::work_strings as text;
use crate::platform;
use crate::services::provider_groups::{
    group_profiles, group_title, host_of, GroupKey, ProviderGroup,
};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::{profiles, settings};
use crate::terminal::RUNTIME;

/// Setting that keeps how the last check ended.
const LAST: &str = "models.check";
/// How often the notice of the phone is renewed.
const TICK: Duration = Duration::from_secs(1);

/// How far one provider is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    #[default]
    Waiting,
    Listing,
    Testing,
    Done,
    /// It cannot be reached. Nothing was changed.
    Away,
    /// It lets nothing more through for now. The rest was not changed.
    Limited,
    NoKey,
}

impl State {
    pub fn over(self) -> bool {
        !matches!(self, Self::Waiting | Self::Listing | Self::Testing)
    }
}

/// One provider and what was found so far.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub key: GroupKey,
    pub name: String,
    pub state: State,
    pub total: usize,
    /// Working, and on now.
    pub on: usize,
    /// Not working, and off now.
    pub off: usize,
    /// Not known, and as before.
    pub kept: usize,
}

impl Row {
    pub fn done(&self) -> usize {
        self.on + self.off + self.kept
    }
}

/// A whole check.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub rows: Vec<Row>,
    #[serde(skip)]
    pub running: bool,
    /// When it ended, in seconds; 0 before the first one.
    pub ended: i64,
    /// The person ended it early.
    pub stopped: bool,
}

impl Check {
    fn sum(&self, of: impl Fn(&Row) -> usize) -> usize {
        self.rows.iter().map(of).sum()
    }

    /// Models looked at, and all there are as far as is known.
    pub fn far(&self) -> (usize, usize) {
        (self.sum(Row::done), self.sum(|r| r.total))
    }

    /// Working, not working, and unknown.
    pub fn found(&self) -> (usize, usize, usize) {
        (
            self.sum(|r| r.on),
            self.sum(|r| r.off),
            self.sum(|r| r.kept),
        )
    }

    /// Every provider has said what it offers, so the number of all models is final.
    pub fn listed(&self) -> bool {
        let early = |r: &Row| matches!(r.state, State::Waiting | State::Listing);
        !self.rows.iter().any(early)
    }
}

static NOW: LazyLock<watch::Sender<Check>> = LazyLock::new(|| watch::Sender::new(Check::default()));
/// The same for the pages, see `ui::settings::provider_models::check`.
pub static CHECK: GlobalSignal<Check> = Signal::global(Check::default);
static WORK: Mutex<Option<AbortHandle>> = Mutex::new(None);

pub fn news() -> watch::Receiver<Check> {
    NOW.subscribe()
}

/// Brings back how the last check ended, once after the start of the app.
pub fn recall(ctx: &Ctx) {
    let kept = settings::get(&ctx.db, &ctx.owner_id, LAST).ok().flatten();
    let last: Option<Check> = kept.and_then(|s| serde_json::from_str(&s).ok());
    NOW.send_if_modified(|c| match last {
        Some(l) if !c.running && c.ended == 0 => {
            *c = l;
            true
        }
        _ => false,
    });
}

/// Ends a check early. What it found so far stays.
pub fn stop(ctx: &Ctx) {
    let mut work = WORK.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(old) = work.take() else { return };
    old.abort();
    if NOW.borrow().running {
        end(ctx, true);
    }
}

fn end(ctx: &Ctx, stopped: bool) {
    NOW.send_modify(|c| {
        (c.running, c.stopped, c.ended) = (false, stopped, now_secs());
    });
    let json = serde_json::to_string(&*NOW.borrow()).unwrap_or_default();
    let _ = settings::set(&ctx.db, &ctx.owner_id, LAST, &json);
}

/// Keeps the app awake while the check lives, whatever is on screen.
struct Awake;

impl Awake {
    fn new() -> Self {
        platform::reply_running(text::CHECKING_MODELS, "models");
        Self
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        platform::reply_stopped();
    }
}

/// The providers a check asks.
fn groups(ctx: &Ctx) -> Vec<ProviderGroup> {
    let all = profiles::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    group_profiles(&all)
}

/// Begins a check of all providers there are now, unless one is under way.
pub fn begin(ctx: &Ctx) {
    let mut work = WORK.lock().unwrap_or_else(PoisonError::into_inner);
    if NOW.borrow().running {
        return;
    }
    let all = groups(ctx);
    let row = |g: &ProviderGroup| {
        let preset = ctx.presets.get(&g.key.0).map(|p| p.name.as_str());
        Row {
            key: g.key.clone(),
            name: group_title(preset, &g.key.0, &g.key.1),
            state: State::Waiting,
            total: g.members.len(),
            on: 0,
            off: 0,
            kept: 0,
        }
    };
    NOW.send_replace(Check {
        rows: all.iter().map(row).collect(),
        running: true,
        ..Check::default()
    });
    let ctx = ctx.clone();
    let task = RUNTIME.spawn(async move {
        let _awake = Awake::new();
        // Two keys of one provider share its patience, so they are asked one after the other.
        let mut hosts: Vec<(String, Vec<(usize, ProviderGroup)>)> = Vec::new();
        for (at, g) in all.into_iter().enumerate() {
            let host = host_of(&g.key.1);
            match hosts.iter_mut().find(|(h, _)| *h == host) {
                Some((_, list)) => list.push((at, g)),
                None => hosts.push((host, vec![(at, g)])),
            }
        }
        let each = hosts.into_iter().map(|(_, list)| async {
            let mut pace = Pace::default();
            for (at, g) in list {
                one(&ctx, at, &g, &mut pace).await;
            }
        });
        let all = join_all(each);
        tokio::pin!(all);
        let mut told = None;
        loop {
            tokio::select! {
                _ = &mut all => break,
                () = tokio::time::sleep(TICK) => {
                    let now = NOW.borrow().clone();
                    let far = now.far();
                    if told != Some(far) {
                        platform::progress(text::CHECKING_MODELS, &far_text(&now), far.0, far.1, "models");
                        told = Some(far);
                    }
                }
            }
        }
        end(&ctx, false);
        let said = found_text(&NOW.borrow());
        platform::notify_done(text::MODELS_CHECKED, &said, "models");
    });
    *work = Some(task.abort_handle());
}

/// "45 of 180 tested · 32 working".
pub fn far_text(c: &Check) -> String {
    let ((done, all), (on, _, _)) = (c.far(), c.found());
    format!(
        "{done} {} {all} {} \u{b7} {on} {}",
        text::CHECK_OF,
        text::CHECK_TESTED,
        text::CHECK_WORKING
    )
}

/// "62 working and on · 118 off · 9 unchanged".
pub fn found_text(c: &Check) -> String {
    let (on, off, kept) = c.found();
    let mut said = format!("{on} {} \u{b7} {off} {}", text::CHECK_ON, text::CHECK_OFF);
    if kept > 0 {
        said = format!("{said} \u{b7} {kept} {}", text::CHECK_KEPT);
    }
    said
}

/// Notes something about the provider in line `at`.
pub(super) fn change(at: usize, f: impl FnOnce(&mut Row)) {
    NOW.send_modify(|c| {
        if let Some(r) = c.rows.get_mut(at) {
            f(r);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sums_are_told() {
        let row = |on, off, kept, state| Row {
            key: ("custom".into(), "https://a.b/v1".into(), None),
            name: "a.b".into(),
            state,
            total: 10,
            on,
            off,
            kept,
        };
        let mut c = Check {
            rows: vec![row(4, 5, 1, State::Done), row(2, 0, 0, State::Testing)],
            ..Check::default()
        };
        assert_eq!((c.far(), c.found()), ((12, 20), (6, 5, 1)));
        assert!(c.listed());
        assert_eq!(far_text(&c), "12 of 20 tested \u{b7} 6 working");
        assert!(found_text(&c).ends_with("1 unchanged"));
        c.rows[1].state = State::Listing;
        c.rows[0].kept = 0;
        assert!(!c.listed() && !found_text(&c).contains("unchanged"));
        // It survives a restart, but never as one that is still running.
        c.running = true;
        let json = serde_json::to_string(&c).expect("json");
        let back: Check = serde_json::from_str(&json).expect("back");
        assert!(!back.running && back.rows == c.rows);
    }
}
