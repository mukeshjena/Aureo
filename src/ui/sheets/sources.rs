//! Where a searched answer came from, as compact rows in a popup.

use dioxus::prelude::*;

use super::SheetFrame;
use crate::config::strings;
use crate::online::content::site;
use crate::state::session::Nav;
use crate::ui::chat::thinking::looked::SiteIcon;

#[component]
pub fn SourcesSheet(page: Nav, sources: Vec<(String, String)>) -> Element {
    // Several searches can find the same page.
    let mut seen = std::collections::HashSet::new();
    let sources: Vec<_> = sources
        .into_iter()
        .filter(|s| seen.insert(s.1.clone()))
        .collect();
    rsx! {
        SheetFrame { page, title: strings::SOURCES.to_string(), form: true,
            div { class: "source-list",
                for (i, (title, url)) in sources.into_iter().enumerate() {
                    a { key: "{i}", href: "{url}", target: "_blank", rel: "noopener noreferrer",
                        span { class: "from", SiteIcon { url: url.clone() } "{site(&url)}" }
                        span { class: "title", "{title}" }
                        span { class: "url", "{url}" }
                    }
                }
            }
        }
    }
}
