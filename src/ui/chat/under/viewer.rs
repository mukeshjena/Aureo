//! Looking at a file over the whole screen, and the round buttons on every file.

use std::path::PathBuf;

use dioxus::prelude::*;

use super::read::Read;

use crate::config::{care_strings as care, strings, work_strings as text};
use crate::made::{self, Deed, Peek};
use crate::ui::components::icon::{Glyph, Icon};

/// Where a file is, for what can be done with it.
#[derive(Clone, PartialEq)]
pub enum Source {
    File {
        root: PathBuf,
        path: String,
    },
    /// A picture kept inside the app; `dir` is where a copy may be written.
    Stored {
        dir: PathBuf,
        data: String,
    },
}

impl Source {
    /// Does it beside the screen and says how it went.
    pub fn run(&self, deed: Deed) {
        let source = self.clone();
        spawn(async move {
            let done = tokio::task::spawn_blocking(move || match &source {
                Self::File { root, path } => made::act(root, path, deed),
                Self::Stored { dir, data } => made::act_on_picture(dir, data, deed),
            });
            let said = match done.await {
                Ok(Ok(said)) => said.to_string(),
                Ok(Err(why)) => why,
                Err(_) => text::FILE_FAILED.to_string(),
            };
            if !said.is_empty() {
                crate::ui::toast(&said);
            }
        });
    }
}

/// A file on the whole screen.
#[derive(Clone, PartialEq)]
pub struct Shown {
    pub name: String,
    pub about: String,
    pub source: Source,
    pub peek: Peek,
    pub pages: usize,
}

impl Shown {
    /// Whether the app can show it itself.
    pub fn readable(&self) -> bool {
        self.peek != Peek::None
    }
}

static SHOWN: GlobalSignal<Option<Shown>> = Signal::global(|| None);

pub fn show(file: Shown) {
    *SHOWN.write() = Some(file);
}

/// Save and share, as round buttons over the file.
#[component]
pub fn Acts(source: Source) -> Element {
    let (share, glyph) = if crate::platform::has_share_sheet() {
        (strings::SHARE, Glyph::Share)
    } else {
        (text::FILE_FOLDER, Glyph::Folder)
    };
    let other = source.clone();
    rsx! {
        div { class: "file-tools",
            button { "aria-label": text::FILE_SAVE, title: text::FILE_SAVE, onclick: move |_| source.run(Deed::Save), Icon { glyph: Glyph::Download } }
            button { "aria-label": share, title: share, onclick: move |_| other.run(Deed::Share), Icon { glyph } }
        }
    }
}

/// One page, drawn when it comes near the screen.
#[component]
fn PageView(source: Source, number: usize) -> Element {
    let mut near = use_signal(|| number < 2);
    let page = use_resource(move || {
        let (source, near) = (source.clone(), near());
        async move {
            let Source::File { root, path } = source else {
                return None;
            };
            if !near {
                return None;
            }
            let page = tokio::task::spawn_blocking(move || made::page(&root, &path, number));
            page.await.ok().flatten()
        }
    });
    let src = page().flatten();
    let class = if src.is_some() {
        "viewer-page there"
    } else {
        "viewer-page"
    };
    rsx! {
        div { class, onvisible: move |e| { if e.is_intersecting().unwrap_or(false) && !*near.peek() { near.set(true); } },
            if let Some(src) = src { img { src: "{src}", alt: "{number + 1}" } }
        }
    }
}

/// The file on the whole screen, if one was tapped. Back, Escape and the cross close it.
#[component]
pub fn Viewer() -> Element {
    let mut large = use_signal(|| false);
    let mut editing = use_signal(|| false);
    let mut turn = use_signal(|| 0u32);
    let Some(file) = SHOWN() else {
        return rsx! {};
    };
    let mut close = move || {
        *SHOWN.write() = None;
        large.set(false);
        editing.set(false);
    };
    let can = matches!(file.source, Source::File { .. }) && super::edit::can(&file.name);
    let open = file.source.clone();
    // Its kind stands in the name already.
    let ending = file.name.rsplit('.').next().unwrap_or_default();
    let about = match file.about.split_once(" \u{b7} ") {
        Some((kind, rest)) if kind.eq_ignore_ascii_case(ending) => rest,
        _ => &file.about,
    };
    rsx! {
        div { class: "viewer", role: "dialog", "aria-label": "{file.name}",
            // Back presses the uppermost of these.
            div { class: "backdrop viewer-back", onclick: move |_| close() }
            div { class: if large() { "viewer-room large" } else { "viewer-room" }, onclick: move |_| close(),
                if editing() { super::edit::Edit { source: file.source.clone(), on_done: move |saved: bool| { editing.set(false); if saved { turn += 1; } } } }
                else { match file.peek {
                    Peek::Picture(src) => rsx! {
                        img { class: "viewer-picture", src: "{src}", alt: "{file.name}", onclick: move |e| { e.stop_propagation(); large.toggle(); } }
                    },
                    Peek::Page(_) => rsx! {
                        div { class: "viewer-pages", onclick: move |e| e.stop_propagation(),
                            for number in 0..file.pages { PageView { key: "{file.name}{number}", source: file.source.clone(), number } }
                        }
                    },
                    _ => rsx! { Read { key: "{file.name}{turn()}", name: file.name.clone(), source: file.source.clone() } },
                } }
            }
            header { class: "viewer-head",
                button { class: "viewer-round", "aria-label": strings::SHEET_CLOSE, onclick: move |_| close(), Icon { glyph: Glyph::Close } }
                div { class: "viewer-words", strong { "{file.name}" } small { "{about}" } }
                if can && !editing() { button { class: "viewer-round", "aria-label": care::EDIT_FILE, title: care::EDIT_FILE, onclick: move |_| editing.set(true), Icon { glyph: Glyph::Edit } } }
                Acts { source: file.source.clone() }
                button { class: "viewer-round", "aria-label": text::FILE_OPEN_WITH, title: text::FILE_OPEN_WITH, onclick: move |_| open.run(Deed::Open), Icon { glyph: Glyph::External } }
            }
        }
    }
}
