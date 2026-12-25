//! Resolves profiles and keys into ordered failover routes.

use std::collections::HashSet;

use super::stream::Route;
use super::{now_secs, Ctx};
use crate::config::strings;
use crate::domain::Profile;
use crate::failover::chain::attempt_order;
use crate::failover::crew;
use crate::failover::notice::told;
use crate::pilot::KEY_MODEL;
use crate::providers::effort::{self, catalog, Efforts};
use crate::services::profile_cfg;
use crate::storage::repos::{profiles, settings, usage};

/// The model picked last in a chat.
pub const KEY_LAST_PROFILE: &str = "ui.last_profile";
/// The model picked last in Code. Chats, Code and Pilot each keep to their own.
pub const KEY_CODE_MODEL: &str = "code.model";
const KEY_OWN_MODELS: &str = "seed.own_models.v1";

impl Ctx {
    /// Code and Pilot used to follow the chats. Once, they take over the model used until now;
    /// from then on a pick in one place changes nothing in the others.
    pub fn ensure_own_models(&self) {
        let (db, owner) = (&self.db, &self.owner_id);
        if settings::get_bool(db, owner, KEY_OWN_MODELS, false) {
            return;
        }
        let kept = |key: &str| {
            let value = settings::get(db, owner, key).ok().flatten();
            value.filter(|id| !id.is_empty())
        };
        if let Some(last) = kept(KEY_LAST_PROFILE) {
            for key in [KEY_CODE_MODEL, KEY_MODEL] {
                if kept(key).is_none() {
                    let _ = settings::set(db, owner, key, &last);
                }
            }
        }
        let _ = settings::set_bool(db, owner, KEY_OWN_MODELS, true);
    }

    /// Key for a profile from secure storage.
    pub fn key_for(&self, p: &Profile) -> Option<String> {
        self.platform.secret_get(&p.secret_name).ok().flatten()
    }

    /// Profiles that have a key and are not exhausted, ordered for one request.
    pub fn routes(&self, selected: Option<&str>) -> Vec<Route> {
        self.routes_of(self.enabled(), selected)
    }

    fn enabled(&self) -> Vec<Profile> {
        let mut all = profiles::list(&self.db, &self.owner_id).unwrap_or_default();
        all.retain(|p| p.enabled);
        all
    }

    fn routes_of(&self, all: Vec<Profile>, selected: Option<&str>) -> Vec<Route> {
        let now = now_secs();
        let exhausted: HashSet<String> = all
            .iter()
            .filter(|p| self.used_up(p, now))
            .map(|p| p.id.clone())
            .collect();
        let chain: Vec<String> = all.iter().map(|p| p.id.clone()).collect();
        let first = selected
            .filter(|s| chain.iter().any(|c| c == s))
            .map(str::to_string)
            .or_else(|| chain.first().cloned())
            .unwrap_or_default();
        let mut order = attempt_order(&first, &chain, &exhausted);
        if order.is_empty() {
            // None is left: perhaps one of those that had no credit has some again.
            let capped = |p: &&Profile| self.cap_reached(&p.id, now);
            let capped = all.iter().filter(capped).map(|p| p.id.clone()).collect();
            order = attempt_order(&first, &chain, &capped);
        }
        order
            .into_iter()
            .filter_map(|id| all.iter().find(|p| p.id == id))
            .filter_map(|p| {
                self.key_for(p).map(|k| Route {
                    profile: p.clone(),
                    api_key: k,
                })
            })
            .collect()
    }

    /// The model a coding project uses: its own choice, else the one picked last in Code.
    pub fn project_model(&self, own: Option<&String>) -> Option<String> {
        own.cloned().or_else(|| {
            settings::get(&self.db, &self.owner_id, KEY_CODE_MODEL)
                .ok()
                .flatten()
        })
    }

    /// The model for large work in a project: the one picked for it, else a strong one.
    pub fn work_model(&self, own: Option<&String>) -> Option<String> {
        match own {
            Some(own) => Some(own.clone()),
            None => self.stronger(self.project_model(None)),
        }
    }

    /// The model a project uses, and the one that does this work.
    pub fn models_for(
        &self,
        own: Option<&String>,
        large: bool,
    ) -> (Option<String>, Option<String>) {
        let usual = self.project_model(own);
        let picked = if large {
            self.work_model(own)
        } else {
            usual.clone()
        };
        (usual, picked)
    }

    /// The routes for a reply in a chat. `large` when something is to be made, and `usual` when
    /// its model was not picked just for this reply.
    pub fn chat_routes(&self, model: Option<String>, large: bool, usual: bool) -> Vec<Route> {
        if !large {
            return self.routes(model.as_deref());
        }
        let model = if usual { self.stronger(model) } else { model };
        self.coding_routes(model.as_deref(), false)
    }

