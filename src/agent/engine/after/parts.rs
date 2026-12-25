//! A site that is rebuilt is built part by part until all of the original is there: the app
//! holds the code against what was measured and hands over the next missing parts.

use serde_json::json;

use super::super::{Session, Step, Turn};
use crate::agent::eye::review::spec;
use crate::agent::workspace::Workspace;
use crate::config::code_strings as text;
use crate::storage::repos::code::Kind;

/// Rounds of building, and those in a row that may bring nothing.
const ROUNDS: usize = 18;
const IDLE: usize = 2;
/// Parts named on the screen.
const NAMED: usize = 12;

const MEASURE: &str = "You rebuilt a site without measuring it, so it cannot be right. Do step 2 of \
the skill now: remove your index.html, site.css and site.js, and run `python3 -m aureosite ADDRESS original` \
with the address of the original. It writes all three complete, with every part of the page. Go on from them.";

/// How the building goes.
#[derive(Default)]
pub struct Parts {
    rounds: usize,
    idle: usize,
    /// Missing the last time.
    left: Option<usize>,
    nudged: bool,
}

impl Session<'_> {
    /// The next missing parts for the model; `None` when all are there, when it gets no further, or
    /// when it built nothing at all, which it had a reason for.
    pub(in crate::agent::engine) fn next_parts(
        &self,
        ws: &Workspace,
        turn: &mut Turn,
    ) -> Option<Step> {
        if !turn.copy || !spec::is_begun(ws) {
            return None;
        }
        let Some((gaps, all)) = spec::gaps(ws) else {
            let first = !turn.parts.nudged && crate::agent::shell::possible();
            turn.parts.nudged = true;
            return first.then(|| {
                self.add(Kind::Result, MEASURE, "[]");
                Step::Next
            });
        };
        let p = &mut turn.parts;
        let further = p.left.is_none_or(|before| gaps.len() < before);
        p.idle = if further { 0 } else { p.idle + 1 };
        p.left = Some(gaps.len());
        p.rounds += 1;
        if gaps.is_empty() || p.idle > IDLE || p.rounds > ROUNDS {
            return None;
        }
        let names: Vec<&str> = gaps
            .iter()
            .take(NAMED)
            .map(|g| g.part.name.as_str())
            .collect();
        let note = format!("{} / {all} {}", all - gaps.len(), text::PARTS_BUILT);
        let meta = json!([{"op": "check", "ok": false, "path": "", "note": note,
            "why": names.join("\n")}]);
        self.add(Kind::Result, &spec::ask(&gaps, all), &meta.to_string());
        Some(Step::Next)
    }
}
