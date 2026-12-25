//! One job of the agent, from the first question to the closing entry.

use super::report::End;
use super::{Session, Step, Turn, MAX_STEPS};
use crate::agent::context::skills;
use crate::agent::run::{self, Job, Run};
use crate::config::code_strings as text;
use crate::made;
use crate::memory::{self, Heard};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{Entry, Kind, Place};
use crate::storage::repos::memory::Origin;

/// Runs one job to the end.
pub async fn run(ctx: &Ctx, run: &Run, at: &Place, job: Job) {
    let s = Session { ctx, run, at };
    if job == Job::Compact {
        return s.compact_now().await;
    }
    loop {
        let mut turn = Turn::default();
        s.take_in(&mut turn);
        let last = s.entries().into_iter().rfind(|e| e.kind == Kind::User);
        if let Some(last) = &last {
            turn.id = last.id;
        }
        if let Some(id) = s.woken() {
            // Work that goes on because a command ended is a piece of its own.
            turn.id = id;
        } else if let Some(last) = last.filter(|_| turn.kept.is_empty()) {
            // One that was taken in just now was heeded already.
            s.heed(&mut turn, &last.content);
        }
        (turn.large, turn.copy) = s.equip(turn.id);
        let folder = s.project().and_then(|p| made::folder(&p.root));
        turn.seen = folder.map(|dir| {
            let seen = made::look(&dir);
            (dir, seen)
        });
        let began = now_secs();
        run.update(|l| l.step = 0);
        turn.tried_at = run.snapshot().changed;
        let mut end = End::Paused;
        for _ in 0..MAX_STEPS {
            if run.is_stopped() {
                end = End::Stopped;
                break;
            }
            s.take_in(&mut turn);
            if let Step::End(e) = s.step(&mut turn).await {
                end = e;
                break;
            }
        }
        s.finish(&turn, end, now_secs() - began);
        run.rest(end == End::Done);
        memory::tell(memory::News {
            origin: Origin::Code,
            place: memory::place_of(at),
            reply: at.key(),
            tally: turn.kept_tally,
        });
        if !matches!(end, End::Failed | End::Gone) {
            let own = s.project().and_then(|p| p.profile_id);
            let model = ctx.project_model(own.as_ref());
            memory::look(ctx, Heard::code(at, &s.entries(), model));
        }
        // A message that came in while the last answer was written starts the next request, and
        // so does a command that ended meanwhile.
        if end != End::Done || !(run.has_queue() || run::is_called(ctx, at)) {
            return;
        }
    }
}

impl Session<'_> {
    /// Hands over the know-how that fits the request, each piece once in a session. The first is
    /// `true` for work worth more thought: something new, or a long request. The second when a
    /// site is to be rebuilt after its original.
    fn equip(&self, request: i64) -> (bool, bool) {
        let entries = self.entries();
        let users = || entries.iter().filter(|e| e.kind == Kind::User);
        let asked = users().find(|e| e.id == request);
        // "Continue" goes on with what was asked for before it.
        let goes_on = |e: &&Entry| e.content.trim() == text::CONTINUE_PROMPT;
        let asked = match asked.filter(goes_on) {
            Some(on) => users().rfind(|e| e.id < on.id && !goes_on(e)),
            None => asked,
        };
        let Some(asked) = asked else {
            return (false, false);
        };
        let words = asked.content.as_str();
        let runs = crate::agent::shell::possible();
        let given = skills::handed(self.ctx, words, &entries, runs);
        if let Some((body, steps)) = &given {
            self.add(Kind::Result, body, steps);
        }
        let long = words.len() > self.ctx.cfg.thinking.long_request;
        // What was handed over for this very request counts, also when the work starts again.
        let before = entries
            .iter()
            .any(|e| e.id > asked.id && skills::is_handed(e));
        let large = given.is_some() || before || long;
        let large = large || skills::is_work(words) || skills::is_repair(words);
        (large, skills::is_copy(words))
    }
}