    /// The best model at hand when `usual` is far behind it, else `usual`.
    pub fn stronger(&self, usual: Option<String>) -> Option<String> {
        let ready = self.routes(None);
        let all = self.enabled();
        let used = all.iter().find(|p| Some(&p.id) == usual.as_ref());
        catalog::current().with(|list| {
            let rate = |p: &Profile| list.skill(&p.model_id);
            let ready = ready.iter().filter(|r| !crew::rests(&r.profile.id));
            // Of equally good ones the first in the person's order.
            let best = ready.rev().map(|r| &r.profile).max_by_key(|p| rate(p));
            match (best, used) {
                (Some(b), Some(u)) if rate(b) <= rate(u) + FAR_BEHIND => usual.clone(),
                (Some(b), _) => Some(b.id.clone()),
                (None, _) => usual.clone(),
            }
        })
    }

    fn used_up(&self, p: &Profile, now: i64) -> bool {
        p.exhausted_until.is_some_and(|t| t > now) || self.cap_reached(&p.id, now)
    }

    /// Why the picked model does not answer itself, when another one takes its place.
    pub fn passed_over(&self, selected: Option<&str>, first: &Profile) -> Option<String> {
        let id = selected.filter(|s| *s != first.id)?;
        let picked = profiles::list(&self.db, &self.owner_id)
            .ok()?
            .into_iter()
            .find(|p| p.id == id && p.enabled)?;
        let why = if self.key_for(&picked).is_none() {
            strings::PICKED_NO_KEY
        } else if self.used_up(&picked, now_secs()) {
            strings::REASON_QUOTA
        } else {
            strings::STRONGER
        };
        Some(told(picked.called(), first.called(), why))
    }

    /// True when the profile's own token or spend cap for its period is used up.
    /// Checked before any request, so a capped profile is skipped like an exhausted one.
    pub fn cap_reached(&self, profile_id: &str, now: i64) -> bool {
        let cfg = profile_cfg::store::load(&self.db, &self.owner_id, profile_id);
        if cfg.cap.is_none() {
            return false;
        }
        let since = cfg.window_start(now);
        let tokens = usage::tokens_since(&self.db, &self.owner_id, profile_id, since).unwrap_or(0);
        let cost = usage::cost_since(&self.db, &self.owner_id, profile_id, since).unwrap_or(0.0);
        cfg.reached(tokens, cost)
    }

    /// The thinking levels this model takes.
    pub fn efforts(&self, profile: &Profile) -> Efforts {
        let Some(preset) = self.presets.get(&profile.preset_id) else {
            return Efforts::default();
        };
        let rules = &self.cfg.thinking;
        let saved = profile_cfg::store::load(&self.db, &self.owner_id, &profile.id);
        let told = saved.efforts.as_deref();
        let mut e = catalog::current()
            .with(|list| effort::efforts(rules, list, preset, &profile.model_id, told));
        if now_secs() < saved.refused_at + rules.refused_days * 86_400 {
            e.levels.retain(|l| !saved.refused.contains(l));
        }
        e
    }

    /// The level a request is sent with: the picked one as far as the model takes it, else one
    /// that suits the work. `None` leaves it to the service.
    pub fn effort(&self, profile: &Profile, small: bool) -> Option<String> {
        let e = self.efforts(profile);
        let picked = profile.effort.as_deref().and_then(|l| e.fit(l));
        let level = picked.or_else(|| e.auto(small)).map(str::to_string);
        // A server of the person's own is always told.
        let own = || self.presets.get(&profile.preset_id)?.default_effort.clone();
        level.or_else(|| own().filter(|l| e.levels.contains(l)))
    }

    /// Notes that the model did not take the level it was sent. `false` when none was sent.
    pub fn without_level(&self, profile: &Profile) -> bool {
        let Some(level) = self.effort(profile, false) else {
            return false;
        };
        let (db, owner) = (&self.db, &self.owner_id);
        let mut saved = profile_cfg::store::load(db, owner, &profile.id);
        if !saved.refused.contains(&level) {
            saved.refused.push(level);
        }
        saved.refused_at = now_secs();
        profile_cfg::store::save(db, owner, &profile.id, &saved).is_ok()
    }

    /// Sets the model's thinking to its lowest useful level, so the answer starts at once.
    /// `false` when nothing changed.
    pub fn quick(&self, profile: &mut Profile) -> bool {
        let e = self.efforts(profile);
        let own = self.presets.get(&profile.preset_id);
        let own = own.is_some_and(|p| p.default_effort.is_some());
        let least = if own {
            e.levels.first().map(String::as_str)
        } else {
            e.least()
        };
        match least {
            Some(l) if profile.effort.as_deref() != Some(l) => {
                profile.effort = Some(l.to_string());
                true
            }
            _ => false,
        }
    }

