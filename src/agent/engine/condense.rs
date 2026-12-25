//! Folding older history into a summary, so long work keeps fitting in the model's window.

use super::Session;
use crate::agent::context::{self, prompt, window_for};
use crate::agent::protocol;
use crate::config::code_strings as text;
use crate::domain::MessageKind;
use crate::services::metrics::estimate_tokens;
use crate::state::stream::Route;
use crate::storage::repos::code::{self, Kind};

impl Session<'_> {
    /// Condenses because the person asked for it.
    pub async fn compact_now(&self) {
        let Some(project) = self.project() else {
            return;
        };
        let picked = self.ctx.project_model(project.profile_id.as_ref());
        let routes = self.ctx.routes(picked.as_deref());
        let Some(first) = routes.first() else {
            return self.add(Kind::Note, text::NO_MODEL, "");
        };
        let window = window_for(self.ctx, &first.profile);
        match self.compact(routes, window, 0).await {
            Ok(true) => {}
            Ok(false) if self.run.is_stopped() => {}
            Ok(false) => self.add(Kind::Note, text::NOTHING_TO_CONDENSE, ""),
            Err(e) => self.add(Kind::Note, &e, ""),
        }
    }

    /// Folds older history into a summary; `keep` is the window whose share stays in full.
    /// `false` when there was nothing to fold.
    pub async fn compact(
        &self,
        routes: Vec<Route>,
        window: u32,
        keep: u32,
    ) -> Result<bool, String> {
        let c = self.ctx;
        let cpt = c.cfg.estimator.chars_per_token;
        let entries = code::entries(&c.db, &c.owner_id, self.at).map_err(|e| e.to_string())?;
        let Some(upto) = context::compact_upto(&entries, keep, cpt) else {
            return Ok(false);
        };
        let from = context::tokens(&entries, cpt);
        let older: Vec<_> = entries
            .into_iter()
            .filter(|e| e.id <= upto || e.kind == Kind::Summary)
            .collect();
        let mut path = context::messages(&older, window, cpt);
        match path.last_mut() {
            Some(m) if m.kind == MessageKind::User => {
                m.content.push_str("\n\n");
                m.content.push_str(prompt::COMPACT);
            }
            _ => {
                let mut ask = path.first().cloned().ok_or("empty history")?;
                ask.kind = MessageKind::User;
                ask.content = prompt::COMPACT.to_string();
                path.push(ask);
            }
        }
        self.run.update(|l| l.condensing = true);
        let own = self.project().and_then(|p| p.profile_id);
        let picked = c.project_model(own.as_ref());
        let how = (true, picked.as_deref());
        let answer = self.ask(routes, &path, prompt::COMPACT, how).await;
        self.run.update(|l| {
            l.condensing = false;
            l.text.clear();
            l.thought.clear();
        });
        match answer {
            None => Ok(false),
            Some(Err(f)) => Err(f.error.to_string()),
            Some(Ok(out)) => {
                self.record_usage(&out);
                let summary = protocol::parse(&out.result.text).prose;
                if summary.is_empty() {
                    return Err(text::EMPTY_REPLY.into());
                }
                code::compact(&c.db, &c.owner_id, self.at, upto).map_err(|e| e.to_string())?;
                let mut kept = self.entries();
                kept.retain(|e| e.kind != Kind::Summary);
                let to = context::tokens(&kept, cpt) + u64::from(estimate_tokens(&summary, cpt));
                let meta = serde_json::json!({"auto": keep > 0, "from": from, "to": to});
                self.add(Kind::Summary, &summary, &meta.to_string());
                Ok(true)
            }
        }
    }
}
