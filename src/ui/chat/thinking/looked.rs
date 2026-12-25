//! Web searches in a reply: which sites were looked at, while it happens and afterwards.

use dioxus::prelude::*;

use crate::config::{strings, work_strings};
use crate::online::content::site;
use crate::online::web::{is_page, sites, Look, Looking};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::Mark;

/// Site labels in view before "N more".
const LABELS: usize = 6;

/// The whole name of a site, as its address has it.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

/// Where a site's icon comes from; nothing for addresses of this device or network.
fn icon_of(url: &str) -> Option<String> {
    let host = host(url);
    let letters = host.rsplit('.').next()?.chars().any(char::is_alphabetic);
    let public = host.contains('.') && letters && !host.contains([':', '@']);
    public.then(|| format!("https://icons.duckduckgo.com/ip3/{host}.ico"))
}

/// A site's icon. Its first letter stands in until the icon is there, or when it has none.
#[component]
pub fn SiteIcon(url: String) -> Element {
    let mut there = use_signal(|| false);
    let letter = site(&url)
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string());
    rsx! {
        span { class: if there() { "site-icon there" } else { "site-icon" }, "aria-hidden": "true",
            if !there() { {letter.unwrap_or_default()} }
            if let Some(src) = icon_of(&url) {
                img { key: "{src}", src: "{src}", alt: "", onload: move |_| there.set(true) }
            }
        }
    }
}

/// Up to three icons lying over each other.
#[component]
pub fn IconStack(urls: Vec<String>) -> Element {
    rsx! {
        span { class: "icon-stack",
            for url in urls.into_iter().take(3) { SiteIcon { key: "{url}", url } }
        }
    }
}

pub fn websites(n: usize) -> String {
    let word = if n == 1 {
        strings::WEBSITE
    } else {
        strings::WEBSITES
    };
    format!("{n} {word}")
}

/// The sites as small labels beside a line.
#[component]
pub fn Sites(urls: Vec<String>) -> Element {
    let mut all = use_signal(|| false);
    // One label is not worth hiding.
    let cut = if all() || urls.len() <= LABELS + 1 {
        urls.len()
    } else {
        LABELS
    };
    let rest = urls[cut..].to_vec();
    rsx! {
        div { class: "site-labels",
            for url in urls[..cut].iter().cloned() {
                a { key: "{url}", class: "site-label", href: "{url}", target: "_blank", rel: "noopener noreferrer",
                    SiteIcon { url: url.clone() } span { "{host(&url)}" }
                }
            }
            if !rest.is_empty() {
                button { class: "site-label", onclick: move |_| all.set(true),
                    IconStack { urls: rest.clone() } span { "{rest.len()} {strings::MORE_SITES}" }
                }
            }
        }
    }
}

/// One search that is done. A tap shows what was searched for, and where.
#[component]
fn Line(look: Look) -> Element {
    let mut open = use_signal(|| false);
    let urls = look.sites();
    let (verb, rest) = match (urls.len(), is_page(&look.query)) {
        (0, _) => (strings::FOUND_NOTHING_FOR, look.query.clone()),
        (_, true) => (strings::READ_PAGE, site(&look.query).to_string()),
        (n, false) => (strings::SEARCHED, websites(n)),
    };
    let first = urls.first().cloned();
    let unfolds = first.is_some();
    rsx! {
        div { class: "look",
            button { class: "look-line", disabled: !unfolds, "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                match first {
                    Some(url) => rsx! { SiteIcon { url } },
                    None => rsx! { span { class: "site-icon bare", Icon { glyph: Glyph::Globe } } },
                }
                span { class: "look-words", "{verb} {rest}" if look.limited { span { class: "look-limited", title: work_strings::SEARCH_LIMITED_HINT, " \u{b7} {work_strings::SEARCH_LIMITED}" } } }
                if unfolds { span { class: "look-turn", Icon { glyph: Glyph::Chevron } } }
            }
            if open() {
                div { class: "look-more",
                    if !is_page(&look.query) { p { class: "look-query", Icon { glyph: Glyph::Search } "{look.query}" } }
                    Sites { urls }
                    if look.limited { p { class: "look-query", "{work_strings::SEARCH_LIMITED_HINT}" } }
                }
            }
        }
    }
}

/// Searches made one after the other, a line for each.
#[component]
pub fn Looks(looks: Vec<Look>) -> Element {
    rsx! {
        div { class: "looks", for (i, look) in looks.into_iter().enumerate() { Line { key: "{i}", look } } }
    }
}

/// The search that goes on now.
#[component]
pub fn LookingLine(now: Looking) -> Element {
    let urls = sites(now.urls.iter().map(String::as_str));
    let page = is_page(&now.query);
    let (verb, rest) = match (page, urls.len()) {
        (true, _) => (strings::READING, site(&now.query).to_string()),
        (_, 0) => (strings::SEARCHING, strings::THE_WEB.to_string()),
        (_, n) => (strings::SEARCHING, websites(n)),
    };
    rsx! {
        div { class: "looks", div { class: "look going", role: "status",
            div { class: "look-line",
                match urls.first().cloned() {
                    Some(url) => rsx! { SiteIcon { url } },
                    None => rsx! { Mark { live: true } },
                }
                span { class: "look-words", span { class: "look-now", "{verb}" } " {rest}" }
            }
            if !page && (!urls.is_empty() || !now.query.is_empty()) {
                div { class: "look-more",
                    p { class: "look-query", Icon { glyph: Glyph::Search } "{now.query}" }
                    Sites { urls }
                }
            }
        } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_asked_only_for_public_sites() {
        assert_eq!(host("https://www.npmjs.com/x?y"), "www.npmjs.com");
        assert!(icon_of("https://github.com/a").is_some_and(|u| u.ends_with("/github.com.ico")));
        for own in [
            "http://localhost/",
            "http://192.168.1.4/",
            "http://a.b:8080/",
            "http://me@a.b",
        ] {
            assert_eq!(icon_of(own), None, "{own}");
        }
        assert_eq!(
            (websites(1), websites(2)),
            ("1 website".into(), "2 websites".into())
        );
    }
}
