//! The loop: ask the model, do the file work it asked for, hand back the results, repeat.

mod act;
pub mod after;
pub mod allowed;
mod condense;
mod part;
mod report;
mod whole;
pub mod wipe;

use std::path::PathBuf;
use std::time::Instant;

use futures_util::future::join_all;
use serde_json::json;

use super::context::thrift::result_cap;
use super::context::{self, prompt, window_for};
use super::dialect;
use super::jobs;
use super::protocol::{self, Action};
use super::run::{stamp, Run};
use super::workspace::Workspace;
use crate::agent::eye::marks;
use crate::agent::eye::review::verdict::verdict;
use crate::config::code_strings as text;
use crate::domain::Message;
use crate::failover::{chain::Triggers, crew, notice::switch_text, stand_in::StandIn};
use crate::made;
use crate::memory;
use crate::providers::errors::ErrorClass;
use crate::services::metrics::estimate_tokens;
use crate::services::profile_cfg;
use crate::state::stream::{run_with_failover, stopped_by_length, Failure, Outcome, Pause, Route};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{self, Kind, Place, Project};
use crate::storage::repos::memory::{Origin, Tally};
use crate::storage::repos::{profiles, usage};
use act::Done;
use after::{eyes::Looks, proof, trial};
use report::End;
pub use whole::run;

/// Model turns for one request before it pauses for the person.
const MAX_STEPS: usize = 250;
/// Files listed in the system prompt.
const TREE_FILES: usize = 200;
/// Broken-off replies in a row that are carried on before giving up.
const MAX_CUTS: usize = 3;
/// Replies in a row without anything usable before giving up.
const MAX_BLANKS: usize = 2;
/// What the model is told about such a reply.
const UNUSABLE: &str = "Your last message had no usable tag and no text. To act, write one of the \
<aureo:...> tags exactly as described. If everything is finished, say in plain words what you did.";
/// What it is told when it stops after saying what it is going to do.
const DO_IT: &str =
    "You said what comes next, but did nothing. Do it now with the <aureo:...> tags. If \
everything is finished, say in plain words what you did.";
/// What it is told when it looks at the same job again and again.
const LOOKED_AGAIN: &str = "\n\nDo not keep looking: you are told when the job ends. Do other \
work, wait for it with wait=\"300\", or end your reply.";
/// Characters of the model's thoughts kept with a reply.
const THOUGHT_KEPT: usize = 4000;

struct Session<'a> {
    ctx: &'a Ctx,
    run: &'a Run,
    /// The conversation it works for, which need not be the one on screen.
    at: &'a Place,
}

/// What a request remembers from step to step.
#[derive(Default)]
struct Turn {
    /// Entry of the request being worked on.
    id: i64,
    previous: Vec<Action>,
    /// Something new or much is asked for.
    large: bool,
    /// A site is rebuilt after its original, and how far that is.
    copy: bool,
    parts: after::parts::Parts,
    /// The newest plan of this request.
    plan: Vec<protocol::Step>,
    repeats: usize,
    cuts: usize,
    overflowed: bool,
    condense: bool,
    /// Code that has to be compiled was changed and not built or tested since.
    unproved: bool,
    /// It was told so once.
    reminded: bool,
    /// The compiler is missing here or too slow to ask after each change.
    no_types: bool,
    /// Times the whole project was checked at the end, and the changes made by then.
    checks: usize,
    checked_at: usize,
    /// The finished pages were already looked over for missing files.
    checked: bool,
    /// Replies in a row that held nothing usable.
    blanks: usize,
    /// Replies that only said what comes next.
    announced: usize,
    /// After a switch: the picked model, and the one that answers instead.
    stand_in: Option<StandIn>,
    /// Changes made when the pages were last tried, how often that was, and what it showed.
    tried_at: usize,
    rounds: usize,
    tested: Option<trial::Tested>,
    /// Faults of the pages are being repaired.
    mending: bool,
    /// The looks at the finished work.
    looks: Looks,
    /// The person knows when another model stands in for the picked one.
    told: bool,
    /// What was remembered or forgotten because the person asked for it, for the model.
    kept: String,
    kept_tally: Tally,
    /// Files the model handed over, and what the folder held before the request.
    files: Vec<String>,
    seen: Option<(PathBuf, made::Seen)>,
    /// The files that were there when the request began, as the model is told.
    inside: String,
    /// Pictures that were looked for already.
    sought: Vec<String>,
    /// Tokens sent, the part of them the service still knew, and tokens written.
    spent: [u64; 3],
    /// Some of it is a guess.
    guessed: bool,
}

