//! Behaviour toggles.

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::chat_ops::prompt::KEY_NEXT;
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::ui::chat_actions::commands::{Leave, KEY_COMMANDS};
use crate::ui::chat_actions::search::KEY_WEB;
use crate::ui::components::forms::dropdown::Dropdown;
use crate::ui::components::page_header::PageHeader;
use crate::ui::components::toggle::Toggle;
use crate::ui::learn::strings as learn;

/// Setting keys shared with the chat page.
pub const KEY_SHOW_THINKING: &str = "ui.show_thinking";
pub const KEY_SHOW_STATS: &str = "ui.show_stats";
pub const KEY_SHOW_ESTIMATE: &str = "ui.show_estimate";

/// Behaviour page.
#[component]
pub fn BehaviourPage(ctx: Ctx, mut page: Nav) -> Element {
    let mut thinking = use_signal({
        let ctx = ctx.clone();
        move || {
            settings::get_bool(
                &ctx.db,
                &ctx.owner_id,
                KEY_SHOW_THINKING,
                ctx.cfg.ui.show_thinking,
            )
        }
    });
    let mut stats = use_signal({
        let ctx = ctx.clone();
        move || {
            settings::get_bool(
                &ctx.db,
                &ctx.owner_id,
                KEY_SHOW_STATS,
                ctx.cfg.ui.show_message_stats,
            )
        }
    });
    let mut estimate = use_signal({
        let ctx = ctx.clone();
        move || settings::get_bool(&ctx.db, &ctx.owner_id, KEY_SHOW_ESTIMATE, false)
    });
    let mut web = use_signal({
        let ctx = ctx.clone();
        move || settings::get_bool(&ctx.db, &ctx.owner_id, KEY_WEB, true)
    });
    let mut suggest = use_signal({
        let ctx = ctx.clone();
        move || ctx.suggests_next()
    });
    let mut leave = use_signal({
        let ctx = ctx.clone();
        move || Leave::of(&ctx)
    });
    let leaves = [
        (Leave::Ask, strings::COMMANDS_ASK),
        (Leave::Free, strings::COMMANDS_FREE),
        (Leave::Off, strings::COMMANDS_OFF),
    ];
    rsx! {
        main { class: "main",
            PageHeader { title: strings::BEHAVIOUR.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column",
                div { class: "card-list",
                    Toggle { label: strings::SHOW_THINKING.to_string(), hint: Some(strings::SHOW_THINKING_HINT.to_string()), value: thinking(),
                        on_change: {
                            let ctx = ctx.clone();
                            move |v| { thinking.set(v); let _ = settings::set_bool(&ctx.db, &ctx.owner_id, KEY_SHOW_THINKING, v); }
                        } }
                    Toggle { label: strings::SHOW_STATS.to_string(), hint: Some(strings::SHOW_STATS_HINT.to_string()), value: stats(),
                        on_change: {
                            let ctx = ctx.clone();
                            move |v| { stats.set(v); let _ = settings::set_bool(&ctx.db, &ctx.owner_id, KEY_SHOW_STATS, v); }
                        } }
                    Toggle { label: strings::SHOW_ESTIMATE.to_string(), hint: Some(strings::SHOW_ESTIMATE_HINT.to_string()), value: estimate(),
                        on_change: {
                            let ctx = ctx.clone();
                            move |v| { estimate.set(v); let _ = settings::set_bool(&ctx.db, &ctx.owner_id, KEY_SHOW_ESTIMATE, v); }
                        } }
                    Toggle { label: learn::SUGGEST.to_string(), hint: Some(learn::SUGGEST_HINT.to_string()), value: suggest(),
                        on_change: {
                            let ctx = ctx.clone();
                            move |v| { suggest.set(v); let _ = settings::set_bool(&ctx.db, &ctx.owner_id, KEY_NEXT, v); }
                        } }
                }
                div { class: "section-title", "{strings::COMMANDS_TITLE}" }
                div { class: "card-list",
                    Toggle { label: strings::AUTO_SEARCH.to_string(), hint: Some(strings::AUTO_SEARCH_HINT.to_string()), value: web(),
                        on_change: {
                            let ctx = ctx.clone();
                            move |v| { web.set(v); let _ = settings::set_bool(&ctx.db, &ctx.owner_id, KEY_WEB, v); }
                        } }
                    div { class: "pick-line in-card",
                        span { strong { "{strings::COMMANDS}" } small { class: "muted wraps", "{strings::COMMANDS_HINT}" } }
                        Dropdown { label: strings::COMMANDS, value: leave().id(), choices: leaves.iter().map(|(l, name)| (l.id().to_string(), (*name).to_string(), String::new())).collect::<Vec<_>>(),
                            on_pick: {
                                let ctx = ctx.clone();
                                move |v: String| { let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_COMMANDS, &v); leave.set(Leave::of(&ctx)); }
                            } }
                    }
                }
                div { class: "section-title", "{strings::VOICE_SETTINGS}" }
                crate::ui::sheets::voice::settings::VoiceSettings { ctx: ctx.clone() }
            } }
        }
    }
}
