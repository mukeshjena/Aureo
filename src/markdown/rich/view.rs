//! The full screen for pictures, pages and files of a conversation. It stands above everything,
//! so it is drawn once at the root of the app; Back and Escape close it.

use dioxus::prelude::*;

use super::super::code_block::copy_to_clipboard;
use super::svg::Drawing;
use super::words;
use crate::config::strings;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::{action, Popup};

/// A picture as images, of which the style of the page shows the one that fits.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub name: String,
    /// Class and address of each image.
    pub images: Vec<(&'static str, String)>,
    pub code: String,
}

impl Picture {
    /// A drawing in both themes, and with two of them for wide and narrow pages.
    pub fn new(drawings: &[Drawing], code: String) -> Self {
        Self {
            name: drawings.first().map(|d| d.alt.clone()).unwrap_or_default(),
            images: images(drawings)
                .into_iter()
                .map(|(c, d, t)| (c, d.src[t].clone()))
                .collect(),
            code,
        }
    }

    /// One image for both themes.
    pub fn same(name: &str, pics: Vec<(&'static str, String)>, code: String) -> Self {
        Self {
            name: name.to_string(),
            images: pics.into_iter().take(1).collect(),
            code,
        }
    }
}

/// The class, drawing and theme of every image a picture is made of.
pub fn images(drawings: &[Drawing]) -> Vec<(&'static str, &Drawing, usize)> {
    let class = |d: usize, t: usize| match (drawings.len() > 1, d, t) {
        (false, _, 0) => "by-day",
        (false, _, _) => "by-night",
        (true, 0, 0) => "wide by-day",
        (true, 0, _) => "wide by-night",
        (true, _, 0) => "narrow by-day",
        (true, _, _) => "narrow by-night",
    };
    let all = drawings.iter().enumerate();
    all.flat_map(|(i, d)| [0, 1].map(|t| (class(i, t), d, t)))
        .collect()
}

/// What the full screen shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Look {
    Picture(Picture),
    /// A page that runs, by its title and source.
    Page(String, String),
    /// A file the person sent, by its name and content.
    File(String, String),
}

pub static LOOK: GlobalSignal<Option<Look>> = Signal::global(|| None);

/// Opens a page on the full screen.
pub fn run_page(source: &str) {
    let title = page_title(source).unwrap_or_else(|| words::WEB_PAGE.to_string());
    // Android has a view of its own for pages, apart from the app.
    if !crate::platform::preview_page(&title, source) {
        *LOOK.write() = Some(Look::Page(title, source.to_string()));
    }
}

/// The title a page gives itself.
pub fn page_title(source: &str) -> Option<String> {
    let low = source.to_ascii_lowercase();
    let at = low.find("<title>")? + 7;
    let end = at + low[at..].find("</title")?;
    let title = super::svg::letters::letters(&source[at..end]);
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    (!title.is_empty()).then_some(title)
}

/// A size in the words of a file list.
pub fn size(bytes: usize) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{} KB", bytes.div_ceil(1024)),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// Says whether a picture was saved, and where.
pub fn save_toast(done: bool) {
    crate::ui::toast(match done {
        true if cfg!(target_os = "android") => strings::PICTURE_SAVED,
        true => words::SAVED_FILE,
        false => strings::PICTURE_NOT_SAVED,
    });
}

/// Asks the page for the shown picture as PNG, then hands it to the phone.
fn hand_over(share: bool) {
    spawn(async move {
        let mut ev = document::eval("dioxus.send(await window.aureoRich.png());");
        let png = ev.recv::<String>().await.unwrap_or_default();
        let done = png.starts_with("data:image/png")
            && if share {
                crate::platform::share_image(&png)
            } else {
                crate::platform::save_image(&png)
            };
        match (share, done) {
            (true, true) => {}
            (true, false) => crate::ui::toast(words::SHARE_FAILED),
            (false, done) => save_toast(done),
        }
    });
}

/// The full screen, when something is to be shown.
#[component]
pub fn Viewer() -> Element {
    let mut menu = use_signal(|| false);
    let mut close = move || {
        menu.set(false);
        *LOOK.write() = None;
    };
    let Some(look) = LOOK.read().clone() else {
        return rsx! {};
    };
    let name = match &look {
        Look::Picture(p) => &p.name,
        Look::Page(t, _) | Look::File(t, _) => t,
    };
    let code = match &look {
        Look::Picture(p) => p.code.clone(),
        Look::Page(_, c) | Look::File(_, c) => c.clone(),
    };
    let picture = matches!(look, Look::Picture(_));
    rsx! {
        div { class: "gaze", role: "dialog", "aria-modal": "true", "aria-label": "{name}",
            // Back and Escape press this one.
            div { class: "backdrop gaze-back", onclick: move |_| close() }
            div { class: "gaze-bar",
                button { class: "icon", "aria-label": words::CLOSE, onclick: move |_| close(), Icon { glyph: Glyph::Close } }
                span { class: "gaze-name", if !picture { "{name}" } }
                button { class: "icon", "aria-label": words::MORE, "aria-expanded": "{menu()}", onclick: move |_| menu.set(true), Icon { glyph: Glyph::DotsUp } }
            }
            match &look {
                Look::Picture(p) => rsx! {
                    div { class: "gaze-stage", onmounted: move |_| { document::eval("window.aureoRich && window.aureoRich.stage()"); },
                        div { class: "gaze-pan",
                            for (i, (class, src)) in p.images.iter().enumerate() {
                                img { key: "{i}", class: *class, src: "{src}", alt: "{p.name}", draggable: "false" }
                            }
                        }
                    }
                },
                Look::Page(_, html) => rsx! { iframe { class: "gaze-page", title: "{name}", "sandbox": "allow-scripts allow-forms", srcdoc: "{html}" } },
                Look::File(_, text) => rsx! { pre { class: "gaze-file", tabindex: "0", "{text}" } },
            }
        }
        if menu() {
            Popup { label: words::MORE.to_string(), on_close: move |()| menu.set(false),
                {action(Glyph::Copy, if matches!(look, Look::File(..)) { strings::COPY } else { words::COPY_CODE }, move |_| { copy_to_clipboard(&code); crate::ui::copied(); menu.set(false); })}
                if picture {
                    {action(Glyph::Download, words::SAVE, move |_| { hand_over(false); menu.set(false); })}
                    if cfg!(target_os = "android") {
                        {action(Glyph::Share, words::SHARE, move |_| { hand_over(true); menu.set(false); })}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_called_by_their_title() {
        let page = "<html><TITLE> My &amp; page\n</TITLE>";
        assert_eq!(page_title(page).as_deref(), Some("My & page"));
        assert_eq!(page_title("<p>x</p>"), None);
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!(
            (size(12), size(1500)),
            ("12 B".to_string(), "2 KB".to_string())
        );
        assert_eq!(size(3_670_016), "3.5 MB");
    }

    #[test]
    fn every_image_has_its_theme_and_width() {
        let d = Drawing {
            src: ["l".into(), "d".into()],
            width: 1.0,
            height: 1.0,
            alt: "x".into(),
        };
        let one: Vec<_> = Picture::new(std::slice::from_ref(&d), String::new()).images;
        assert_eq!(
            one,
            [("by-day", "l".to_string()), ("by-night", "d".to_string())]
        );
        assert_eq!(Picture::new(&[d.clone(), d], String::new()).images.len(), 4);
    }
}
