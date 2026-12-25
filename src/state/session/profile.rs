//! The local profile: display name and photo, stored only on this device.

use dioxus::prelude::*;

use crate::state::Ctx;
use crate::storage::repos::settings;

pub const KEY_NAME: &str = "profile.name";
const KEY_PHOTO: &str = "profile.photo";

/// Name and optional photo (a small JPEG data URL).
#[derive(Clone, PartialEq, Default)]
pub struct Profile {
    pub name: String,
    pub photo: Option<String>,
}

impl Profile {
    /// A name is mandatory; without one the onboarding flow runs.
    pub fn is_complete(&self) -> bool {
        !self.name.trim().is_empty()
    }

    /// First letter of the name, upper-cased, for the avatar.
    pub fn initial(&self) -> String {
        self.name
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_else(|| "?".into())
    }
}

/// Reactive profile backed by the settings table.
#[derive(Clone, Copy, PartialEq)]
pub struct ProfileStore {
    pub value: Signal<Profile>,
}

impl ProfileStore {
    /// Loads the stored profile.
    pub fn load(ctx: &Ctx) -> Self {
        let name = settings::get(&ctx.db, &ctx.owner_id, KEY_NAME)
            .ok()
            .flatten()
            .unwrap_or_default();
        let photo = settings::get(&ctx.db, &ctx.owner_id, KEY_PHOTO)
            .ok()
            .flatten()
            .filter(|p| !p.is_empty());
        Self {
            value: Signal::new(Profile { name, photo }),
        }
    }

    /// Current profile.
    pub fn get(&self) -> Profile {
        (self.value)()
    }

    /// Saves the name and, when given, the photo (`Some(None)` removes it).
    pub fn save(&mut self, ctx: &Ctx, name: &str, photo: Option<Option<String>>) {
        let mut p = self.get();
        p.name = name.trim().to_string();
        if let Some(ph) = photo {
            p.photo = ph;
        }
        let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_NAME, &p.name);
        let _ = settings::set(
            &ctx.db,
            &ctx.owner_id,
            KEY_PHOTO,
            p.photo.as_deref().unwrap_or(""),
        );
        self.value.set(p);
    }
}
