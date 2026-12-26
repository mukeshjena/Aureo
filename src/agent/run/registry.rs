//! The runs there are, by conversation, and what the screens ask of them.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;

use super::{lock, stamp, Decision, Job, Live, Run, Verdict};
use crate::agent::{jobs, protocol};
use crate::config::code_strings as text;
use crate::markdown::gist;
use crate::state::session::Target;
use crate::state::Ctx;
use crate::storage::repos::code::{self, Kind, Place};

static RUNS: LazyLock<Mutex<HashMap<Place, Arc<Run>>>> = LazyLock::new(Mutex::default);

fn find(at: &Place) -> Option<Arc<Run>> {
    lock(&RUNS).get(at).cloned()
}

/// The runs of every conversation of a project.
fn of(project: &str) -> Vec<(i64, Arc<Run>)> {
    let runs = lock(&RUNS);
    let mine = runs.iter().filter(|(at, _)| at.project == project);
    mine.map(|(at, run)| (at.session, run.clone())).collect()
}

/// State of a conversation's latest run, if it had one since the app started.
pub fn state(at: &Place) -> Option<Live> {
    find(at).map(|r| r.snapshot())
}

/// The same for the screen that shows it, which makes it able to try pages.
pub fn watch(at: &Place) -> Option<Live> {
    let run = find(at)?;
    *lock(&run.seen) = Some(Instant::now());
    Some(run.snapshot())
}

/// The work on a project as a whole: whether any conversation runs, and how much was changed.
pub fn snapshot(project: &str) -> Option<Live> {
    let all = of(project);
    let mut out = Live::default();
    for (_, run) in &all {
        let live = lock(&run.live);
        out.running |= live.running;
        out.changed += live.changed;
    }
    (!all.is_empty()).then_some(out)
}

/// The conversations that run, each with whether it waits for the person.
pub fn active(project: &str) -> Vec<(i64, bool)> {
    let mut out: Vec<(i64, bool)> = of(project)
        .into_iter()
        .filter_map(|(session, run)| {
            let live = lock(&run.live);
            live.running.then_some((session, live.waits()))
        })
        .collect();
    out.sort_unstable();
    out
}

/// What the screen found when it tried the page.
pub fn tried(at: &Place, verdict: Verdict) {
    if let Some(tx) = find(at).and_then(|r| lock(&r.verdict).take()) {
        let _ = tx.send(verdict);
    }
}

/// Whether any conversation of the project runs.
pub fn is_running(project: &str) -> bool {
    !active(project).is_empty()
}

/// Whether this conversation runs.
pub fn is_working(at: &Place) -> bool {
    state(at).is_some_and(|l| l.running)
}

fn halt(run: &Run) {
    run.stopped.store(true, Ordering::SeqCst);
    // Everything that waits hears it: helpers work side by side.
    run.stop.notify_waiters();
}

pub fn stop(at: &Place) {
    if let Some(run) = find(at) {
        halt(&run);
    }
}

/// Stops everything that works on a project, which is about to go.
pub fn stop_all(project: &str) {
    for (_, run) in of(project) {
        halt(&run);
    }
}

/// Drops what is left of a deleted conversation's last run.
pub fn forget(at: &Place) {
    let mut runs = lock(&RUNS);
    if runs.get(at).is_some_and(|r| !r.snapshot().running) {
        runs.remove(at);
    }
}

/// Whether another run of the project changed `path` after the number `since`.
pub fn others_wrote(at: &Place, path: &str, since: u64) -> bool {
    of(&at.project)
        .iter()
        .any(|(session, run)| *session != at.session && run.wrote_since(path, since))
}

/// Whether any conversation of the project changed `path` after the number `since`.
pub fn anyone_wrote(project: &str, path: &str, since: u64) -> bool {
    let runs = of(project);
    runs.iter().any(|(_, run)| run.wrote_since(path, since))
}

/// Notes files that a command of the conversation changed in the background.
pub fn mark(at: &Place, paths: &[String]) {
    let Some(run) = find(at) else { return };
    paths.iter().for_each(|p| run.wrote(p));
    run.update(|l| {
        if l.running {
            l.changed += paths.len();
        }
    });
}

/// Times in a row a conversation goes on by itself, so it cannot keep itself going for ever.
const BY_ITSELF: usize = 20;

