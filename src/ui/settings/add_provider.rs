//! Add provider: preset, connection, test, model pick, name, save.

use std::collections::BTreeSet;

use dioxus::prelude::*;

use crate::ui::components::feedback::skeleton::Skeleton;
use uuid::Uuid;

use crate::config::strings;
use crate::domain::profile::key_hint;
use crate::domain::Profile;
use crate::providers::errors::error_text;
use crate::providers::models::{list_models, ModelInfo};
use crate::state::session::Nav;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::profiles;
use crate::ui::components::forms::secret::SecretField;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::page_header::PageHeader;

/// The preset for any other service that speaks the same way, reached from the header.
const CUSTOM: &str = "custom";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Preset,
    Connect,
    Models,
    Name,
}

/// An address as it is used, from whatever was pasted: with `https://`, without the parts the
/// app adds itself.
fn tidy(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    let url = url
        .trim_end_matches("/chat/completions")
        .trim_end_matches("/models");
    if url.is_empty() || url.contains("://") {
        return url.to_string();
    }
    format!("https://{url}")
}

/// The part of an address that names the service.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', ':']).next().unwrap_or(rest)
}

/// Full-page add-provider flow.
#[component]
pub fn AddProviderPage(ctx: Ctx, mut page: Nav) -> Element {
    let mut step = use_signal(|| Step::Preset);
    let mut preset_id = use_signal(String::new);
    let mut base_url = use_signal(String::new);
    let api_key = use_signal(String::new);
    let mut status = use_signal(|| None::<Result<String, String>>);
    let mut testing = use_signal(|| false);
    // Counts the questions for models, so that only the last one is answered.
    let mut asks = use_signal(|| 0u32);
    let mut models = use_signal(Vec::<ModelInfo>::new);
    // The address and key that `models` came from.
    let mut loaded = use_signal(|| None::<(String, String)>);
    let mut picked = use_signal(BTreeSet::<String>::new);
    let mut manual = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut save_error = use_signal(|| None::<String>);

    let back = move |()| match step() {
        Step::Preset => page.back(),
        Step::Connect => step.set(Step::Preset),
        Step::Models => step.set(Step::Connect),
        Step::Name => step.set(Step::Models),
    };

    // Asks the provider for its models. An answer that comes after the form changed is dropped.
    let load = {
        let ctx = ctx.clone();
        use_callback(move |()| {
            let Some(preset) = ctx.presets.get(&preset_id.peek()).cloned() else {
                return;
            };
            let asked = (tidy(&base_url.peek()), api_key.peek().clone());
            loaded.set(None);
            models.set(Vec::new());
            picked.set(BTreeSet::new());
            asks += 1;
            let mine = *asks.peek();
            testing.set(true);
            status.set(None);
            spawn(async move {
                let answer = list_models(&preset, &asked.0, &asked.1).await;
                let now = (tidy(&base_url.peek()), api_key.peek().clone());
                if *asks.peek() != mine {
                    return;
                }
                testing.set(false);
                if now != asked {
                    return;
                }
                match answer {
                    Ok((found, ms)) => {
                        status.set(Some(Ok(format!(
                            "{} · {} models · {ms} ms",
                            strings::CONNECTED,
                            found.len()
                        ))));
                        models.set(found);
                        loaded.set(Some(asked));
                    }
                    Err(e) => status.set(Some(Err(error_text(&e).to_string()))),
                }
            });
        })
    };
    let mut choose = move |id: String, url: String, called: String| {
        preset_id.set(id);
        base_url.set(url);
        name.set(called);
        status.set(None);
        asks += 1;
        testing.set(false);
        loaded.set(None);
        models.set(Vec::new());
        picked.set(BTreeSet::new());
        manual.set(String::new());
        step.set(Step::Connect);
    };

    let save = {
        let ctx = ctx.clone();
        move |_| {
            let mut ids: Vec<String> = picked.read().iter().cloned().collect();
            let typed = manual.read().trim().to_string();
            if !typed.is_empty() && !ids.contains(&typed) {
                ids.push(typed);
            }
            let single = ids.len() == 1;
            for model in ids {
                let id = Uuid::new_v4().to_string();
                let secret_name = format!("profile-{id}");
                if let Err(e) = ctx.platform.secret_set(&secret_name, &api_key()) {
                    save_error.set(Some(e.to_string()));
                    return;
                }
                let label = if single {
                    name()
                } else {
                    format!("{} · {model}", name())
                };
                let p = Profile {
                    id,
                    name: label,
                    preset_id: preset_id(),
                    base_url: base_url(),
                    model_id: model,
                    effort: None,
                    secret_name,
                    key_hint: Some(key_hint(&api_key())),
                    position: 0,
                    exhausted_until: None,
                    enabled: true,
                };
                let _ = profiles::insert(&ctx.db, &ctx.owner_id, &p, now_secs());
            }
            page.back();
        }
    };

    let on_connected = move |_| {
        let url = tidy(&base_url());
        if name.read().trim().is_empty() {
            name.set(host(&url).to_string());
        }
        base_url.set(url.clone());
        step.set(Step::Models);
        if *loaded.peek() != Some((url, api_key())) {
            load.call(());
        }
    };
    let no_url = base_url.read().trim().is_empty();
    rsx! {
        main { class: "main",
            PageHeader { title: strings::ADD_PROVIDER.to_string(), on_back: back,
                if step() == Step::Preset {
                    button { class: "head-add", "aria-label": strings::CUSTOM_PROVIDER, title: strings::CUSTOM_PROVIDER,
                        onclick: move |_| choose(CUSTOM.into(), String::new(), String::new()),
                        Icon { glyph: Glyph::Plus } "{strings::CUSTOM}" }
                }
            }
            div { class: "page", div { class: "column",
                match step() {
                    Step::Preset => rsx! {
                        div { class: "section-title", "{strings::CHOOSE_PROVIDER}" }
                        div { class: "card-list",
                            for p in ctx.presets.all().iter().filter(|p| p.id != CUSTOM).cloned() {
                                button { key: "{p.id}", class: "item link",
                                    onclick: move |_| choose(p.id.clone(), p.base_url.clone(), p.name.clone()),
                                    span { class: "grow", span { "{p.name}" } }
                                    Icon { glyph: Glyph::Chevron }
                                }
                            }
                        }
                    },
                    Step::Connect => rsx! {
                        div { class: "form",
                            label { r#for: "provider-url", "{strings::BASE_URL}" }
                            input { id: "provider-url", value: "{base_url}", inputmode: "url", placeholder: strings::BASE_URL_HINT, oninput: move |e| base_url.set(e.value()) }
                            label { r#for: "provider-key", "{strings::KEY_LABEL}" }
                            SecretField { label: strings::KEY_LABEL, id: "provider-key", value: api_key }
                            button { class: "outline", disabled: testing() || api_key().is_empty() || no_url, onclick: move |_| load.call(()),
                                if testing() { "{strings::TESTING}" } else { "{strings::TEST_CONNECTION}" } }
                            if testing() { Skeleton { rows: 3 } }
                            match status() {
                                Some(Ok(t)) => rsx! { div { class: "status ok", role: "status", "{t}" } },
                                Some(Err(t)) => rsx! { div { class: "error", role: "alert", "{t}" } },
                                None => rsx! {},
                            }
                            button { class: "primary", disabled: api_key().is_empty() || no_url, onclick: on_connected, "{strings::NEXT}" }
                        }
                    },
                    Step::Models => rsx! {
                        div { class: "section-title", "{strings::PICK_MODELS}" }
                        if testing() { Skeleton { rows: 5 } }
                        if let Some(Err(t)) = status() { div { class: "error", role: "alert", "{t}" } }
                        if !models.read().is_empty() { div { class: "card-list",
                            for m in models() {
                                {
                                    let id = m.id.clone();
                                    let on = picked.read().contains(&m.id);
                                    let meta = [m.context_window.map(|c| format!("{} {c}", strings::CONTEXT_LABEL)),
                                        m.price_in.zip(m.price_out).map(|(i, o)| format!("${i:.2} / ${o:.2} per 1M"))]
                                        .into_iter().flatten().collect::<Vec<_>>().join(" · ");
                                    rsx! {
                                        button { key: "{m.id}", class: "item", role: "checkbox", "aria-checked": "{on}",
                                            onclick: move |_| { let mut s = picked.write(); if !s.remove(&id) { s.insert(id.clone()); } },
                                            span { class: if on { "box on" } else { "box" }, style: "width:22px;height:22px;border-radius:7px;border:1.5px solid var(--line);display:inline-flex;align-items:center;justify-content:center", if on { Icon { glyph: Glyph::Check } } }
                                            span { class: "grow", span { "{m.id}" } if !meta.is_empty() { span { class: "muted", "{meta}" } } }
                                        }
                                    }
                                }
                            }
                        } }
                        div { class: "form",
                            label { r#for: "provider-model", "{strings::MODEL_MANUAL}" }
                            input { id: "provider-model", value: "{manual}", oninput: move |e| manual.set(e.value()) }
                            button { class: "primary", disabled: picked.read().is_empty() && manual.read().trim().is_empty(), onclick: move |_| step.set(Step::Name), "{strings::NEXT}" }
                        }
                    },
                    Step::Name => rsx! {
                        div { class: "form",
                            label { r#for: "provider-name", "{strings::PROFILE_NAME}" }
                            input { id: "provider-name", value: "{name}", oninput: move |e| name.set(e.value()) }
                            if let Some(e) = save_error() { div { class: "error", role: "alert", "{e}" } }
                            button { class: "primary", disabled: name().trim().is_empty(), onclick: save, "{strings::SAVE}" }
                        }
                    },
                }
            } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{host, tidy};

    #[test]
    fn pasted_addresses_are_tidied() {
        assert_eq!(tidy(" api.x.ai/v1/ "), "https://api.x.ai/v1");
        assert_eq!(tidy("https://a.b/v1/chat/completions"), "https://a.b/v1");
        assert_eq!(tidy("http://10.0.0.2:8080/v1"), "http://10.0.0.2:8080/v1");
        assert_eq!(tidy("  "), "");
        assert_eq!(host("http://10.0.0.2:8080/v1"), "10.0.0.2");
    }
}
