//! Trying the finished pages before the work counts as done: the screen opens each one unseen,
//! presses its buttons, and what goes wrong goes back to the model.

use serde_json::json;

use super::super::report::End;
use super::super::{Session, Step, Turn};
use super::proof;
use crate::agent::pages;
use crate::agent::workspace::Workspace;
use crate::storage::repos::code::{self, Kind};

/// Pages tried after one round of changes.
const PAGES: usize = 6;
/// Times the pages are tried for one request: once, and after each repair.
const ROUNDS: usize = 8;
/// Begins the result with what trying the pages showed.
const TRIED: &str = "Check of the running pages:";
/// Faults of one page passed on.
const FAULTS: usize = 8;

/// What trying the pages showed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tested {
    pub pages: usize,
    pub pressed: u32,
    pub faults: usize,
}

impl Session<'_> {
    /// Checks the finished pages once; missing files go back to the model.
    pub(in crate::agent::engine) async fn look_over(
        &self,
        turn: &mut Turn,
        ws: &Workspace,
        planned: bool,
    ) -> Step {
        if planned {
            return Step::End(End::Planned);
        }
        if let Some(step) = self.next_parts(ws, turn) {
            return step;
        }
        let c = self.ctx;
        let changed: Vec<String> = code::before(&c.db, &c.owner_id, self.at, turn.id)
            .unwrap_or_default()
            .into_iter()
            .map(|(path, _)| path)
            .filter(|p| ws.has_file(p))
            .collect();
        if let Some(step) = self.last_checks(ws, turn, &changed).await {
            return step;
        }
        if self.run.is_stopped() {
            return Step::End(End::Stopped);
        }
        if turn.unproved && !turn.reminded && crate::agent::shell::possible() {
            turn.reminded = true;
            self.add(Kind::Result, proof::BUILD_IT, "[]");
            return Step::Next;
        }
        if !turn.checked {
            turn.checked = true;
            let missing = self.missing_files(ws, turn.id);
            if !missing.is_empty() {
                let list = missing.join("\n");
                self.add(
                    Kind::Result,
                    &format!(
                        "Check of the finished pages:\n{list}\nCreate the missing files or fix \
the links. End with your message about the whole work, not about this repair."
                    ),
                    &json!([{"op": "check", "ok": false, "path": "", "note": list}]).to_string(),
                );
                return Step::Next;
            }
        }
        match self.try_pages(ws, turn).await {
            Step::End(End::Done) => self.review(ws, turn).await,
            step => step,
        }
    }

    /// Tries the pages this request changed. Faults go back to the model, a few times at most.
    pub async fn try_pages(&self, ws: &Workspace, turn: &mut Turn) -> Step {
        let changed_now = self.run.snapshot().changed;
        if changed_now == turn.tried_at {
            return Step::End(End::Done);
        }
        turn.tested = None;
        let c = self.ctx;
        let changed: Vec<String> = code::before(&c.db, &c.owner_id, self.at, turn.id)
            .unwrap_or_default()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        let mut tested = Tested::default();
        let mut report = String::new();
        for page in pages::to_try(ws, &changed, PAGES) {
            let Some(v) = self.run.try_page(&page).await else {
                break; // Nobody has the project open, or it was stopped.
            };
            tested.pages += 1;
            tested.pressed += v.pressed;
            tested.faults += v.faults.len();
            if !v.faults.is_empty() {
                report.push_str(&format!("\n{page}:"));
                for f in v.faults.iter().take(FAULTS) {
                    report.push_str(&format!("\n- {f}"));
                }
            }
        }
        if self.run.is_stopped() {
            return Step::End(End::Stopped);
        }
        if tested.pages == 0 {
            return Step::End(End::Done);
        }
        turn.tried_at = changed_now;
        turn.rounds += 1;
        let (faults, again) = (tested.faults, turn.rounds < ROUNDS);
        turn.tested = Some(tested);
        let lines = report.lines().filter_map(|l| l.strip_prefix("- "));
        turn.looks.tried = lines.map(str::to_string).collect();
        turn.mending = faults > 0 && again;
        if faults == 0 || !again {
            return Step::End(End::Done);
        }
        let told = format!(
            "{TRIED} the app opened them at phone and desktop width and pressed \
their buttons. It found:{report}\nFind the cause of each and fix it: read only the lines you need, change them, \
all in one message. The app tries the pages again by itself. Leave what is not a real fault. End with one to three \
sentences for the person about what they have now: they never saw these faults."
        );
        let note = match faults {
            1 => "tested the page: 1 problem to fix".to_string(),
            n => format!("tested the page: {n} problems to fix"),
        };
        let meta = json!([{"op": "check", "ok": false, "path": "", "note": note,
            "why": report.trim()}]);
        self.add(Kind::Result, &told, &meta.to_string());
        Step::Next
    }
}
