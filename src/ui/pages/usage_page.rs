//! Token and cost totals per profile, from local records.

use dioxus::prelude::*;

use crate::config::strings;
use crate::services::profile_cfg::{limits::chat_costs, store};
use crate::state::session::Nav;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::profiles;
use crate::storage::repos::usage::{chat_tokens, totals_since, UsageRow};
use crate::ui::components::feedback::context::grouped;
use crate::ui::components::page_header::PageHeader;

const DAY_SECS: i64 = 86_400;

fn many(n: i64) -> String {
    grouped(n.try_into().unwrap_or(0))
}

/// The model on its own line, with where it comes from under it.
fn name(full: &str) -> Element {
    let (from, model) = full.split_once(" · ").unwrap_or(("", full));
    rsx! {
        span { class: "uname", span { "{model}" } if !from.is_empty() { small { class: "muted", "{from}" } } }
    }
}

fn section(title: &str, rows: &[UsageRow]) -> Element {
    rsx! {
        div { class: "section-title", "{title}" }
        if rows.is_empty() {
            p { class: "muted", "{strings::USAGE_EMPTY}" }
        } else {
            div { class: "card-list",
                for r in rows {
                    div { class: "item usage-line",
                        {name(&r.profile_name)}
                        span { class: "totals",
                        span { class: "tok-in", title: strings::IN_WORD, "aria-label": "{r.tokens_in} {strings::IN_WORD}", "\u{2193} {many(r.tokens_in)}" }
                        span { class: "tok-out", title: strings::OUT_WORD, "aria-label": "{r.tokens_out} {strings::OUT_WORD}", "\u{2191} {many(r.tokens_out)}" }
                        if let Some(c) = r.cost { small { class: "muted", "${c:.4}" } }
                        }
                    }
                }
            }
        }
    }
}

/// Usage page.
#[component]
pub fn UsagePage(ctx: Ctx, mut page: Nav) -> Element {
    let now = now_secs();
    let load =
        |days: i64| totals_since(&ctx.db, &ctx.owner_id, now - days * DAY_SECS).unwrap_or_default();
    let (today, week, month) = (load(1), load(7), load(30));
    let cfgs: std::collections::HashMap<_, _> = profiles::list(&ctx.db, &ctx.owner_id)
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            let c = store::load(&ctx.db, &ctx.owner_id, &p.id);
            (p.id, c)
        })
        .collect();
    let rows = chat_tokens(&ctx.db, &ctx.owner_id, 200).unwrap_or_default();
    let chat_rows = chat_costs(&rows, &cfgs);
    rsx! {
        main { class: "main",
            PageHeader { title: strings::USAGE_TITLE.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column",
                {section(strings::USAGE_TODAY, &today)}
                {section(strings::USAGE_7D, &week)}
                {section(strings::USAGE_30D, &month)}
                if !chat_rows.is_empty() {
                    div { class: "section-title", "{strings::USAGE_CHAT_COST}" }
                    div { class: "card-list",
                        for (title, c) in chat_rows {
                            div { class: "item",
                                span { class: "grow",
                                    span { "{title}" }
                                    span { class: "muted", "${c:.4}" }
                                }
                            }
                        }
                    }
                }
                p { class: "muted", style: "margin-top: var(--s4)", "{strings::USAGE_NOTE}" }
            } }
        }
    }
}
