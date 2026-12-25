//! The model picker, with the thinking levels of the model in use.

use dioxus::prelude::*;

use crate::config::{strings, work_strings as words};
use crate::domain::Profile;
use crate::state::Ctx;
use crate::storage::repos::profiles;
use crate::ui::components::forms::dropdown::Choice;
use crate::ui::components::icon::{Glyph, Icon};

/// The models by provider, and at the lower edge the levels of the one in use.
#[component]
pub fn ModelPanel(
    ctx: Ctx,
    selected: Option<String>,
    on_pick: EventHandler<String>,
    on_manage: EventHandler<()>,
    version: Signal<u32>,
) -> Element {
    let _ = version();
    let list: Vec<Profile> = profiles::list(&ctx.db, &ctx.owner_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.enabled)
        .collect();
    let active: Option<Profile> = list
        .iter()
        .find(|p| Some(&p.id) == selected.as_ref())
        .or(list.first())
        .cloned();
    // Under the list and always in sight, however long the list is.
    let thinks = active.clone().filter(|p| ctx.efforts(p).levels.len() > 1);
    rsx! {
        div { class: "panel",
            div { class: "section-title", style: "margin-top: 0", "{strings::MODEL_LABEL}" }
            for (title, members) in group_by_provider(&ctx, &list) {
                if members.len() > 1 || members.first().is_some_and(|p| p.name != title) { div { class: "group-title", "{title}" } }
                div { class: "card-list",
                    for p in members {
                        {
                            let id = p.id.clone();
                            let on = active.as_ref().is_some_and(|a| a.id == p.id);
                            let label = p.called().to_string();
                            let picked = p.effort.as_deref().and_then(|l| ctx.efforts(&p).fit(l).map(words::level_name));
                            rsx! {
                                button { key: "{p.id}", class: if on { "item pick on" } else { "item pick" }, role: "radio", "aria-checked": "{on}", title: "{label}", onclick: move |_| on_pick.call(id.clone()),
                                    // A long list opens at the model in use.
                                    onmounted: move |_| if on { let _ = document::eval("document.querySelector('.item.pick.on')?.scrollIntoView({block:'center'})"); },
                                    span { class: "mname", "{label}" }
                                    if let Some(level) = picked.filter(|_| !on) { small { class: "muted", "{level}" } }
                                    if on { Icon { glyph: Glyph::Check } }
                                }
                            }
                        }
                    }
                }
            }
            button { class: "add-model", onclick: move |_| on_manage.call(()), "+  {strings::ADD_MODEL}" }
            if let Some(profile) = thinks {
                div { class: "pick-levels", EffortPicker { ctx: ctx.clone(), profile, version } }
            }
        }
    }
}

/// How hard the model thinks: a slider with a stop for every level this very model takes, after
/// "Auto"; nothing when it has none.
#[component]
pub fn EffortPicker(ctx: Ctx, profile: Profile, mut version: Signal<u32>) -> Element {
    // Follows the finger at once; it is saved when the finger is lifted.
    let mut at = use_signal(|| None::<(String, usize)>);
    let e = ctx.efforts(&profile);
    if e.levels.len() < 2 {
        return rsx! {};
    }
    // One that was picked for another model is shown as the level it stands for here.
    let saved = profile.effort.as_deref().and_then(|l| e.fit(l));
    let saved = saved.and_then(|l| e.levels.iter().position(|x| x == l));
    let saved = saved.map_or(0, |i| i + 1);
    let stops = e.levels.len() + 1;
    let moved = at().filter(|(id, _)| *id == profile.id).map(|(_, i)| i);
    let now = moved.unwrap_or(saved).min(stops - 1);
    let name = match now {
        0 => words::EFFORT_AUTO.to_string(),
        i => words::level_name(&e.levels[i - 1]),
    };
    let (id, moving) = (profile.id.clone(), profile.id.clone());
    let place = move |v: String| v.parse::<usize>().ok().filter(|i| *i < stops);
    rsx! {
        div { class: "effort",
            span { "{words::EFFORT} " span { class: "muted", "({name})" } }
            div { class: "effort-track", style: "--stops:{stops};--at:{now}",
                div { class: "effort-fill" }
                for i in 0..stops {
                    i { key: "{i}", class: if i < now { "past" } else if i == now { "here" } else { "" } }
                }
                input { r#type: "range", min: "0", max: "{stops - 1}", step: "1", value: "{now}", "aria-label": words::EFFORT, "aria-valuetext": "{name}",
                    oninput: move |ev| if let Some(i) = place(ev.value()) { at.set(Some((moving.clone(), i))); },
                    onchange: move |ev| {
                        let Some(i) = place(ev.value()) else { return };
                        // Read again: something else about it may have changed meanwhile.
                        let all = profiles::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
                        if let Some(mut p) = all.into_iter().find(|p| p.id == id) {
                            p.effort = i.checked_sub(1).and_then(|i| e.levels.get(i).cloned());
                            let _ = profiles::update(&ctx.db, &ctx.owner_id, &p);
                        }
                        at.set(Some((id.clone(), i)));
                        version += 1;
                    } }
            }
        }
    }
}

/// Preset, base URL and key hint: what profiles of one provider have in common.
type ProviderKey = (String, String, Option<String>);

/// Enabled profiles grouped by provider, in first-seen order.
/// The models in use, for a dropdown: the id, the name, and whose it is.
pub fn model_choices(ctx: &Ctx) -> Vec<Choice> {
    let list = profiles::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    list.into_iter()
        .filter(|p| p.enabled)
        .map(|p| {
            let name = p.called().to_string();
            let whose = provider_title(ctx, &p.preset_id, &p.base_url);
            let aside = if whose == name { String::new() } else { whose };
            (p.id, name, aside)
        })
        .collect()
}

fn group_by_provider(ctx: &Ctx, list: &[Profile]) -> Vec<(String, Vec<Profile>)> {
    let mut groups: Vec<(ProviderKey, Vec<Profile>)> = Vec::new();
    for p in list {
        let key = (p.preset_id.clone(), p.base_url.clone(), p.key_hint.clone());
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(p.clone()),
            None => groups.push((key, vec![p.clone()])),
        }
    }
    groups
        .into_iter()
        .map(|((preset, url, _), v)| (provider_title(ctx, &preset, &url), v))
        .collect()
}

fn provider_title(ctx: &Ctx, preset_id: &str, base_url: &str) -> String {
    match ctx.presets.get(preset_id) {
        Some(p) if preset_id != "custom" => p.name.clone(),
        _ => base_url
            .split("://")
            .nth(1)
            .unwrap_or(base_url)
            .split('/')
            .next()
            .unwrap_or(base_url)
            .to_string(),
    }
}