/// Whether a command ended by itself that the agent does not know of, and it may go on for it.
pub fn is_called(ctx: &Ctx, at: &Place) -> bool {
    if !jobs::calls(at) {
        return false;
    }
    let all = code::entries(&ctx.db, &ctx.owner_id, at).unwrap_or_default();
    let since = all.iter().rev().take_while(|e| e.kind != Kind::User);
    since.filter(|e| jobs::told::is_end(e)).count() < BY_ITSELF
}

/// Goes on with a conversation that had finished, because a command it left running ended.
/// `false` when it does not: it works right now, was stopped, or did not finish.
fn wake(ctx: &Ctx, at: &Place) -> bool {
    let rests = find(at).is_some_and(|r| {
        !r.snapshot().running && !r.is_stopped() && r.rested.load(Ordering::SeqCst)
    });
    let goes = rests && is_called(ctx, at);
    if goes {
        start(ctx, at, Job::Work);
    }
    goes
}

/// A command in the background came to its end: the agent hears of it, or else the person.
pub fn job_ended(ctx: &Ctx, at: &Place, title: &str) {
    if !wake(ctx, at) && !is_working(at) {
        let go = Target::Code(at.project.clone(), Some(at.session)).to_string();
        crate::platform::notify_done(text::JOB_ENDED, title, &go);
    }
}

type Turn = Arc<tokio::sync::Mutex<()>>;

/// Commands say nothing about the files they change, so those of one project take turns: what
/// changed during a command is then its own.
pub fn command_turn(project: &str) -> Turn {
    static TURNS: LazyLock<Mutex<HashMap<String, Turn>>> = LazyLock::new(Mutex::default);
    lock(&TURNS).entry(project.to_string()).or_default().clone()
}

/// Whether another conversation is at work on one of these files, so putting them back would
/// take its changes along. While it runs a command there is no telling what it touches.
pub fn clash(at: &Place, paths: &[&str]) -> bool {
    of(&at.project).iter().any(|(session, run)| {
        if *session == at.session {
            return false;
        }
        let live = run.snapshot();
        live.running && (live.command.is_some() || paths.iter().any(|p| run.wrote_since(p, 0)))
    })
}

pub fn answer(at: &Place, decision: Decision) {
    if let Some(tx) = find(at).and_then(|r| lock(&r.answer).take()) {
        let _ = tx.send(decision);
    }
}

/// Answers the open question `number`; `None` skips it.
pub fn reply(at: &Place, number: u64, words: Option<String>) {
    let Some(run) = find(at) else { return };
    let mut live = lock(&run.live);
    if live.question.as_ref().is_some_and(|q| q.number == number) {
        live.question = None;
        if let Some(tx) = lock(&run.reply).take() {
            let _ = tx.send(words);
        }
    }
}

/// Sends a message to the conversation that is open in the project.
pub fn send(ctx: &Ctx, project: &str, message: &str) {
    if let Some(p) = code::get(&ctx.db, &ctx.owner_id, project) {
        send_to(ctx, &p.place(), message);
    }
}

/// Sends a message. An open question takes it as its answer. While the agent works it waits for
/// the next step, and it answers an open approval with no; otherwise it is stored and a run
/// starts.
pub fn send_to(ctx: &Ctx, at: &Place, message: &str) {
    if let Some(run) = find(at) {
        let mut live = lock(&run.live);
        if live.running {
            if live.question.is_some() && !run.is_stopped() {
                live.question = None;
                if let Some(tx) = lock(&run.reply).take() {
                    if tx.send(Some(message.to_string())).is_ok() {
                        return;
                    }
                }
            }
            live.queued.push(message.to_string());
            let asked = live.pending.is_some();
            drop(live);
            if asked {
                answer(at, Decision::Reject);
            }
            return;
        }
    }
    let now = crate::state::now_secs();
    let _ = code::append(&ctx.db, &ctx.owner_id, at, Kind::User, message, "", now);
    if let Some(mut p) = code::get(&ctx.db, &ctx.owner_id, &at.project) {
        p.updated_at = now;
        let _ = code::update(&ctx.db, &ctx.owner_id, &p);
    }
    start(ctx, at, Job::Work);
}

/// Takes back all messages the agent has not read yet.
pub fn take_back(at: &Place) -> Vec<String> {
    find(at).map(|r| r.take_queue()).unwrap_or_default()
}

