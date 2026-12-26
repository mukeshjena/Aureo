//! Version, device and where data lives.

use dioxus::prelude::*;

use crate::config::{strings, terminal_strings};
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::ui::components::page_header::PageHeader;

/// About page.
#[component]
pub fn AboutPage(ctx: Ctx, mut page: Nav) -> Element {
    let device = ctx.platform.device_name().unwrap_or_else(|| "—".into());
    rsx! {
        main { class: "main",
            PageHeader { title: strings::ABOUT.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column",
                div { class: "card-list",
                    div { class: "item stack", span { class: "muted", "{strings::VERSION}" } span { "{env!(\"CARGO_PKG_VERSION\")}" } }
                    div { class: "item stack", span { class: "muted", "{strings::DEVICE}" } span { "{device}" } }
                }
                super::upkeep::Upkeep { ctx: ctx.clone() }
                p { class: "muted small pad", "{strings::STORAGE_NOTE}" }
                div { class: "section-title", "{terminal_strings::OPEN_SOURCE}" }
                div { class: "card-list",
                    for (name, licence, url) in terminal_strings::OPEN_SOURCE_LIST {
                        button { key: "{name}", class: "item stack", onclick: move |_| crate::ui::open_outside(url), span { "{name}" } span { class: "muted", "{licence}" } }
                    }
                }
            } }
        }
    }
}
