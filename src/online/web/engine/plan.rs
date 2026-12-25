//! What the person set up: the order of the services, which are switched off, and those they
//! added. The keys are in the secure storage, all the rest is a setting.

use std::collections::HashMap;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use super::keys::{listed, Door, Service, FREE, KEY};
use super::own::Own;
use super::rest;
use crate::state::Ctx;
use crate::storage::repos::settings;

const SETTING: &str = "search.services";
/// More of them would only make a search that finds nothing slower.
pub const MOST: usize = 12;

/// What is asked now, the best first; the free ones are always the last.
static DOORS: RwLock<Vec<Door>> = RwLock::new(Vec::new());

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    /// Names of services. Whatever is not in it comes after those that are.
    order: Vec<String>,
    off: Vec<String>,
    pub own: Vec<Own>,
}

impl Plan {
    fn load(ctx: &Ctx) -> Self {
        let kept = settings::get(&ctx.db, &ctx.owner_id, SETTING)
            .ok()
            .flatten();
        kept.and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Every service but the free ones, in the order they are asked.
    pub fn ids(&self) -> Vec<String> {
        let known = Service::KEYED.iter().map(|(s, _)| s.id());
        let known: Vec<&str> = known
            .chain(self.own.iter().map(|o| o.id.as_str()))
            .collect();
        let mut out: Vec<String> = Vec::new();
        let first = self.order.iter().map(String::as_str);
        for id in first.chain(known.iter().copied()) {
            if known.contains(&id) && !out.iter().any(|o| o == id) {
                out.push(id.to_string());
            }
        }
        out
    }

    pub fn is_on(&self, id: &str) -> bool {
        !self.off.iter().any(|o| o == id)
    }

    fn switch(&mut self, id: &str, on: bool) {
        self.off.retain(|o| o != id);
        if !on {
            self.off.push(id.to_string());
        }
    }

    /// Puts a service before or after its neighbour among those that are `shown`.
    fn shift(&mut self, id: &str, up: bool, shown: &[String]) {
        let mut ids = self.ids();
        let place = |id: &str| ids.iter().position(|i| i == id);
        let near = shown.iter().position(|i| i == id).and_then(|n| {
            let n = if up { n.checked_sub(1)? } else { n + 1 };
            shown.get(n)
        });
        if let Some((from, to)) = place(id).zip(near.and_then(|n| place(n))) {
            let moved = ids.remove(from);
            ids.insert(to, moved);
        }
        self.order = ids;
    }

    fn put(&mut self, own: Own) {
        match self.own.iter_mut().find(|o| o.id == own.id) {
            Some(o) => *o = own,
            None => self.own.push(own),
        }
    }

    fn drop(&mut self, id: &str) {
        self.own.retain(|o| o.id != id);
        self.off.retain(|o| o != id);
        self.order.retain(|o| o != id);
    }
}

/// The plan together with the keys.
#[derive(Clone, Default, PartialEq)]
pub struct Setup {
    pub plan: Plan,
    /// Keys of the services that are known.
    keys: Vec<String>,
    /// Keys of the person's own services, by their names.
    own: HashMap<String, String>,
}

/// The name of the secret with the key of an own service.
fn secret(id: &str) -> String {
    format!("{KEY}-{id}")
}

impl Setup {
    pub fn load(ctx: &Ctx) -> Self {
        let get = |name: &str| ctx.platform.secret_get(name).ok().flatten();
        let plan = Plan::load(ctx);
        let own = plan.own.iter();
        let own = own.filter_map(|o| Some((o.id.clone(), get(&secret(&o.id))?)));
        Self {
            own: own.collect(),
            keys: listed(&get(KEY).unwrap_or_default()),
            plan,
        }
    }

    /// What a service is asked with: one door for each of its keys, none when a key is missing.
    pub fn doors_of(&self, id: &str) -> Vec<Door> {
        if id == FREE {
            return [Service::Open, Service::Duck]
                .map(|s| Door::new(s, ""))
                .to_vec();
        }
        if let Some(service) = Service::named(id) {
            let keys = self.keys.iter();
            let keys = keys.filter(|k| Service::of(k) == Some(service));
            return keys.map(|k| Door::new(service, k)).collect();
        }
        let own = self.plan.own.iter().find(|o| o.id == id);
        let door = own.and_then(|o| {
            let key = self.own.get(id).map_or("", String::as_str);
            let whole = !o.needs_key() || !key.is_empty();
            whole.then(|| Door::own(o.clone(), if o.needs_key() { key } else { "" }))
        });
        door.into_iter().collect()
    }

