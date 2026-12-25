//! Long text the person sent, folded so the conversation stays in view.

use dioxus::prelude::*;

use crate::config::strings;

/// Lines shown before the rest is folded; the style sheet cuts there.
const LINES: usize = 12;
/// Letters in a line of a phone.
const PER_LINE: usize = 38;

/// Lines a text takes on a phone, counted no further than needed.
fn lines(text: &str) -> usize {
    text.lines()
        .map(|l| l.chars().count().div_ceil(PER_LINE).max(1))
        .take(LINES + 2)
        .sum()
}

/// Shows `text`, with a button for the rest when it is long. How many lines there are depends on
/// the width of the page, so the page is asked once it is drawn.
#[component]
pub fn Folded(text: String) -> Element {
    let mut open = use_signal(|| false);
    let long = lines(&text) > LINES;
    let mut cut = use_signal(|| long);
    if !long {
        return rsx! { "{text}" };
    }
    let label = if open() {
        strings::SHOW_LESS
    } else {
        strings::SHOW_MORE
    };
    rsx! {
        div { class: if open() { "fold-text open" } else { "fold-text" },
            onmounted: move |e| async move {
                if let (Ok(all), Ok(seen)) = (e.get_scroll_size().await, e.get_client_rect().await) {
                    cut.set(all.height > seen.height() + 4.0);
                }
            },
            "{text}"
        }
        if cut() {
            button { class: "unfold", "aria-expanded": "{open()}", onclick: move |e| { e.stop_propagation(); open.toggle(); }, "{label}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_long_text_is_folded() {
        assert!(lines("short") <= LINES);
        assert!(lines(&"\u{e9}".repeat(PER_LINE * LINES)) <= LINES);
        assert!(lines(&"\u{e9}".repeat(PER_LINE * LINES + 1)) > LINES);
        assert!(lines(&"line\n".repeat(LINES)) <= LINES);
        assert!(lines(&"\n".repeat(LINES + 1)) > LINES);
    }
}
