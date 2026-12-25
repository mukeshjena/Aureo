//! The longer answer, and the pages it comes from. What is spoken stands above it.

use dioxus::prelude::*;

use crate::config::pilot_strings as text;
use crate::markdown::render::Markdown;
use crate::ui::chat::thinking::looked::Sites;

/// The answer without a list of bare links at its end: the pages stand below it anyway.
fn without_list(written: &str) -> &str {
    let mut rest = written.trim_end();
    loop {
        let (before, last) = rest.rsplit_once('\n').unwrap_or(("", rest));
        let line = last.trim().trim_start_matches(['-', '*', ' ']);
        let link = line.starts_with('[') && line.ends_with(')') && line.contains("](http");
        let heading = line.trim_matches(['*', '#', ':', ' ']);
        let titled = rest.len() < written.trim_end().len() && heading == "Sources";
        // An answer that is nothing but links stays.
        if before.trim().is_empty() || !(link || titled) {
            return rest;
        }
        rest = before.trim_end();
    }
}

#[component]
pub fn Answer(written: String, sources: Vec<(String, String)>) -> Element {
    let urls: Vec<String> = sources.into_iter().map(|s| s.1).collect();
    let written = match urls.is_empty() {
        true => written,
        false => without_list(&written).to_string(),
    };
    rsx! {
        if !written.trim().is_empty() {
            div { class: "pilot-answer body", Markdown { text: written } }
        }
        if !urls.is_empty() {
            div { class: "pilot-sources", role: "group", "aria-label": text::SOURCES, Sites { urls } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::without_list;

    #[test]
    fn links_at_the_end_are_not_shown_twice() {
        let a = "Drink enough.\n\n**Sources:**\n- [A](https://a.b)\n[C](https://c.d)\n";
        assert_eq!(without_list(a), "Drink enough.");
        let inside = "See [A](https://a.b) for more";
        assert_eq!(without_list(inside), inside);
        assert_eq!(without_list("[A](https://a.b)"), "[A](https://a.b)");
    }
}
