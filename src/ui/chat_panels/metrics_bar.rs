//! Live generation metrics.

use dioxus::prelude::*;

use crate::config::strings;

/// Snapshot shown while a reply streams.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Live {
    pub tokens: u32,
    pub tok_per_sec: f64,
    pub elapsed_secs: u64,
    pub eta_secs: Option<f64>,
}

const MIN_TOKENS_FOR_RATE: u32 = 12;
const MAX_SHOWN_ETA_SECS: f64 = 600.0;

/// One flat line of live figures.
#[component]
pub fn MetricsBar(live: Live) -> Element {
    // Early figures are noise (a long first-token wait makes them absurd).
    let steady = live.tokens >= MIN_TOKENS_FOR_RATE;
    let eta = live
        .eta_secs
        .filter(|e| steady && *e <= MAX_SHOWN_ETA_SECS)
        .map(|e| format!(" · ~{:.0} s {}", e, strings::LEFT_WORD))
        .unwrap_or_default();
    let speed = if steady && live.tok_per_sec >= 0.5 {
        format!(" · {:.1} tok/s", live.tok_per_sec)
    } else {
        String::new()
    };
    rsx! {
        div { class: "metrics muted", role: "status",
            "{strings::GENERATING} · {live.tokens} {strings::TOKENS_WORD}{speed} · {live.elapsed_secs} s{eta}"
        }
    }
}
