//! How Pilot behaves: the bubble, its model, its voice, and what it asks first.

use dioxus::prelude::*;

use crate::config::{care_strings as care, pilot_strings as text};
use crate::failover::crew;
use crate::pilot::{self, Access};
use crate::state::session::{Nav, Page};
use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::ui::chat_panels::model_panel::model_choices;
use crate::ui::components::forms::dropdown::Dropdown;
use crate::ui::components::forms::toggle::Toggle;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::voice::settings::VoiceSettings;
use crate::ui::sheets::{Group, SideFrame};

#[component]
pub fn OptionsPanel(ctx: Ctx, mut page: Nav, access: Option<Access>) -> Element {
    let mut turned = use_signal(|| 0u32);
    let _ = turned();
    let models = model_choices(&ctx);
    // Without one, or when it was deleted or switched off meanwhile, the first is used.
    let picked = pilot::in_use(&ctx)
        .filter(|m| models.iter().any(|(id, ..)| id == m))
        .or_else(|| models.first().map(|m| m.0.clone()))
        .unwrap_or_default();
    let bubble = access.as_ref().is_some_and(|a| a.bubble);
    let bubble_hint = if access.as_ref().is_some_and(|a| a.auto) {
        text::BUBBLE_HINT_AUTO
    } else {
        text::BUBBLE_HINT
    };
    let choices = [
        (text::SPEAK, text::SPEAK_HINT, pilot::KEY_SPEAK, true),
        (text::FOLLOW, text::FOLLOW_HINT, pilot::KEY_FOLLOW_UP, false),
        (
            text::CONFIRM,
            text::CONFIRM_HINT,
            pilot::KEY_CONFIRM_SEND,
            true,
        ),
    ];
    let (c_model, c_wake) = (ctx.clone(), ctx.clone());
    let mic = access.as_ref().is_some_and(|a| a.mic);
    rsx! {
        SideFrame { page, title: text::PILOT.to_string(),
            div { class: "side-block",
                Toggle { label: text::BUBBLE.to_string(), hint: bubble_hint.to_string(), value: bubble, on_change: pilot::bubble }
                if access.as_ref().is_some_and(|a| a.call) {
                    Toggle { label: care::HEY.to_string(), hint: care::HEY_HINT.to_string(), value: settings::get_bool(&ctx.db, &ctx.owner_id, pilot::KEY_WAKE, false), on_change: move |on: bool| {
                        if on && !mic {
                            pilot::grant("mic");
                            let ctx = c_wake.clone();
                            // It can listen only once the person has answered.
                            spawn(async move {
                                for _ in 0..40 {
                                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                                    if pilot::access().is_some_and(|a| a.mic) {
                                        return pilot::schedule(&ctx);
                                    }
                                }
                            });
                        }
                        crate::platform::ask_notify_permission();
                        let _ = settings::set_bool(&c_wake.db, &c_wake.owner_id, pilot::KEY_WAKE, on);
                        pilot::schedule(&c_wake);
                        turned += 1;
                    } }
                }
                if access.as_ref().is_some_and(|a| a.sdk >= 33) {
                    div { class: "pick-line in-card",
                        span { strong { "{text::ADD_TILE}" } small { class: "muted wraps", "{text::ADD_TILE_HINT}" } }
                        button { class: "outline", "aria-label": text::ADD_TILE, onclick: move |_| pilot::add_tile(), Icon { glyph: Glyph::Plus } }
                    }
                }
                for (label, hint, key, first) in choices {
                    {
                        let store = ctx.clone();
                        let on = settings::get_bool(&ctx.db, &ctx.owner_id, key, first);
                        rsx! {
                            Toggle { key: "{key}", label: label.to_string(), hint: hint.to_string(), value: on, on_change: move |v: bool| {
                                let _ = settings::set_bool(&store.db, &store.owner_id, key, v);
                                turned += 1;
                            } }
                        }
                    }
                }
            }
            div { class: "side-block",
                div { class: "pick-line in-card",
                    span { strong { "{text::MODEL}" } small { class: "muted wraps", "{text::MODEL_HINT}" } }
                    Dropdown { label: text::MODEL, value: picked, choices: models, on_pick: move |id: String| {
                        crew::picked_anew(&[crew::PILOT]);
                        let _ = settings::set(&c_model.db, &c_model.owner_id, pilot::KEY_MODEL, &id);
                        turned += 1;
                    } }
                }
            }
            div { class: "side-block",
                button { class: "item link", onclick: move |_| { page.sheet.set(None); page.set(Page::Permissions); },
                    Icon { glyph: Glyph::Shield } span { class: "grow", "{text::PERMISSIONS}" } Icon { glyph: Glyph::Chevron }
                }
            }
            Group { title: text::VOICE.to_string(), glyph: Glyph::Speaker, start_open: false, VoiceSettings { ctx: ctx.clone() } }
            Group { title: text::PRIVACY.to_string(), glyph: Glyph::Shield, start_open: true,
                for line in text::PRIVACY_LINES { p { key: "{line}", class: "muted pad-in", "{line}" } }
            }
        }
    }
}