/// How a step ended.
enum Step {
    Next,
    End(End),
}

impl Session<'_> {
    fn project(&self) -> Option<Project> {
        code::get(&self.ctx.db, &self.ctx.owner_id, &self.at.project)
    }

    fn entries(&self) -> Vec<code::Entry> {
        code::entries(&self.ctx.db, &self.ctx.owner_id, self.at).unwrap_or_default()
    }

    fn add(&self, kind: Kind, content: &str, meta: &str) {
        let c = self.ctx;
        let _ = code::append(&c.db, &c.owner_id, self.at, kind, content, meta, now_secs());
        self.run.update(|l| l.history = stamp());
    }

    /// Ends the request with a line for the person.
    fn fail(&self, content: &str) -> Step {
        self.add(Kind::Note, content, "");
        Step::End(End::Failed)
    }

    /// Moves messages sent while the agent worked into the history.
    fn take_in(&self, turn: &mut Turn) {
        for message in self.run.take_queue() {
            self.add(Kind::User, &message, "");
            self.heed(turn, &message);
        }
    }

    /// "Remember that ..." works at once here too.
    fn heed(&self, turn: &mut Turn, message: &str) {
        let place = memory::place_of(self.at);
        if let Some(done) = memory::at_once(self.ctx, &place, message, Origin::Code) {
            turn.kept.push_str(&format!("\n\n{}", done.tell));
            turn.kept_tally.added += done.tally.added;
            turn.kept_tally.removed += done.tally.removed;
        }
    }

    /// One model turn; `None` when the person stopped it (the partial reply is kept).
    async fn ask(
        &self,
        routes: Vec<Route>,
        path: &[Message],
        system: &str,
        (large, picked): (bool, Option<&str>),
    ) -> Option<Result<Outcome, Box<Failure>>> {
        // A reply that breaks off is carried on by the loop, which first does the finished part.
        let triggers = Triggers {
            resume: false,
            thoughts: true,
            large,
            ..Triggers::default().patient()
        };
        let turn = run_with_failover(self.ctx, routes, path, Some(system), triggers, |p| {
            crew::answers(&[&self.at.key()], picked, &p.by);
            self.run.update(|l| {
                l.status = match protocol::writing(&p.text) {
                    _ if p.pause == Pause::Retrying => text::RECONNECTING.to_string(),
                    _ if p.pause == Pause::Limited => text::LIMITED.to_string(),
                    _ if p.pause == Pause::AllBusy => text::ALL_BUSY.to_string(),
                    _ if p.pause == Pause::Silent => text::STILL_WAITING.to_string(),
                    Some(("run", file)) => act::doing("write", &file),
                    Some((op, file)) => act::doing(op, &file),
                    None if p.text.is_empty() => text::THINKING.to_string(),
                    None => text::ANSWERING.to_string(),
                };
                l.text = dialect::stray::so_far(&dialect::native(&p.text)).into_owned();
                l.thought = p.reasoning;
            });
        });
        tokio::select! {
            r = turn => Some(r),
            () = self.run.stop_requested() => None,
        }
    }

    /// Tokens sent and written; a guess when the service does not tell.
    fn record_usage(&self, out: &Outcome) -> (u32, u32) {
        let c = self.ctx;
        let cpt = c.cfg.estimator.chars_per_token;
        let (tin, tout) = out.result.usage.unwrap_or((
            out.result.prompt_tokens_est,
            estimate_tokens(&out.result.text, cpt),
        ));
        let (p, now) = (&out.profile, now_secs());
        let cost = profile_cfg::store::load(&c.db, &c.owner_id, &p.id).cost(tin, tout);
        let _ = usage::log(&c.db, &c.owner_id, &p.id, &p.name, now, tin, tout, cost);
        for id in &out.exhausted {
            let until = now + c.cfg.limits.exhausted_cooldown_secs;
            let _ = profiles::set_exhausted(&c.db, &c.owner_id, id, Some(until));
        }
        (tin, tout)
    }

    /// One round: ask, do, report.
    async fn step(&self, turn: &mut Turn) -> Step {
        let (ctx, run) = (self.ctx, self.run);
        let cpt = ctx.cfg.estimator.chars_per_token;
        // Read again every step: the model and the mode may be changed while it works.
        let Some(project) = self.project() else {
            return Step::End(End::Gone);
        };
        let ws = Workspace::open(&project.root);
        if turn.inside.is_empty() {
            turn.inside = match ws.files(TREE_FILES) {
                Ok(files) => prompt::inside(&files, TREE_FILES),
                Err(e) => return self.fail(&e),
            };
        }
        let (usual, picked) = ctx.models_for(project.profile_id.as_ref(), turn.large);
        // After a switch the working model goes first, until the person picks another.
        let stand_in = turn.stand_in.as_ref().filter(|s| s.stands(&picked));
        let first_choice = stand_in.map(|s| &s.id).or(picked.as_ref());
        let routes = ctx.coding_routes(first_choice.map(String::as_str), !turn.large);
        let Some(first) = routes.first() else {
            return self.fail(text::NO_MODEL);
        };
        if !turn.told {
            turn.told = true;
            if let Some(why) = ctx.passed_over(usual.as_deref(), &first.profile) {
                self.add(Kind::Note, &why, code::MODEL_NOTE);
            }
        }
        let window = window_for(ctx, &first.profile);
        let around = prompt::Surroundings::of(ctx, &self.at.project, &ws);
        let system = prompt::system(&project, &around);
        self.tell_jobs();
        let mut entries = self.entries();
        // What changes goes to where it belongs in time, so all before it stays as it was sent.
        let request = entries.iter().position(|e| e.id == turn.id && !e.compacted);
        let request = request.or_else(|| entries.iter().rposition(|e| !e.compacted));
        if let Some(e) = request.and_then(|i| entries.get_mut(i)) {
            e.content.push_str(&turn.inside);
            e.content.push_str(&turn.kept);
        }
        let history = context::tokens(&entries, cpt);
        let fixed = u64::from(estimate_tokens(&system, cpt));
        if turn.condense || context::needs_compact(history, fixed, window) {
            turn.condense = false;
            // When condensing fails the oldest messages are left out of the request instead.
            if let Ok(true) = self.compact(routes.clone(), window, window).await {
                return Step::Next;
            }
            if run.is_stopped() {
                return Step::End(End::Stopped);
            }
        }
        let mut path = context::messages(&entries, window, cpt);
        if let Ok(dir) = ctx.platform.data_dir() {
            marks::show(&mut path, &dir, window);
        }
        if let Some(last) = path.last_mut() {
            last.content.push_str(&jobs::told::running(self.at));
        }
        if path.is_empty() {
            return Step::End(End::Gone);
        }
        let model = first.profile.called().to_string();
        run.update(|l| {
            l.status = text::THINKING.to_string();
            l.step += 1;
        });
        let began = Instant::now();
        let broke_off;
        // A long session is condensed when it does not fit; a short one needs a larger model.
        let condenses = !turn.overflowed && history > u64::from(window) / 8;
        let picked = ctx.project_model(project.profile_id.as_ref());
        let how = (!condenses, picked.as_deref());
        let asked = self.ask(routes, &path, &system, how).await;
        let (reply, thought, used_by) = match asked {
            None => {
                let partial = run.snapshot().text;
                if !partial.trim().is_empty() {
                    self.add(Kind::Assistant, &partial, "");
                }
                return Step::End(End::Stopped);
            }
            Some(Ok(out)) => {
                let (sent, wrote) = self.record_usage(&out);
                turn.guessed |= out.result.usage.is_none();
                let known = out.result.cached.min(sent);
                for (sum, n) in turn.spent.iter_mut().zip([sent, known, wrote]) {
                    *sum += u64::from(n);
                }
                for sw in &out.switches {
                    let line = switch_text(sw.from.called(), sw.to.called(), sw.class);
                    let known = turn.stand_in.as_ref().is_some_and(|s| s.id == sw.to.id);
                    if !known {
                        self.add(Kind::Note, &line, code::MODEL_NOTE);
                    }
                    turn.stand_in = Some(StandIn::new(picked.clone(), sw));
                }
                broke_off = stopped_by_length(out.result.finish.as_deref());
                if !broke_off {
                    turn.cuts = 0;
                }
                (out.result.text, out.result.reasoning, out.profile.model_id)
            }
            Some(Err(f)) => {
                if f.error.class() == ErrorClass::TooLarge && condenses {
                    turn.overflowed = true;
                    turn.condense = true;
                    return Step::Next;
                }
                let partial = f.partial.text.trim().to_string();
                let carry_on = f.error.transient() && turn.cuts < MAX_CUTS && !partial.is_empty();
                let name = f.profile.map_or(model, |p| p.name);
                if !carry_on {
                    if !partial.is_empty() {
                        self.add(Kind::Assistant, &f.partial.text, "");
                    }
                    let why = crate::providers::errors::error_text(&f.error);
                    return self.fail(&format!("{name}: {why}"));
                }
                broke_off = true;
                (f.partial.text, f.partial.reasoning, name)
            }
        };
        if broke_off {
            turn.cuts += 1;
        }
        if reply.trim().is_empty() {
            return self.fail(text::EMPTY_REPLY);
        }
        let kept: String = thought.trim().chars().take(THOUGHT_KEPT).collect();
        let used = (history + fixed) * 100 / u64::from(window.max(1));
        let meta = json!({"model": used_by, "used": used.min(100), "thought": kept,
            "secs": began.elapsed().as_secs()});
        run.update(|l| {
            l.text.clear();
            l.thought.clear();
        });
        let parsed = protocol::parse(&reply);
        if parsed.is_blank() {
            // Half a call in another format, or stray tags: nothing to do and nothing to say.
            turn.blanks += 1;
            if turn.blanks > MAX_BLANKS {
                return self.fail(text::EMPTY_REPLY);
            }
            self.add(Kind::Assistant, &reply, &meta.to_string());
            self.add(Kind::Result, UNUSABLE, "[]");
            return Step::Next;
        }
        turn.blanks = 0;
        turn.files.extend(parsed.files.iter().cloned());
        if !parsed.plan.is_empty() {
            turn.plan.clone_from(&parsed.plan);
        }
        self.add(Kind::Assistant, &dialect::native(&reply), &meta.to_string());
        if parsed.actions.is_empty() && parsed.cut.is_none() && parsed.errors.is_empty() {
            if broke_off && turn.cuts <= MAX_CUTS {
                self.add(Kind::Result, "Your reply was cut off. Continue it.", "[]");
                return Step::Next;
            }
            let only_says = !project.plan && parsed.next.is_empty();
            let fresh = turn.large && turn.previous.is_empty();
            let waits = protocol::announces(&parsed.prose, fresh);
            if only_says && turn.announced < MAX_BLANKS && waits {
                turn.announced += 1;
                self.add(Kind::Result, DO_IT, "[]");
                return Step::Next;
            }
            return self.look_over(turn, &ws, project.plan).await;
        }
        let next = self.act(turn, &ws, &parsed, result_cap(window)).await;
        // A repair is tried at once; only what is still wrong needs another round.
        let changed = run.snapshot().changed != turn.tried_at;
        if turn.mending && changed && matches!(next, Step::Next) {
            return match self.try_pages(&ws, turn).await {
                Step::End(End::Done) if turn.tested.is_none() => Step::Next,
                Step::End(End::Done) => self.review(&ws, turn).await,
                step => step,
            };
        }
        next
    }

    /// Does everything one reply asked for and stores the results for the next round.
    async fn act(
        &self,
        turn: &mut Turn,
        ws: &Workspace,
        parsed: &protocol::Parsed,
        cap: usize,
    ) -> Step {
        let again = parsed.actions == turn.previous && !turn.previous.is_empty();
        // Looking at a job twice is no mistake: there may be more each time.
        let looks = parsed
            .actions
            .iter()
            .all(|a| matches!(a, Action::Job { .. }));
        turn.repeats = if again && !looks { turn.repeats + 1 } else { 0 };
        if turn.repeats >= 2 {
            return self.fail(text::REPEATING);
        }
        turn.previous.clone_from(&parsed.actions);
        let mut done: Vec<Done> = Vec::new();
        while let Some(action) = parsed.actions.get(done.len()) {
            if self.run.is_stopped() {
                break;
            }
            let side = self.side_by_side(ws, &parsed.actions[done.len()..]);
            if side > 1 && !done.iter().any(|d| d.rejected) {
                let team = &parsed.actions[done.len()..done.len() + side];
                let all = team.iter().map(|a| self.perform(ws, a, cap, turn.id));
                done.extend(join_all(all).await);
                continue;
            }
            let refused = done.iter().any(|d| d.rejected);
            // A change written in the same reply as a question was written without its answer.
            let before = &parsed.actions[..done.len()];
            let asked = before.iter().any(|a| matches!(a, Action::Ask(_)));
            done.push(if asked && action.needs_a_yes() {
                Done::too_early(action)
            } else if refused && action.needs_a_yes() {
                Done::skipped(action)
            } else {
                self.perform(ws, action, cap, turn.id).await
            });
        }
        if let Some(cut) = parsed.cut.as_ref().filter(|_| !self.run.is_stopped()) {
            done.push(self.perform_cut(ws, cut, cap, turn.id).await);
        }
        let said = done.iter().rev();
        if let Some(lacks) = said.filter_map(|d| verdict(&d.output)).next() {
            turn.looks.lacks = lacks;
        }
        if let Some(o) = done.iter_mut().rev().find_map(|d| d.original.take()) {
            turn.looks.original.get_or_insert(o);
        }
        let changed: Vec<String> = done.iter().flat_map(Done::changed).collect();
        let mut both = parsed.actions.iter().zip(&done);
        if both.any(|(a, d)| d.ok && a.op() == "run" && proof::proves(a.target())) {
            turn.unproved = false;
        } else if changed.iter().any(|p| proof::is_compiled(p)) {
            turn.unproved = true;
        }
        let mut slips = None;
        if let Some(project) = self.project().filter(|_| !changed.is_empty()) {
            done.extend(self.supply(ws, turn, &changed).await);
            slips = self.quick(ws, &project, &changed).await;
            if slips.is_none() {
                slips = self.step_after(ws).await;
            }
            // Much that is new does not fit together yet; that is checked at the end.
            if slips.is_none() && !turn.large {
                slips = self.types(ws, turn, &changed, false).await;
            }
        }
        let mut body = String::from("Tool results:");
        for d in &done {
            body.push_str(&format!("\n\n## {}\n{}", d.note, d.output));
        }
        for e in &parsed.errors {
            body.push_str(&format!("\n\nProblem: {e}"));
        }
        if let Some(found) = slips {
            body.push_str(&format!(
                "\n\nThe app read the changed code and found:\n{found}\nFix these first."
            ));
        }
        if again && looks {
            body.push_str(LOOKED_AGAIN);
        } else if again {
            body.push_str("\n\nYou asked for exactly this before. Do something else or finish.");
        }
        if let Some(words) = protocol::reminder(&turn.plan) {
            body.push_str(&format!("\n\n{words}"));
        }
        let notes: Vec<_> = done.iter().map(Done::meta).collect();
        let notes = serde_json::Value::Array(notes).to_string();
        self.add(Kind::Result, body.trim_end(), &notes);
        Step::Next
    }
}
