//! How full a model's memory is, and with what.

use dioxus::prelude::*;

use crate::config::work_strings as text;

/// "1,234,567".
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A bar with one part for each kind of content, and the numbers under it. `parts` holds the
/// name and the tokens of each.
#[component]
pub fn ContextGauge(parts: Vec<(String, u64)>, window: u64, children: Element) -> Element {
    let used: u64 = parts.iter().map(|p| p.1).sum();
    let window = window.max(1);
    let percent = (used * 100 / window).min(100);
    let free = window.saturating_sub(used);
    let share = |n: u64| n as f64 * 100.0 / used.max(window) as f64;
    rsx! {
        div { class: "ctx",
            div { class: "ctx-top", strong { "{percent}%" } span { class: "muted", "{grouped(used)} {text::CONTEXT_OF} {grouped(window)} {text::CONTEXT_WORDS}" } }
            div { class: "ctx-bar", role: "progressbar", "aria-valuenow": "{percent}",
                for (i, (name, n)) in parts.iter().enumerate() { i { key: "{name}", class: "part-{i}", style: "width: {share(*n):.2}%" } }
            }
            ul { class: "ctx-parts",
                for (i, (name, n)) in parts.iter().enumerate() { li { key: "{name}", i { class: "part-{i}" } span { "{name}" } b { "{grouped(*n)}" } } }
                li { i { class: "part-free" } span { "{text::CONTEXT_FREE}" } b { "{grouped(free)}" } }
            }
            p { class: "muted", "{text::CONTEXT_WHAT}" }
            {children}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::grouped;

    #[test]
    fn long_numbers_are_grouped() {
        assert_eq!(
            (grouped(12), grouped(1234), grouped(1_000_000)),
            ("12".into(), "1,234".into(), "1,000,000".into())
        );
    }
}