/// Takes back a message the agent has not read yet; `false` when it was read already.
pub fn unsend(at: &Place, index: usize, words: &str) -> bool {
    find(at).is_some_and(|r| {
        let mut live = lock(&r.live);
        let there = live.queued.get(index).is_some_and(|w| w == words);
        if there {
            live.queued.remove(index);
        }
        there
    })
}

/// Starts a run unless the conversation already has one.
pub fn start(ctx: &Ctx, at: &Place, job: Job) {
    // The project may have been removed in the meantime.
    if code::get(&ctx.db, &ctx.owner_id, &at.project).is_none() {
        return;
    }
    let run = {
        let mut runs = lock(&RUNS);
        if runs.get(at).is_some_and(|r| r.snapshot().running) {
            return;
        }
        let run = Arc::new(Run {
            go: Target::Code(at.project.clone(), Some(at.session)).to_string(),
            ..Run::default()
        });
        run.update(|l| {
            l.running = true;
            l.since = crate::state::now_secs();
        });
        runs.insert(at.clone(), run.clone());
        run
    };
    crate::platform::reply_running(text::RUNNING_TITLE, &run.go);
    let (ctx, at) = (ctx.clone(), at.clone());
    let worker = run.clone();
    let spawned = std::thread::Builder::new()
        .name("agent".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            if let Ok(rt) = runtime {
                rt.block_on(crate::agent::engine::run(&ctx, &worker, &at, job));
            }
            let left = finish(&worker);
            let goes_on = if left.is_empty() {
                wake(&ctx, &at)
            } else {
                send_to(&ctx, &at, &left.join("\n\n"));
                true
            };
            over(&ctx, &worker, &at, goes_on);
        });
    if spawned.is_err() {
        finish(&run);
        crate::platform::reply_stopped();
    }
}

/// Ends the run; returns messages that came too late for it.
fn finish(run: &Run) -> Vec<String> {
    let mut left = Vec::new();
    run.update(|l| {
        left = std::mem::take(&mut l.queued);
        l.running = false;
        l.status.clear();
        l.text.clear();
        l.thought.clear();
        l.pending = None;
        l.question = None;
        l.trial = None;
        l.command = None;
        l.job.clear();
        l.output.clear();
        l.history = stamp();
    });
    lock(&run.reply).take();
    left
}

/// Letters of the agent's last words in a notice of the phone.
const NOTICE: usize = 220;

/// How the last words of the agent begin, and the name of the project.
fn last_words(ctx: &Ctx, at: &Place) -> (String, String) {
    let all = code::entries(&ctx.db, &ctx.owner_id, at).unwrap_or_default();
    let mine = all.iter().rev().take_while(|e| e.kind != Kind::User);
    let last = mine.into_iter().find(|e| e.kind == Kind::Assistant);
    let words = last.map(|e| gist(&protocol::parse(&e.content).prose, NOTICE));
    let project = code::get(&ctx.db, &ctx.owner_id, &at.project);
    let name = project.map(|p| p.name).unwrap_or_default();
    (words.unwrap_or_default(), name)
}

/// What the notification at the end says: the title and the line below.
fn said(stopped: bool, awaited: &[String], last: &str) -> (&'static str, String) {
    let title = match (stopped, awaited) {
        (true, _) => text::NOTIFY_STOPPED,
        (false, []) => text::NOTIFY_DONE,
        (false, _) => text::NOTIFY_WAITS,
    };
    let body = match awaited {
        [] if last.is_empty() || stopped => text::NOTIFY_BODY.to_string(),
        [] => last.to_string(),
        [one] => format!("{} {one}", text::STILL_RUNS),
        all => format!("{} {}", all.len(), text::JOBS_RUNNING),
    };
    (title, body)
}

/// Tells the person that the work is over, unless it goes on at once. Commands that still run
/// are mentioned, because the work goes on when they end.
fn over(ctx: &Ctx, run: &Run, at: &Place, goes_on: bool) {
    let awaited = jobs::awaited(at);
    if !goes_on {
        let (last, project) = last_words(ctx, at);
        let (title, body) = said(run.is_stopped(), &awaited, &last);
        let title = match project.is_empty() {
            true => title.to_string(),
            false => format!("{project}: {title}"),
        };
        crate::platform::notify_done(&title, &body, &run.go);
    }
    // Last, so the phone keeps the app awake in between.
    crate::platform::reply_stopped();
    if !goes_on && !awaited.is_empty() {
        crate::platform::reply_retitled(text::JOB_RUNNING, &run.go);
    }
}

#[cfg(test)]
mod tests;
