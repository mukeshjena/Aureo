//! The buttons around a previewed page: the row under it, its side panel, and the box for the
//! part that was pointed at.

use dioxus::prelude::*;

use super::bridge::Picked;
use super::screen::Screen;
use crate::agent::preview;
use crate::agent::workspace::Workspace;
use crate::config::{code_strings as text, strings};
use crate::platform::{self, SaveOutcome};
use crate::state::session::Sheet;
use crate::terminal::site;
use crate::ui::code::desk::Desk;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::open_outside;
use crate::ui::sheets::{action, SideFrame};

/// Pages that were looked at, for going back and forward.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Trail {
    pages: Vec<String>,
    at: usize,
}

impl Trail {
    pub fn visit(&mut self, page: &str) {
        if self.pages.get(self.at).is_some_and(|p| p == page) {
            return;
        }
        self.pages.truncate(self.at + 1);
        self.pages.push(page.to_string());
        self.at = self.pages.len() - 1;
    }

    fn next(&self, by: isize) -> Option<(usize, &String)> {
        let at = self.at.checked_add_signed(by)?;
        self.pages.get(at).map(|p| (at, p))
    }
}

/// The row under the page. `children` are the buttons only one kind of page has.
#[component]
pub fn Dock(desk: Desk, screen: Screen, trail: Signal<Trail>, children: Element) -> Element {
    let mut nav = desk.page;
    let mut trail = trail;
    let (back, on) = {
        let t = trail.read();
        (t.next(-1).is_some(), t.next(1).is_some())
    };
    let mut go = move |by: isize| {
        let to = trail.peek().next(by).map(|(at, p)| (at, p.clone()));
        if let Some((at, page)) = to {
            trail.write().at = at;
            desk.show(page);
        }
    };
    rsx! {
        div { class: "preview-dock", role: "toolbar", "aria-label": text::PREVIEW,
            button { class: "icon", disabled: !back, "aria-label": strings::BACK, title: strings::BACK, onclick: move |_| go(-1), Icon { glyph: Glyph::ArrowLeft } }
            button { class: "icon", disabled: !on, "aria-label": text::FORWARD, title: text::FORWARD, onclick: move |_| go(1), Icon { glyph: Glyph::ArrowRight } }
            button { class: if (screen.size)() > 0 || (screen.zoom)() > 0 { "icon on" } else { "icon" }, "aria-label": text::SCREEN_SIZE, title: text::SCREEN_SIZE, onclick: move |_| nav.sheet.set(Some(Sheet::Screens)), Icon { glyph: match screen.glyph() { Glyph::Fit => Glyph::Phone, g => g } } }
            {children}
        }
    }
}

/// Everything else that can be done with a page of the project.
#[component]
pub fn PageMenu(
    root: String,
    page: String,
    desk: Desk,
    screen: Screen,
    on_clear: EventHandler<()>,
) -> Element {
    let mut nav = desk.page;
    let mut full = screen.full;
    let (r_site, p_site) = (root.clone(), page.clone());
    let (p_code, p_save) = (page.clone(), page.clone());
    let save = move |_| {
        nav.sheet.set(None);
        let (root, page) = (root.clone(), p_save.clone());
        spawn(async move {
            let name = page.rsplit('/').next().unwrap_or("page.html").to_string();
            let make = move || preview::whole(&Workspace::open(&root), &page);
            let made = tokio::task::spawn_blocking(make).await;
            let said = match made {
                Ok(Ok(html)) => match platform::save_document(&name, &html) {
                    SaveOutcome::Saved(to) => format!("{} {to}", strings::BACKUP_SAVED_TO),
                    SaveOutcome::Started => return,
                    SaveOutcome::Failed => strings::BACKUP_SAVE_FAILED.to_string(),
                },
                Ok(Err(e)) => e,
                Err(_) => strings::BACKUP_SAVE_FAILED.to_string(),
            };
            crate::ui::toast(&said);
        });
    };
    rsx! {
        SideFrame { page: nav, title: page.clone(),
            div { class: "side-block",
                {action(Glyph::External, text::OPEN_BROWSER, move |_| { nav.sheet.set(None); match site::address(&r_site, &p_site) { Ok(url) => open_outside(&url), Err(e) => crate::ui::toast(&e) } })}
                {action(Glyph::Code, text::PAGE_CODE, move |_| { nav.sheet.set(None); desk.hide(); desk.open_file(p_code.clone()); })}
                {action(Glyph::Download, text::PAGE_SAVE, save)}
            }
            div { class: "side-block",
                {action(Glyph::Fit, text::PAGE_FULL, move |_| { nav.sheet.set(None); full.set(true); })}
                {action(Glyph::Phone, text::SCREEN_SIZE, move |_| nav.sheet.set(Some(Sheet::Screens)))}
            }
            div { class: "side-block",
                {action(Glyph::Erase, text::PAGE_CLEAR, move |_| { nav.sheet.set(None); on_clear.call(()); })}
            }
        }
    }
}

/// Asks what should change about the part that was pointed at.
#[component]
pub fn PickedBox(
    picked: Picked,
    page: String,
    on_ask: EventHandler<String>,
    on_close: EventHandler<()>,
) -> Element {
    let mut wish = use_signal(String::new);
    let name = picked
        .0
        .rsplit(" > ")
        .next()
        .unwrap_or_default()
        .to_string();
    let words = picked.1.clone();
    let send = use_callback(move |()| {
        if !wish.peek().trim().is_empty() {
            on_ask.call(picked.request(&page, &wish.peek()));
        }
    });
    rsx! {
        div { class: "picked", role: "dialog", "aria-label": text::PICKED,
            div { class: "picked-head",
                code { "{name}" }
                span { class: "muted", "{words}" }
                button { class: "icon", "aria-label": text::CLOSE, onclick: move |_| on_close.call(()), Icon { glyph: Glyph::Close } }
            }
            div { class: "picked-ask",
                input { "aria-label": text::PICKED, placeholder: text::PICKED, value: "{wish}", enterkeyhint: "send",
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    oninput: move |e| wish.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { e.prevent_default(); send.call(()); } }
                button { class: "round-btn send", disabled: wish.read().trim().is_empty(), "aria-label": strings::SEND_LABEL, onclick: move |_| send.call(()), Icon { glyph: Glyph::Send } }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Trail;

    #[test]
    fn pages_are_gone_back_to() {
        let mut t = Trail::default();
        for p in ["a", "b", "b", "c"] {
            t.visit(p);
        }
        assert_eq!(t.next(-1), Some((1, &"b".to_string())));
        assert_eq!(t.next(1), None);
        t.at = 1;
        t.visit("b");
        assert_eq!(t.next(1), Some((2, &"c".to_string())));
        t.visit("d");
        assert_eq!((t.next(1), t.pages.len()), (None, 3));
    }
}