    /// The routes for coding. Where the person picked no level, small work is thought about
    /// less than a new page or app. For large work a weaker model steps in only after all that
    /// are about as good as the picked one, and one that is far too weak for it never does.
    pub fn coding_routes(&self, selected: Option<&str>, small: bool) -> Vec<Route> {
        let mut all = self.enabled();
        if !small {
            all.retain(|p| self.key_for(p).is_some());
            catalog::current().with(|list| {
                able(&mut all, selected, |m| list.skill(m));
            });
        }
        let mut routes = self.routes_of(all, selected);
        if !small {
            let picked = selected.or(routes.first().map(|r| r.profile.id.as_str()));
            let picked = picked.map(str::to_string).unwrap_or_default();
            catalog::current().with(|list| {
                by_skill(&mut routes, &picked, |m| list.skill(m));
            });
        }
        for r in routes.iter_mut().filter(|r| r.profile.effort.is_none()) {
            r.profile.effort = self
                .efforts(&r.profile)
                .work(small)
                .map(str::to_string)
                .or_else(|| self.effort(&r.profile, small));
        }
        routes
    }

    /// True when at least one profile has a key.
    pub fn has_any_key(&self) -> bool {
        profiles::list(&self.db, &self.owner_id)
            .unwrap_or_default()
            .iter()
            .any(|p| self.key_for(p).is_some())
    }
}

/// Points a model may be behind the best one at hand and still do large work unasked.
const FAR_BEHIND: u32 = 120;

/// Points below the person's best model at which one is of no use for large work.
const TOO_WEAK: u32 = 480;

/// Leaves out the models that cannot do large work. Better to wait for a good one, or to say
/// that all are used up, than to let a tiny one spoil what the others made.
fn able(all: &mut Vec<Profile>, picked: Option<&str>, skill: impl Fn(&str) -> u32) {
    let best = all.iter().map(|p| skill(&p.model_id)).max();
    let least = best.unwrap_or_default().saturating_sub(TOO_WEAK);
    all.retain(|p| picked == Some(p.id.as_str()) || skill(&p.model_id) >= least);
}

/// Points below the picked model at which a stand-in still counts as equally good.
const AS_GOOD: u32 = 60;

/// Puts the stand-ins into order, the best first; those about as good as each other stay as the
/// person sorted them. The picked one stays in front.
fn by_skill(routes: &mut [Route], picked: &str, skill: impl Fn(&str) -> u32) {
    routes.sort_by_cached_key(|r| {
        let step = skill(&r.profile.model_id) / AS_GOOD;
        (r.profile.id != picked, u32::MAX - step)
    });
}

#[cfg(debug_assertions)]
impl Ctx {
    /// Debug only: adds the profiles listed in the seed file (for mock-provider tests).
    pub fn apply_seed_profiles(&self, seed: &super::seed::Seed) {
        for sp in &seed.profile {
            let id = uuid::Uuid::new_v4().to_string();
            let secret_name = format!("profile-{id}");
            if self.platform.secret_set(&secret_name, &sp.key).is_err() {
                continue;
            }
            let p = Profile {
                id,
                name: sp.name.clone(),
                preset_id: sp.preset.clone(),
                base_url: sp.base_url.clone(),
                model_id: sp.model.clone(),
                effort: None,
                secret_name,
                key_hint: Some(crate::domain::profile::key_hint(&sp.key)),
                position: 0,
                exhausted_until: None,
                enabled: true,
            };
            let _ = profiles::insert(&self.db, &self.owner_id, &p, now_secs());
        }
    }
}

#[cfg(test)]
mod skill_tests {
    use super::*;

    fn profile(id: &str) -> Profile {
        Profile {
            id: id.into(),
            name: id.into(),
            preset_id: String::new(),
            base_url: String::new(),
            model_id: id.into(),
            effort: None,
            secret_name: String::new(),
            key_hint: None,
            position: 0,
            exhausted_until: None,
            enabled: true,
        }
    }

    #[test]
    fn a_tiny_model_never_does_large_work_unless_picked() {
        let rate = |m: &str| if m == "tiny" { 700 } else { 1300 };
        let left = |picked: Option<&str>, ids: &[&str]| -> usize {
            let mut all: Vec<Profile> = ids.iter().map(|i| profile(i)).collect();
            able(&mut all, picked, rate);
            all.len()
        };
        assert_eq!(left(None, &["good", "tiny"]), 1);
        assert_eq!(left(Some("tiny"), &["good", "tiny"]), 2);
        assert_eq!(left(None, &["tiny"]), 1);
    }

    #[test]
    fn weak_models_step_in_last() {
        let route = |id: &str| Route {
            profile: profile(id),
            api_key: String::new(),
        };
        let mut all: Vec<Route> = ["lite", "mid", "good", "best", "own"].map(route).into();
        let rate = |m: &str| match m {
            "lite" => 1060,
            "mid" => 1100,
            "good" => 1240,
            "best" => 1500,
            _ => 1280,
        };
        by_skill(&mut all, "own", rate);
        let order: Vec<&str> = all.iter().map(|r| r.profile.id.as_str()).collect();
        assert_eq!(order, ["own", "best", "good", "mid", "lite"]);
    }
}