    /// Everything that is asked, the best first.
    fn doors(&self) -> Vec<Door> {
        let ids = self.plan.ids().into_iter().filter(|i| self.plan.is_on(i));
        let mut out: Vec<Door> = ids.flat_map(|i| self.doors_of(&i)).collect();
        out.extend(self.doors_of(FREE));
        out
    }

    /// The services that can be asked or were added, and the known ones that still need a key.
    pub fn parts(&self) -> (Vec<String>, Vec<Service>) {
        let has = |id: &String| Service::named(id).is_none() || !self.doors_of(id).is_empty();
        let (ready, rest): (Vec<String>, Vec<String>) = self.plan.ids().into_iter().partition(has);
        let rest = rest.iter().filter_map(|i| Service::named(i));
        (ready, rest.collect())
    }

    pub fn own_key(&self, id: &str) -> &str {
        self.own.get(id).map_or("", String::as_str)
    }
}

/// Everything that is asked now.
pub fn doors() -> Vec<Door> {
    let set = DOORS.read().map(|d| d.clone()).unwrap_or_default();
    if set.is_empty() {
        return Setup::default().doors();
    }
    set
}

/// Reads what is set up and uses it from now on.
pub fn apply(ctx: &Ctx) -> Setup {
    let setup = Setup::load(ctx);
    if let Ok(mut doors) = DOORS.write() {
        *doors = setup.doors();
    }
    setup
}

fn change(ctx: &Ctx, how: impl FnOnce(&mut Plan)) -> bool {
    let mut plan = Plan::load(ctx);
    how(&mut plan);
    let text = serde_json::to_string(&plan).unwrap_or_default();
    let kept = settings::set(&ctx.db, &ctx.owner_id, SETTING, &text).is_ok();
    apply(ctx);
    kept
}

pub fn switch(ctx: &Ctx, id: &str, on: bool) -> bool {
    change(ctx, |p| p.switch(id, on))
}

/// Moves a service one place among those the page shows.
pub fn shift(ctx: &Ctx, id: &str, up: bool) -> bool {
    let shown = Setup::load(ctx).parts().0;
    change(ctx, |p| p.shift(id, up, &shown))
}

fn keep_secret(ctx: &Ctx, name: &str, value: &str) -> bool {
    match value {
        "" => ctx.platform.secret_delete(name).is_ok(),
        v => ctx.platform.secret_set(name, v).is_ok(),
    }
}

/// Changes the keys of a known service. `add` keeps those it has; an empty key takes them away.
/// `false` when that could not be kept, and then nothing is changed.
pub fn set_key(ctx: &Ctx, service: Service, key: &str, add: bool) -> bool {
    // Without a look at the other keys they would be lost.
    let Ok(stored) = ctx.platform.secret_get(KEY) else {
        return false;
    };
    let mut keys = listed(&stored.unwrap_or_default());
    keys.retain(|k| k != key.trim() && (add || Service::of(k) != Some(service)));
    if !key.trim().is_empty() {
        keys.push(key.trim().to_string());
    }
    let done = keep_secret(ctx, KEY, &keys.join("\n"));
    rest::forget(service.id());
    apply(ctx);
    done
}

/// Adds an own service or replaces the one with its name in the plan, together with its key.
pub fn save_own(ctx: &Ctx, own: Own, key: &str) -> bool {
    let key = if own.needs_key() { key.trim() } else { "" };
    if !keep_secret(ctx, &secret(&own.id), key) {
        return false;
    }
    rest::forget(&own.id);
    change(ctx, |p| p.put(own))
}

pub fn drop_own(ctx: &Ctx, id: &str) -> bool {
    let gone = keep_secret(ctx, &secret(id), "");
    rest::forget(id);
    change(ctx, |p| p.drop(id)) && gone
}

#[cfg(test)]
mod tests;
