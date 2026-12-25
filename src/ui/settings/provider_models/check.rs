//! The panel that refreshes the models of all providers at once.

use dioxus::prelude::*;

use crate::config::work_strings as text;
use crate::services::models::check::{self, far_text, found_text, Check, Row, State, CHECK};
use crate::state::session::{Nav, Page};
use crate::state::Ctx;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::{Group, SideFrame};

/// The page is drawn anew this often at most; hundreds of answers may arrive in a second.
const DRAWN: std::time::Duration = std::time::Duration::from_millis(200);

/// Follows a check for the whole app, so it goes on whichever page is open.
pub fn use_check() {
    use_future(|| async {
        let mut news = check::news();
        loop {
            let now = news.borrow_and_update().clone();
            if *CHECK.peek() != now {
                *CHECK.write() = now;
            }
            tokio::time::sleep(DRAWN).await;
            if news.changed().await.is_err() {
                return;
            }
        }
    });
}

/// Begins a refresh, and shows how far it is and what it found.
#[component]
pub fn ModelsPanel(ctx: Ctx, page: Nav) -> Element {
    let c_last = ctx.clone();
    use_hook(move || check::recall(&c_last));
    let now = CHECK();
    let (c_begin, c_stop) = (ctx.clone(), ctx.clone());
    rsx! {
        SideFrame { page, title: text::ALL_MODELS.to_string(),
            div { class: "check",
                if now.running {
                    Bar { now: now.clone() }
                    p { class: "muted", "{text::CHECK_LEAVE}" }
                    button { class: "link-btn quiet", onclick: move |_| check::stop(&c_stop), "{text::CHECK_STOP}" }
                } else {
                    button { class: "primary check-go", onclick: move |_| check::begin(&c_begin), "{text::ALL_MODELS}" }
                    p { class: "muted", "{text::ALL_MODELS_HINT}" }
                    if now.ended > 0 {
                        div { class: "check-end", role: "status",
                            Icon { glyph: Glyph::Check }
                            span { strong { if now.rows.is_empty() { "{text::CHECK_NONE}" } else { "{found_text(&now)}" } } small { class: "muted", "{super::age_label(now.ended)}" } }
                        }
                        if now.stopped { p { class: "muted", "{text::CHECK_STOPPED}" } }
                    }
                }
                if !now.rows.is_empty() {
                    Group { title: text::CHECK_PROVIDERS.to_string(), glyph: Glyph::Server, start_open: true,
                        for r in now.rows.iter().cloned() { Provider { key: "{r.key:?}", page, row: r } }
                    }
                }
            }
        }
    }
}

/// The whole check as one bar.
#[component]
fn Bar(now: Check) -> Element {
    let (done, all) = now.far();
    // The end is not known before every provider has told what it has.
    let share = if now.listed() {
        (done * 100).checked_div(all).unwrap_or(0)
    } else {
        0
    };
    rsx! {
        div { class: "check-now", role: "status",
            div { class: "check-line", strong { "{text::CHECKING_MODELS}" } if now.listed() { span { "{share}%" } } }
            progress { max: "{all.max(1)}", value: "{done}", "aria-label": text::CHECKING_MODELS }
            small { class: "muted", "{far_text(&now)}" }
        }
    }
}

/// One provider; a tap opens its models.
#[component]
fn Provider(page: Nav, row: Row) -> Element {
    let mut nav = page;
    let done = row.done();
    let said = match row.state {
        State::Waiting => text::CHECK_WAITING.to_string(),
        State::Listing => text::CHECK_LISTING.to_string(),
        State::Testing => format!(
            "{done} {} {} \u{b7} {} {}",
            text::CHECK_OF,
            row.total,
            row.on,
            text::CHECK_WORKING
        ),
        State::Done => format!(
            "{} {} {} {}",
            row.on,
            text::CHECK_OF,
            row.total,
            text::CHECK_WORKING
        ),
        State::Away => text::CHECK_AWAY.to_string(),
        State::Limited => format!(
            "{} {} \u{b7} {}",
            row.on,
            text::CHECK_WORKING,
            text::CHECK_LIMITED
        ),
        State::NoKey => text::CHECK_NO_KEY.to_string(),
    };
    let key = row.key.clone();
    let on_open = move |_| {
        nav.sheet.set(None);
        nav.provider.set(Some(key.clone()));
        nav.set(Page::ProviderModels);
    };
    rsx! {
        button { class: "check-row", onclick: on_open,
            span { class: "check-text", strong { "{row.name}" } small { class: if matches!(row.state, State::Away | State::Limited | State::NoKey) { "warn" } else { "muted" }, "{said}" }
                if row.state == State::Testing { progress { max: "{row.total.max(1)}", value: "{done}", "aria-label": "{row.name}" } }
            }
            if row.state.over() { Icon { glyph: Glyph::Chevron } }
            else if row.state != State::Waiting { i { class: "spin" } }
        }
    }
}
