//! Models of one provider: refresh the full list, search, switch on or off, test.

pub mod check;
mod limit_editor;
mod row;
mod tools;

use std::collections::HashMap;

use dioxus::prelude::*;

use crate::ui::components::feedback::skeleton::Skeleton;
use futures_util::future::join_all;

use crate::config::strings;
use crate::providers::errors::error_text;
use crate::providers::models::{list_models, ModelInfo};
use crate::services::models::ops;
use crate::services::profile_cfg::{probe_store, store};
use crate::services::provider_groups::{
    cap_rows, filter_rows, group_title, merge_rows, ProbeStatus, PROBE_BATCH,
};
use crate::state::session::{Nav, Sheet};
use crate::state::{now_secs, Ctx};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::page_header::PageHeader;
use limit_editor::LimitEditor;
pub use ops::delete_group;
use row::ModelRowView;
use tools::{ButtonsInfo, Tool};

/// Message under the toolbar: `true` marks a failure.
type Note = Option<(bool, String)>;

/// Full-page models manager for the provider chosen in Models & APIs.
#[component]
pub fn ProviderModelsPage(ctx: Ctx, mut page: Nav) -> Element {
    let mut version = use_signal(|| 0u32);
    let mut query = use_signal(String::new);
    let mut pages = use_signal(|| 0usize);
    let mut fetched = use_signal(Vec::<ModelInfo>::new);
    let mut loading = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut note = use_signal(Note::default);
    let mut statuses = use_signal(HashMap::<String, ProbeStatus>::new);
    let mut editing = use_signal(|| None::<String>);
    let _ = version();

    let members = (page.provider)()
        .map(|k| ops::load_group(&ctx, &k))
        .unwrap_or_default();
    let Some(tpl) = members.first().cloned() else {
        return rsx! {
            main { class: "main",
                PageHeader { title: strings::MODELS_APIS.to_string(), on_back: move |()| page.back() }
                div { class: "page", div { class: "column", p { class: "muted", "{strings::PROVIDER_MISSING}" } } }
            }
        };
    };
    let title = group_title(
        ctx.presets.get(&tpl.preset_id).map(|p| p.name.as_str()),
        &tpl.preset_id,
        &tpl.base_url,
    );
    let conn = ops::Conn::of(&ctx, &members);
    let gid = ops::group_id(&tpl);
    let stored = probe_store_load(&ctx, &gid);

    let all = merge_rows(&members, &fetched.read());
    let enabled_total = all.iter().filter(|r| r.enabled).count();
    let filtered = filter_rows(&all, &query());
    let matched = filtered.len();
    let searching = !query().trim().is_empty();
    let filtered_owned: Vec<_> = filtered.iter().map(|r| (*r).clone()).collect();
    let (shown, more) = cap_rows(filtered_owned.clone(), searching, pages());

    let refresh = {
        let (conn, ctx, members) = (conn.clone(), ctx.clone(), members.clone());
        move |_| {
            let Some(c) = conn.clone() else {
                note.set(Some((true, strings::NO_KEY_PROVIDER.to_string())));
                return;
            };
            let (ctx, members) = (ctx.clone(), members.clone());
            loading.set(true);
            note.set(None);
            spawn(async move {
                match list_models(&c.preset, &c.base_url, &c.key).await {
                    Ok((list, _)) => {
                        ops::save_list_prices(&ctx, &members, &list);
                        note.set(Some((
                            false,
                            format!("{} {}", list.len(), strings::PROVIDER_LISTED),
                        )));
                        fetched.set(list);
                    }
                    Err(e) => note.set(Some((true, error_text(&e).to_string()))),
                }
                loading.set(false);
            });
        }
    };

    let test_enabled = {
        let (conn, ctx, gid) = (conn.clone(), ctx.clone(), gid.clone());
        let ids: Vec<String> = all
            .iter()
            .filter(|r| r.enabled)
            .map(|r| r.id.clone())
            .collect();
        move |_| {
            let Some(c) = conn.clone() else {
                note.set(Some((true, strings::NO_KEY_PROVIDER.to_string())));
                return;
            };
            let (ids, ctx, gid) = (ids.clone(), ctx.clone(), gid.clone());
            busy.set(true);
            spawn(async move {
                for chunk in ids.chunks(PROBE_BATCH) {
                    for id in chunk {
                        statuses.write().insert(id.clone(), ProbeStatus::Testing);
                    }
                    let done = join_all(chunk.iter().map(|id| c.probe(id))).await;
                    let pairs: Vec<(String, ProbeStatus)> =
                        chunk.iter().cloned().zip(done).collect();
                    ops::save_probes(&ctx, &gid, &pairs);
                    for (id, st) in pairs {
                        statuses.write().insert(id, st);
                    }
                    version.set(version() + 1);
                }
                busy.set(false);
            });
        }
    };

    let bulk = {
        let (ctx, tpl, conn) = (ctx.clone(), tpl.clone(), conn.clone());
        let rows = filtered_owned;
        move |on: bool| {
            match ops::bulk(&ctx, &rows, on, &tpl, conn.as_ref()) {
                Ok(true) => note.set(Some((false, strings::ENABLE_CAP_NOTE.to_string()))),
                Ok(false) => note.set(None),
                Err(e) => note.set(Some((true, e))),
            }
            version.set(version() + 1);
        }
    };
    let (mut enable_all, mut disable_all) = (bulk.clone(), bulk);

    rsx! {
        main { class: "main",
            PageHeader { title, on_back: move |()| page.back() }
            div { class: "page", div { class: "column",
                label { class: "shelf-find msearch", Icon { glyph: Glyph::Search }
                    input { r#type: "search", autocapitalize: "off", autocomplete: "off", spellcheck: "false", "aria-label": strings::MODEL_SEARCH, placeholder: strings::MODEL_SEARCH, value: "{query}",
                        oninput: move |e| { query.set(e.value()); pages.set(0); } } }
                div { class: "mbar",
                    Tool { glyph: Glyph::Sync, name: strings::REFRESH_LIST, busy: loading(), on_press: refresh }
                    Tool { glyph: Glyph::Bolt, name: strings::TEST_ENABLED, busy: busy(), off: enabled_total == 0, on_press: test_enabled }
                    Tool { glyph: Glyph::AllOn, name: strings::ENABLE_ALL, on_press: move |()| enable_all(true) }
                    Tool { glyph: Glyph::AllOff, name: strings::DISABLE_ALL, on_press: move |()| disable_all(false) }
                    span { class: "muted mcount", "{enabled_total} {strings::COUNT_OF} {all.len()} {strings::COUNT_ON}" }
                    Tool { glyph: Glyph::Info, name: strings::MODEL_BUTTONS, on_press: move |()| page.sheet.set(Some(Sheet::ModelButtons)) }
                }
                match note() {
                    Some((true, t)) => rsx! { div { class: "error", role: "alert", "{t}" } },
                    Some((false, t)) => rsx! { div { class: "status ok", role: "status", "{t}" } },
                    None => rsx! {},
                }
                if loading() && matched == 0 {
                    Skeleton { rows: 6 }
                } else if matched == 0 {
                    p { class: "muted", "{strings::NO_MODELS_MATCH}" }
                }
                div { class: "card-list",
                    for r in shown {
                        {
                            let saved = stored.get(&r.id);
                            let status = statuses.read().get(&r.id).copied()
                                .or_else(|| saved.map(probe_store::decode))
                                .unwrap_or(ProbeStatus::Untested);
                            let age = saved.map(|p| age_label(p.ts)).unwrap_or_default();
                            let on_limit = {
                                let pid = r.profile_id.clone();
                                move |()| match &pid {
                                    Some(id) => editing.set(if editing().as_ref() == Some(id) { None } else { Some(id.clone()) }),
                                    None => note.set(Some((true, strings::LIMIT_NO_PROFILE.to_string()))),
                                }
                            };
                            let on_toggle = {
                                let (ctx, tpl, conn, row) = (ctx.clone(), tpl.clone(), conn.clone(), r.clone());
                                move |on: bool| {
                                    if let Err(e) = ops::toggle(&ctx, &row, on, &tpl, conn.as_ref()) {
                                        note.set(Some((true, e)));
                                    }
                                    version.set(version() + 1);
                                }
                            };
                            let on_test = {
                                let (conn, id, ctx, gid) = (conn.clone(), r.id.clone(), ctx.clone(), gid.clone());
                                move |()| {
                                    let Some(c) = conn.clone() else {
                                        note.set(Some((true, strings::NO_KEY_PROVIDER.to_string())));
                                        return;
                                    };
                                    let (id, ctx, gid) = (id.clone(), ctx.clone(), gid.clone());
                                    statuses.write().insert(id.clone(), ProbeStatus::Testing);
                                    spawn(async move {
                                        let st = c.probe(&id).await;
                                        ops::save_probes(&ctx, &gid, &[(id.clone(), st)]);
                                        statuses.write().insert(id, st);
                                        version.set(version() + 1);
                                    });
                                }
                            };
                            let open = r.profile_id.clone().filter(|p| editing().as_ref() == Some(p));
                            rsx! {
                                ModelRowView { key: "{r.id}", id: r.id.clone(), enabled: r.enabled, status, age, on_limit, on_toggle, on_test }
                                if let Some(pid) = open {
                                    LimitEditor { key: "lim-{pid}", ctx: ctx.clone(), profile_id: pid, on_done: move |()| editing.set(None) }
                                }
                            }
                        }
                    }
                }
                if more && !searching {
                    button { class: "outline wide", onclick: move |_| pages.set(pages() + 1), "{strings::SHOW_MORE}" }
                }
            } }
            if (page.sheet)() == Some(Sheet::ModelButtons) { ButtonsInfo { page } }
        }
    }
}

fn probe_store_load(ctx: &Ctx, group: &str) -> HashMap<String, probe_store::StoredProbe> {
    store::load_probes(&ctx.db, &ctx.owner_id, group)
}

/// "tested 5 min ago" for a stored test time.
fn age_label(ts: i64) -> String {
    let m = probe_store::age_minutes(ts, now_secs());
    probe_store::age_text(
        m,
        strings::TESTED_PREFIX,
        strings::TESTED_NOW,
        [
            strings::TESTED_MIN_AGO,
            strings::TESTED_HOURS_AGO,
            strings::TESTED_DAYS_AGO,
        ],
    )
}
