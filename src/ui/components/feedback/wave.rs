//! A wavy line across the conversation with a few words in it: the history was compacted, or
//! another model took over.

use dioxus::prelude::*;

use crate::config::strings;
use crate::ui::components::icon::{Glyph, Icon};

/// 351204 as "351k", 8240 as "8.2k".
pub fn short(tokens: u64) -> String {
    match tokens {
        0..=999 => tokens.to_string(),
        1_000..=9_999 => format!("{:.1}k", tokens as f64 / 1_000.0),
        10_000..=999_999 => format!("{}k", (tokens + 500) / 1_000),
        _ => format!("{:.1}M", tokens as f64 / 1_000_000.0),
    }
}

/// "Compacted · auto · 351k → 12k tokens".
pub fn compacted_line(auto: bool, from: u64, to: u64) -> String {
    let mut line = strings::COMPACTED.to_string();
    if auto {
        line.push_str(" \u{b7} ");
        line.push_str(strings::COMPACTED_AUTO);
    }
    if from > to {
        line.push_str(&format!(
            " \u{b7} {} \u{2192} {} {}",
            short(from),
            short(to),
            strings::TOKENS
        ));
    }
    line
}

/// The line. With `children` it opens to show them.
#[component]
pub fn Wave(text: String, #[props(default)] opens: bool, children: Element) -> Element {
    let mut open = use_signal(|| false);
    if !opens {
        return rsx! { div { class: "wave", role: "note", i {} span { "{text}" } i {} } };
    }
    rsx! {
        button { class: if open() { "wave open" } else { "wave" }, "aria-expanded": "{open()}", onclick: move |_| open.set(!open()),
            i {} span { "{text}" Icon { glyph: Glyph::ChevronDown } } i {}
        }
        if open() { div { class: "wave-body", {children} } }
    }
}

/// What compacting left: how much it freed, and the summary that stands for the rest.
#[component]
pub fn CompactedWave(auto: bool, from: u64, to: u64, summary: String) -> Element {
    rsx! {
        Wave { text: compacted_line(auto, from, to), opens: !summary.trim().is_empty(),
            if from > to { p { class: "muted", "{strings::COMPACT_FREED} {short(from - to)} {strings::TOKENS}. {strings::COMPACT_KEPT}" } }
            crate::markdown::Markdown { text: summary }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_says_how_much_was_freed() {
        assert_eq!(
            compacted_line(true, 351_204, 8_240),
            "Compacted \u{b7} auto \u{b7} 351k \u{2192} 8.2k tokens"
        );
        assert_eq!(compacted_line(false, 0, 0), "Compacted");
        assert_eq!(short(999), "999");
        assert_eq!(short(1_250_000), "1.2M");
    }
}
