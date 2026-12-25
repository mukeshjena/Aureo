//! A helper: the same model with a fresh memory, working on one task. Only its answer goes back,
//! so long searches do not fill the conversation.

use super::super::Session;
use super::{capped, Done};
use crate::agent::context::thrift::result_cap;
use crate::agent::context::{helpers, message, prompt, window_for};
use crate::agent::eye::marks;
use crate::agent::protocol::{self, Action};
use crate::agent::workspace::Workspace;
use crate::config::code_strings as text;
use crate::domain::{Message, MessageKind};
use crate::failover::chain::Triggers;
use crate::providers::errors::error_text;
use crate::services::metrics::estimate_tokens;
use crate::state::stream::run_with_failover;
use crate::storage::repos::code::Project;

/// Model turns a helper has.
const STEPS: usize = 80;
/// Share of the window at which older results are shortened.
const FULL_PCT: u64 = 60;
/// Helpers that work at the same time.
const TOGETHER: usize = 3;
/// Results kept in full then.
const RECENT: usize = 4;

/// Leaves the older results out when the memory gets full.
fn make_room(talk: &mut [Message], window: u32, chars_per_token: f64) {
    let size = |m: &Message| u64::from(estimate_tokens(&m.content, chars_per_token));
    if talk.iter().map(size).sum::<u64>() * 100 < u64::from(window) * FULL_PCT {
        return;
    }
    let end = talk.len().saturating_sub(RECENT);
    for m in talk[..end].iter_mut().skip(1) {
        if m.kind == MessageKind::User && m.content.len() > 400 {
            m.content = "(an older result, left out to save room)".into();
        }
    }
}

impl Session<'_> {
    /// Works on `task` until it is answered. `what` is the helper's kind, its label and the task.
    pub(super) async fn helper(
        &self,
        ws: &Workspace,
        project: &Project,
        what: (&str, &str, &str),
        cap: usize,
        turn: i64,
    ) -> Result<String, String> {
        let (kind, about, task) = what;
        let who = helpers::pick(ws, kind);
        let reads_only = who.reads_only || project.plan;
        let cpt = self.ctx.cfg.estimator.chars_per_token;
        let picked = self.ctx.work_model(project.profile_id.as_ref());
        let mut talk = vec![message(MessageKind::User, task.to_string())];
        for step in 1..=STEPS {
            if self.run.is_stopped() {
                return Err("The person stopped it.".into());
            }
            let routes = self.ctx.coding_routes(picked.as_deref(), false);
            let first = routes.first().ok_or(text::NO_MODEL)?;
            let window = window_for(self.ctx, &first.profile);
            let system = prompt::for_helper(self.ctx, project, ws, &who, reads_only);
            make_room(&mut talk, window, cpt);
            let status = format!("{} {about} \u{b7} {step}", text::HELPER);
            self.run.update(|l| l.status.clone_from(&status));
            let triggers = Triggers::default();
            let mut shown = talk.clone();
            if let Ok(dir) = self.ctx.platform.data_dir() {
                marks::show(&mut shown, &dir, window);
            }
            let asked =
                run_with_failover(self.ctx, routes, &shown, Some(&system), triggers, |_| {});
            let out = tokio::select! {
                r = asked => r.map_err(|f| error_text(&f.error))?,
                () = self.run.stop_requested() => return Err("The person stopped it.".into()),
            };
            self.record_usage(&out);
            let reply = out.result.text;
            let parsed = protocol::parse(&reply);
            if parsed.actions.is_empty() && parsed.errors.is_empty() {
                if parsed.prose.is_empty() {
                    return Err("The helper gave no answer.".into());
                }
                return Ok(parsed.prose);
            }
            let mut told = String::from("Tool results:");
            for action in &parsed.actions {
                if self.run.is_stopped() {
                    break;
                }
                let d =
                    self.allowed_step(ws, action, reads_only, cap.min(result_cap(window)), turn);
                let d = d.await;
                told.push_str(&format!("\n\n## {}\n{}", d.note, d.output));
            }
            for e in &parsed.errors {
                told.push_str(&format!("\n\nProblem: {e}"));
            }
            if step + 3 >= STEPS {
                told.push_str("\n\nYour steps are nearly used up: finish now and answer.");
            }
            talk.push(message(MessageKind::Assistant, reply));
            talk.push(message(MessageKind::User, capped(told, cap)));
        }
        Err("The helper needed too many steps.".into())
    }

    /// How many of the next actions are helpers that can work at the same time: none of them may
    /// have to ask the person.
    pub fn side_by_side(&self, ws: &Workspace, next: &[Action]) -> usize {
        let free = self.project().is_some_and(|p| p.auto || p.plan);
        let quiet = |a: &&Action| match a {
            Action::Agent { kind, .. } => free || helpers::pick(ws, kind).reads_only,
            _ => false,
        };
        next.iter().take(TOGETHER).take_while(quiet).count()
    }

    async fn allowed_step(
        &self,
        ws: &Workspace,
        action: &Action,
        reads_only: bool,
        cap: usize,
        turn: i64,
    ) -> Done {
        let why = match action {
            Action::Agent { .. } => "A helper cannot ask another helper.",
            Action::Ask(_) => "A helper cannot ask the person. Decide, and say what you assumed.",
            a if reads_only && a.needs_a_yes() => "This helper only reads.",
            // A helper is itself a step of the work, so the call goes around in a circle.
            _ => return Box::pin(self.perform(ws, action, cap, turn)).await,
        };
        let note = format!("not done: {} {}", action.op(), action.target());
        Done::new(action, false, note, why.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_results_make_room() {
        let user = |n: usize| message(MessageKind::User, "x".repeat(n));
        let mut talk = vec![
            user(500),
            user(4000),
            user(4000),
            user(10),
            user(10),
            user(10),
            user(10),
        ];
        make_room(&mut talk, 1_000_000, 4.0);
        assert_eq!(talk[1].content.len(), 4000);
        make_room(&mut talk, 1000, 4.0);
        assert!(talk[0].content.len() == 500 && talk[1].content.starts_with("(an older"));
    }
}
