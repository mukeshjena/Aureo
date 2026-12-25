//! Storage and network actions for the models of a provider.

use uuid::Uuid;

use crate::config::Preset;
use crate::domain::Profile;
use crate::providers::client::ClientError;
use crate::providers::probe::{probe_model, PATIENT, PROBE_MAX_TOKENS, QUICK};
use crate::services::provider_groups::{
    group_key, group_profiles, GroupKey, ModelRow, ProbeStatus, ProviderGroup, ENABLE_CAP,
};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::profiles;

/// Saved profiles of one provider, in chain order.
pub fn load_group(ctx: &Ctx, key: &GroupKey) -> Vec<Profile> {
    profiles::list(&ctx.db, &ctx.owner_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| &group_key(p) == key)
        .collect()
}

/// Everything needed to talk to the provider with its saved key.
#[derive(Clone)]
pub struct Conn {
    pub preset: Preset,
    pub base_url: String,
    pub key: String,
}

impl Conn {
    /// Builds the connection from the first group member that has a key.
    pub fn of(ctx: &Ctx, members: &[Profile]) -> Option<Self> {
        let first = members.first()?;
        let preset = ctx.presets.get(&first.preset_id)?.clone();
        let key = members.iter().find_map(|p| ctx.key_for(p))?;
        Some(Self {
            preset,
            base_url: first.base_url.clone(),
            key,
        })
    }

    /// Checks that a model really answers.
    pub async fn probe(&self, model: &str) -> ProbeStatus {
        let (preset, url, most) = (&self.preset, &self.base_url, Some(PROBE_MAX_TOKENS));
        let r = probe_model(preset, url, &self.key, model, PATIENT, most).await;
        ProbeStatus::from_result(&r)
    }

    /// The same for one of many, with less patience; `short` limits what it may write.
    pub async fn quick(&self, model: &str, short: bool) -> Result<u128, ClientError> {
        let (preset, url) = (&self.preset, &self.base_url);
        let most = short.then_some(PROBE_MAX_TOKENS);
        probe_model(preset, url, &self.key, model, QUICK, most).await
    }
}

/// Saves a new enabled profile for `model`, copying the connection from `tpl`.
pub fn add_model(ctx: &Ctx, tpl: &Profile, key: &str, model: &str) -> Result<(), String> {
    let id = Uuid::new_v4().to_string();
    let secret_name = format!("profile-{id}");
    ctx.platform
        .secret_set(&secret_name, key)
        .map_err(|e| e.to_string())?;
    let p = Profile {
        id,
        name: model.to_string(),
        preset_id: tpl.preset_id.clone(),
        base_url: tpl.base_url.clone(),
        model_id: model.to_string(),
        effort: None,
        secret_name,
        key_hint: tpl.key_hint.clone(),
        position: 0,
        exhausted_until: None,
        enabled: true,
    };
    profiles::insert(&ctx.db, &ctx.owner_id, &p, now_secs()).map_err(|e| e.to_string())
}

/// Switches one row on or off. A model without a profile gets one when switched on.
pub fn toggle(
    ctx: &Ctx,
    row: &ModelRow,
    on: bool,
    tpl: &Profile,
    conn: Option<&Conn>,
) -> Result<(), String> {
    match (&row.profile_id, on) {
        (Some(id), _) => {
            profiles::set_enabled(&ctx.db, &ctx.owner_id, id, on).map_err(|e| e.to_string())
        }
        (None, true) => match conn {
            Some(c) => add_model(ctx, tpl, &c.key, &row.id),
            None => Err(crate::config::strings::NO_KEY_PROVIDER.to_string()),
        },
        (None, false) => Ok(()),
    }
}

/// Applies on/off to many rows. Returns true when new profiles were capped.
pub fn bulk(
    ctx: &Ctx,
    rows: &[ModelRow],
    on: bool,
    tpl: &Profile,
    conn: Option<&Conn>,
) -> Result<bool, String> {
    let mut created = 0;
    let mut capped = false;
    for row in rows.iter().filter(|r| r.enabled != on) {
        if row.profile_id.is_none() {
            if !on {
                continue;
            }
            if created >= ENABLE_CAP {
                capped = true;
                break;
            }
            created += 1;
        }
        toggle(ctx, row, on, tpl, conn)?;
    }
    Ok(capped)
}

/// Deletes every profile of a provider together with its saved keys.
pub fn delete_group(ctx: &Ctx, members: &[Profile]) {
    for p in members {
        let _ = profiles::delete(&ctx.db, &ctx.owner_id, &p.id);
        let _ = crate::services::profile_cfg::store::forget_probe(
            &ctx.db,
            &ctx.owner_id,
            &group_id(p),
            &p.model_id,
        );
        let _ = ctx.platform.secret_delete(&p.secret_name);
    }
}

/// Settings key part that identifies a provider group.
pub fn group_id(tpl: &Profile) -> String {
    format!(
        "{}|{}|{}",
        tpl.preset_id,
        tpl.base_url,
        tpl.key_hint.as_deref().unwrap_or("")
    )
}

/// Remembers finished test results so they survive a restart.
pub fn save_probes(ctx: &Ctx, group: &str, done: &[(String, ProbeStatus)]) {
    use crate::services::profile_cfg::{probe_store, store};
    let now = now_secs();
    let items: Vec<_> = done
        .iter()
        .filter_map(|(id, st)| probe_store::encode(*st, now).map(|p| (id.clone(), p)))
        .collect();
    let _ = store::save_probes(&ctx.db, &ctx.owner_id, group, items);
}

/// Keeps the prices, thinking levels and sizes a refreshed models list reported for saved models.
pub fn save_list_prices(
    ctx: &Ctx,
    members: &[Profile],
    list: &[crate::providers::models::ModelInfo],
) {
    use crate::services::profile_cfg::store;
    for p in members {
        let Some(m) = list.iter().find(|m| m.id == p.model_id) else {
            continue;
        };
        let mut cfg = store::load(&ctx.db, &ctx.owner_id, &p.id);
        let before = cfg.clone();
        (cfg.list_in, cfg.list_out) = (m.price_in, m.price_out);
        cfg.efforts = m.efforts.clone().or(cfg.efforts);
        cfg.window = m.context_window.or(cfg.window);
        if cfg != before {
            let _ = store::save(&ctx.db, &ctx.owner_id, &p.id, &cfg);
        }
    }
}

/// Puts the providers in a new order; `place` tells where one belongs. Its models stay together.
pub fn reorder(ctx: &Ctx, place: impl Fn(&ProviderGroup) -> Option<usize>) {
    let all = profiles::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    let mut groups = group_profiles(&all);
    groups.sort_by_key(|g| place(g).unwrap_or(usize::MAX));
    let ids: Vec<String> = groups
        .into_iter()
        .flat_map(|g| g.members)
        .map(|p| p.id)
        .collect();
    let _ = profiles::set_order(&ctx.db, &ctx.owner_id, &ids);
}
