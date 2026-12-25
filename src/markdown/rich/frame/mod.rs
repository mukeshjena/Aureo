//! Things in an answer that run: examples to try, charts, and Mermaid diagrams.

pub mod chart;
mod guard;
mod mend;
pub mod pages;

use dioxus::prelude::*;

use super::super::code_block::CodeBlock;
use super::view::{Look, Picture, LOOK};
use super::{words, Kind};
use crate::ui::components::icon::{Glyph, Icon};

/// Already small, so they are kept as they are.
pub const MERMAID: Asset = asset!(
    "/assets/vendor/mermaid.min.js",
    AssetOptions::js().with_minify(false)
);
pub const CHART: Asset = asset!(
    "/assets/vendor/chart.umd.js",
    AssetOptions::js().with_minify(false)
);

/// A block in its own frame. Its height follows what is in it, and it stands on the page like
/// everything else in the answer.
#[component]
pub fn Frame(kind: Kind, text: String) -> Element {
    let id = use_hook(|| format!("rich-{}", uuid::Uuid::new_v4().simple()));
    let mut code = use_signal(|| false);
    let doc = use_memo(use_reactive(&text, move |text| match kind {
        Kind::Widget => pages::widget(&text),
        _ => pages::library(kind == Kind::Chart, &text),
    }));
    let (class, name, lang, note) = match kind {
        Kind::Widget => ("rich widget", words::EXAMPLE, "html", words::NOT_RUN),
        Kind::Chart => ("rich chart", words::CHART, "json", words::NOT_DRAWN),
        _ => ("rich mermaid", words::DIAGRAM, "mermaid", words::NOT_DRAWN),
    };
    let source = text.clone();
    let of = id.clone();
    let open = move |_| {
        let (of, code) = (of.clone(), source.clone());
        spawn(async move {
            // The frame hands over a picture of itself each time it draws.
            let mut ev = document::eval(&format!("dioxus.send(window.aureoRich.shot('{of}'));"));
            if let Ok(src) = ev.recv::<String>().await {
                if src.starts_with("data:image/") {
                    let pics = vec![("", src.clone()), ("", src)];
                    *LOOK.write() = Some(Look::Picture(Picture::same(name, pics, code)));
                }
            }
        });
    };
    rsx! {
        figure { class,
            iframe { id: "{id}", class: "rich-frame", title: name, "sandbox": "allow-scripts allow-forms", "scrolling": "no", srcdoc: "{doc}" }
            if kind == Kind::Mermaid {
                button { class: "rich-over", "aria-label": words::OPEN, onclick: open.clone() }
            }
            if kind == Kind::Chart {
                button { class: "icon rich-corner", "aria-label": words::OPEN, title: words::OPEN, onclick: open, Icon { glyph: Glyph::DotsUp } }
            }
            // Shown by the page when the frame says that it failed.
            div { class: "rich-fail",
                p { class: "rich-note", span { "{note}" }
                    button { class: "rich-link", "aria-expanded": "{code()}", onclick: move |_| code.toggle(), if code() { "{words::HIDE_CODE}" } else { "{words::SHOW_CODE}" } }
                }
                if code() { CodeBlock { lang, text: text.clone() } }
            }
        }
    }
}
