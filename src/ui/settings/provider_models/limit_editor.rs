//! Inline editor under a model row: optional cap per period and optional prices.

use dioxus::prelude::*;

use crate::config::strings;
use crate::services::profile_cfg::limits::{amount_text, parse_amount, CapKind, Period};
use crate::services::profile_cfg::store;
use crate::state::Ctx;
use crate::storage::repos::profiles;
use crate::ui::chat_panels::model_panel::EffortPicker;

/// Cap and price fields of one saved model.
#[component]
pub fn LimitEditor(ctx: Ctx, profile_id: String, on_done: EventHandler<()>) -> Element {
    let start = store::load(&ctx.db, &ctx.owner_id, &profile_id);
    let mut cap = use_signal(|| amount_text(start.cap));
    let mut money = use_signal(|| start.kind == CapKind::Money);
    let mut period = use_signal(|| start.period.code().to_string());
    let mut pin = use_signal(|| amount_text(start.price_in));
    let mut pout = use_signal(|| amount_text(start.price_out));
    let levels = use_signal(|| 0u32);
    let saved = profiles::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    let model = saved.into_iter().find(|p| p.id == profile_id);
    let mut note = use_signal(|| None::<(bool, String)>);
    let store_ctx = ctx.clone();
    let save = move |_| {
        let (Ok(c), Ok(i), Ok(o)) = (
            parse_amount(&cap()),
            parse_amount(&pin()),
            parse_amount(&pout()),
        ) else {
            note.set(Some((true, strings::LIMIT_BAD_NUMBER.to_string())));
            return;
        };
        let mut cfg = store::load(&store_ctx.db, &store_ctx.owner_id, &profile_id);
        cfg.cap = c.filter(|v| *v > 0.0);
        cfg.kind = if money() {
            CapKind::Money
        } else {
            CapKind::Tokens
        };
        cfg.period = Period::from_code(&period());
        cfg.price_in = i;
        cfg.price_out = o;
        match store::save(&store_ctx.db, &store_ctx.owner_id, &profile_id, &cfg) {
            Ok(()) => {
                note.set(Some((false, strings::LIMIT_SAVED.to_string())));
                on_done.call(());
            }
            Err(e) => note.set(Some((true, e.to_string()))),
        }
    };
    let periods = [
        ("day", strings::LIMIT_DAY),
        ("week", strings::LIMIT_WEEK),
        ("month", strings::LIMIT_MONTH),
    ];
    let kinds = [(false, strings::LIMIT_TOKENS), (true, strings::LIMIT_MONEY)];
    rsx! {
        div { class: "limit-editor",
            if let Some(profile) = model {
                EffortPicker { ctx: ctx.clone(), profile, version: levels }
            }
            span { class: "le-label", "{strings::LIMIT_CAP}" }
            input { inputmode: "decimal", value: "{cap}", placeholder: strings::LIMIT_CAP_HINT, "aria-label": strings::LIMIT_CAP,
                oninput: move |e| cap.set(e.value()) }
            div { class: "seg", role: "group",
                for (value, label) in kinds {
                    button { key: "{label}", "aria-pressed": "{money() == value}", onclick: move |_| money.set(value), "{label}" }
                }
            }
            div { class: "seg", role: "group",
                for (code, label) in periods {
                    button { key: "{code}", "aria-pressed": "{period() == code}", onclick: move |_| period.set(code.to_string()), "{label}" }
                }
            }
            span { class: "le-label", "{strings::LIMIT_PRICES}" }
            div { class: "le-prices",
                input { inputmode: "decimal", value: "{pin}", placeholder: strings::PRICE_IN, "aria-label": strings::LIMIT_PRICE_IN,
                    oninput: move |e| pin.set(e.value()) }
                input { inputmode: "decimal", value: "{pout}", placeholder: strings::PRICE_OUT, "aria-label": strings::LIMIT_PRICE_OUT,
                    oninput: move |e| pout.set(e.value()) }
            }
            span { class: "le-hint", "{strings::LIMIT_PRICE_HINT}" }
            match note() {
                Some((true, t)) => rsx! { div { class: "error", role: "alert", "{t}" } },
                Some((false, t)) => rsx! { div { class: "status ok", role: "status", "{t}" } },
                None => rsx! {},
            }
            button { class: "primary le-save", onclick: save, "{strings::LIMIT_SAVE}" }
        }
    }
}
