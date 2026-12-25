//! The app's own models, with the same failover as chats.

use std::sync::Arc;

use super::{Model, News, Request, Stop};
use crate::agent::context::message;
use crate::config::pilot_strings as text;
use crate::domain::MessageKind;
use crate::failover::{chain::Triggers, crew};
use crate::pilot::live::picked;
use crate::providers::errors::error_text;
use crate::services::metrics::estimate_tokens;
use crate::services::profile_cfg;
use crate::state::stream::{run_with_failover, Outcome, Partial, Pause, Route};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::{profiles, usage};

/// Seconds to connect, for the first word (a tenth of it on the first try) and between words,
/// for a company's service. Someone who asked their phone for something will not wait longer.
const HURRY: (u64, u64, u64) = (8, 80, 20);
/// Seconds to wait for a model that had too many requests when there is another one.
const LONGEST_WAIT: u64 = 3;

pub struct Real {
    ctx: Ctx,
}

impl Real {
    pub fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }

    fn routes(&self) -> Vec<Route> {
        let c = &self.ctx;
        c.routes(picked(c).as_deref())
    }

    fn record_usage(&self, out: &Outcome) {
        let c = &self.ctx;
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
    }
}

impl Model for Real {
    fn name(&self) -> String {
        self.routes()
            .first()
            .map(|r| r.profile.id.clone())
            .unwrap_or_default()
    }

    fn reply(
        &self,
        request: &Request,
        stop: &Stop,
        on_news: &mut dyn FnMut(News),
    ) -> Result<String, String> {
        let mut routes = self.routes();
        if routes.is_empty() {
            return Err(text::NO_MODEL.to_string());
        }
        // Someone is waiting with the phone in their hand, so long thinking is switched off.
        for r in &mut routes {
            self.ctx.quick(&mut r.profile);
        }
        let mut ctx = self.ctx.clone();
        let hosted = |r: &Route| {
            let preset = ctx.presets.get(&r.profile.preset_id);
            preset.is_some_and(|p| p.hosted)
        };
        if routes.first().is_some_and(hosted) {
            let t = &mut Arc::make_mut(&mut ctx.cfg).timeouts;
            (t.connect_secs, t.first_token_secs, t.stream_idle_secs) = HURRY;
        }
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let path = [message(MessageKind::User, request.user.clone())];
        // Lines already written were carried out, so a broken reply is not continued.
        let triggers = Triggers {
            resume: false,
            longest_wait: LONGEST_WAIT,
            ..Triggers::default()
        };
        let own = picked(&ctx);
        let done = runtime.block_on(async {
            let turn = run_with_failover(
                &ctx,
                routes,
                &path,
                Some(&request.system),
                triggers,
                |p: Partial| {
                    crew::answers(&[crew::PILOT], own.as_deref(), &p.by);
                    on_news(match p.pause {
                        Pause::None => News::Text(p.text),
                        Pause::Silent | Pause::Retrying => News::Waiting(text::MODEL_SLOW),
                        Pause::Limited | Pause::AllBusy => News::Waiting(text::MODEL_FULL),
                    });
                },
            );
            tokio::select! {
                r = turn => Some(r),
                () = stop.wait() => None,
            }
        });
        match done {
            None => Err(text::STOPPED.to_string()),
            Some(Ok(out)) => {
                self.record_usage(&out);
                Ok(out.result.text)
            }
            Some(Err(f)) => {
                let why = error_text(&f.error);
                Err(match f.profile {
                    Some(p) => format!("{}: {why}", p.name),
                    None => why,
                })
            }
        }
    }
}
