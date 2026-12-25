//! Providers: one card per provider connection. Touch and hold moves a card.

use dioxus::prelude::*;

use crate::config::{strings, work_strings};
use crate::services::models::{check, ops};
use crate::services::provider_groups::{group_profiles, group_title, ProviderGroup};
use crate::state::session::{Nav, Page, Sheet};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::profiles;
use crate::ui::chat::key_box::KeyBox;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::inline_confirm::InlineConfirm;
use crate::ui::components::page_header::PageHeader;

/// The name of a provider's card: its first model, which stays the first wherever the card goes.
fn card_id(g: &ProviderGroup) -> String {
    g.members.first().map(|p| p.id.clone()).unwrap_or_default()
}

/// Providers in fallback order, with add, manage, sort, reset and delete.
#[component]
pub fn ProvidersPage(ctx: Ctx, mut page: Nav) -> Element {
    let mut version = use_signal(|| 0u32);
    // Models switch on and off while they are tested.
    let _ = (version(), check::CHECK.read().found());
    let list = profiles::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    let groups = group_profiles(&list);
    let c_order = ctx.clone();
    use_future(move || {
        let ctx = c_order.clone();
        async move {
            let mut held = document::eval(
                "window.aureoHeld = n => dioxus.send(n); await new Promise(() => {});",
            );
            while let Ok(order) = held.recv::<Vec<String>>().await {
                ops::reorder(&ctx, |g| order.iter().position(|id| *id == card_id(g)));
                version += 1;
            }
        }
    });
    rsx! {
        main { class: "main",
            PageHeader { title: strings::MODELS_APIS.to_string(), on_back: move |()| page.back(),
                button { class: "icon", "aria-label": strings::ADD_MODEL, title: strings::ADD_MODEL, onclick: move |_| page.set(Page::AddProvider), Icon { glyph: Glyph::Plus } }
                button { class: "icon", "aria-label": work_strings::ALL_MODELS, title: work_strings::ALL_MODELS, onclick: move |_| page.sheet.set(Some(Sheet::Models)), Icon { glyph: Glyph::DotsUp } }
            }
            if groups.is_empty() { KeyBox { page } } else { div { class: "page", div { class: "column",
                p { class: "muted", "{strings::FALLBACK_HELP}" }
                div { class: "plist holds", onmounted: move |_| { document::eval("window.aureoHold && window.aureoHold(document.querySelector('.holds'))"); },
                    for g in groups {
                        Card { key: "{card_id(&g)}", ctx: ctx.clone(), page, group: g, on_change: move |()| version += 1 }
                    }
                }
            } } }
            if (page.sheet)() == Some(Sheet::Models) { super::provider_models::check::ModelsPanel { ctx: ctx.clone(), page } }
        }
    }
}

/// One provider: its name, its key and how many of its models are on.
#[component]
fn Card(ctx: Ctx, mut page: Nav, group: ProviderGroup, on_change: EventHandler<()>) -> Element {
    let now = now_secs();
    let members = &group.members;
    let Some(first) = members.first() else {
        return rsx! {};
    };
    let preset = ctx.presets.get(&first.preset_id).map(|x| x.name.as_str());
    let title = group_title(preset, &first.preset_id, &first.base_url);
    let exhausted: Vec<String> = members
        .iter()
        .filter(|p| p.exhausted_until.is_some_and(|t| t > now))
        .map(|p| p.id.clone())
        .collect();
    let key_text = match &first.key_hint {
        Some(h) => format!("{} {h}", strings::KEY_SAVED_LAST),
        None if members.iter().any(|p| ctx.key_for(p).is_some()) => strings::KEY_SAVED.to_string(),
        None => strings::NO_KEY_SAVED.to_string(),
    };
    let about = format!(
        "{key_text} \u{b7} {} {} {} {}",
        group.enabled_count(),
        strings::COUNT_OF,
        members.len(),
        strings::COUNT_ON
    );
    let on_manage = {
        let key = group.key.clone();
        move |_| {
            page.provider.set(Some(key.clone()));
            page.set(Page::ProviderModels);
        }
    };
    let on_reset = {
        let (ctx, ids) = (ctx.clone(), exhausted.clone());
        move |_| {
            for id in &ids {
                let _ = profiles::set_exhausted(&ctx.db, &ctx.owner_id, id, None);
            }
            on_change.call(());
        }
    };
    let on_delete = {
        let (ctx, members) = (ctx.clone(), members.clone());
        move |()| {
            super::provider_models::delete_group(&ctx, &members);
            on_change.call(());
        }
    };
    rsx! {
        div { class: "pcard", "data-hold": card_id(&group), tabindex: "0", role: "group", "aria-label": "{title}",
            span { class: "pinfo",
                strong { "{title}" }
                span { class: "muted", "{about}" }
                if !exhausted.is_empty() {
                    span { class: "pspent", span { class: "pill warn", "{strings::EXHAUSTED}" } button { class: "pbtn", onclick: on_reset, "{strings::RESET}" } }
                }
            }
            button { class: "pbtn", onclick: on_manage, "{strings::MANAGE_MODELS}" }
            InlineConfirm { label: strings::DELETE_PROVIDER.to_string(), on_confirm: on_delete }
        }
    }
}
