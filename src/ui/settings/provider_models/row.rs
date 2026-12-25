//! One model line: id, status pill, switch.

use dioxus::prelude::*;

use crate::config::strings;
use crate::providers::errors::ErrorClass;
use crate::services::provider_groups::{seconds_text, ProbeStatus};

/// Label and style class of a status pill.
pub fn pill_parts(s: ProbeStatus) -> (String, &'static str) {
    match s {
        ProbeStatus::Untested => (strings::ST_UNTESTED.to_string(), "pill dim"),
        ProbeStatus::Testing => (strings::TESTING.to_string(), "pill dim"),
        ProbeStatus::Working(ms) => (
            format!("{} {}", strings::ST_WORKING, seconds_text(ms)),
            "pill",
        ),
        ProbeStatus::Failed(c) => {
            let text = match c {
                ErrorClass::Quota => strings::ST_QUOTA,
                ErrorClass::RateLimit => strings::ST_RATE,
                ErrorClass::Auth => strings::ST_AUTH,
                ErrorClass::Server => strings::ST_SERVER,
                ErrorClass::TooLarge | ErrorClass::Other => strings::ST_OTHER,
            };
            (text.to_string(), "pill warn")
        }
    }
}

/// A model: its id over the test result and limit, with the on switch. Tapping the result tests it.
#[component]
pub fn ModelRowView(
    id: String,
    enabled: bool,
    status: ProbeStatus,
    age: String,
    on_limit: EventHandler<()>,
    on_toggle: EventHandler<bool>,
    on_test: EventHandler<()>,
) -> Element {
    let (text, class) = pill_parts(status);
    rsx! {
        div { class: "item mrow",
            div { class: "mmain",
                span { class: "mid", "{id}" }
                div { class: "mmeta",
                    button { class: "{class} mpill", disabled: status == ProbeStatus::Testing,
                        "aria-label": "{strings::TEST_CONNECTION} {id}", onclick: move |_| on_test.call(()), "{text}" }
                    button { class: "mlimit", onclick: move |_| on_limit.call(()), "{strings::LIMIT_BTN}" }
                    if !age.is_empty() { span { class: "muted mage", "{age}" } }
                }
            }
            button { class: "mswitch", role: "switch", "aria-checked": "{enabled}", "aria-label": "{id}",
                onclick: move |_| on_toggle.call(!enabled),
                span { class: if enabled { "switch on" } else { "switch" }, i {} }
            }
        }
    }
}
