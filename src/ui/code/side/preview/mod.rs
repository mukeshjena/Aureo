//! The running page: beside the conversation on wide screens, over it on phones.

pub mod bars;
mod bridge;
pub mod screen;
mod tools;

use std::time::Duration;

use dioxus::prelude::*;

pub use bridge::forget_store;

use crate::agent::pages::previewable;
use crate::agent::preview;
use crate::agent::workspace::Workspace;
use crate::config::code_strings as text;
use crate::state::session::Sheet;
use crate::state::Ctx;
use crate::ui::code::desk::Desk;
use crate::ui::components::forms::dropdown::Dropdown;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::open_outside;
use bars::{Dock, PageMenu, PickedBox, Trail};
use bridge::{fix_request, keep_store, note, note_request, order, stored, Picked, HEAR_JS};
use screen::{use_screen, ScreenPopup};
use tools::Tools;

/// How long changes settle before the page loads again.
const SETTLE: Duration = Duration::from_millis(700);
/// How often what the page stores is saved.
const SAVE_EVERY: Duration = Duration::from_millis(900);

fn light_name(dark: bool) -> &'static str {
    if dark {
        "dark"
    } else {
        "light"
    }
}

#[component]
pub fn PreviewPane(
    ctx: Ctx,
    id: String,
    root: String,
    path: ReadSignal<String>,
    desk: Desk,
    /// Sends a message to the agent.
    on_fix: EventHandler<String>,
) -> Element {
    let mut nav = desk.page;
    let screen = use_screen();
    let mut full = screen.full;
    let mut console = use_signal(|| false);
    let mut requests = use_signal(Vec::new);
    let mut picking = use_signal(|| false);
    let mut picked = use_signal(|| None::<Picked>);
    // Light or dark, when it should differ from the device.
    let mut dark = use_signal(|| None::<bool>);
    let device = use_resource(|| async {
        let ask = document::eval("return matchMedia('(prefers-color-scheme: dark)').matches;");
        ask.join::<bool>().await.unwrap_or(false)
    });
    let mut trail = use_signal(Trail::default);
    use_effect(move || {
        let here = path();
        trail.write().visit(&here);
    });
    // What the page's storage holds; kept here and saved now and then.
    let mut store = use_signal({
        let (ctx, id) = (ctx.clone(), id.clone());
        move || stored(&ctx, &id)
    });
    let mut unsaved = use_signal(|| false);
    let save = use_callback({
        let (ctx, id) = (ctx.clone(), id.clone());
        move |()| {
            if *unsaved.peek() {
                unsaved.set(false);
                keep_store(&ctx, &id, &store.peek());
            }
        }
    });
    use_drop(move || save.call(()));
    use_future(move || async move {
        loop {
            tokio::time::sleep(SAVE_EVERY).await;
            save.call(());
        }
    });
    use_hook(move || {
        let (mut desk, mut nav) = (desk, nav);
        spawn(async move {
            let mut ev = document::eval(HEAR_JS);
            while let Ok((kind, data)) = ev.recv::<(String, String)>().await {
                match kind.as_str() {
                    "store" => {
                        store.set(data);
                        unsaved.set(true);
                    }
                    "log" | "warn" | "error" | "out" => note(&mut desk.lines.write(), kind, data),
                    "net" => note_request(&mut requests.write(), &data),
                    "picked" => {
                        picking.set(false);
                        picked.set(serde_json::from_str(&data).ok());
                    }
                    "open" => open_outside(&data),
                    "go" if previewable(&data) => desk.show(data),
                    "go" => crate::ui::toast(&format!("{} {data}", text::NOT_A_PAGE)),
                    "escape" => nav.preview.set(None),
                    _ => {}
                }
            }
        });
    });
    // Changes made while the pane is open show by themselves once they settle.
    let changed = use_memo(move || desk.live.read().changed);
    use_effect(move || {
        let now = changed();
        spawn(async move {
            tokio::time::sleep(SETTLE).await;
            let mut desk = desk;
            if now > 0 && *changed.peek() == now {
                desk.lines.set(Vec::new());
                desk.reload += 1;
            }
        });
    });
    // A page that loads again starts with a clean list and nothing pointed at.
    use_effect(move || {
        let _ = (desk.reload)();
        requests.set(Vec::new());
        picked.set(None);
        picking.set(false);
    });
    let clear = use_callback(move |()| {
        let mut desk = desk;
        store.set("{}".into());
        unsaved.set(true);
        save.call(());
        desk.lines.set(Vec::new());
        desk.reload += 1;
        crate::ui::toast(text::PAGE_CLEARED);
    });
    let (folder, menu_root) = (root.clone(), root.clone());
    let page = use_resource(move || {
        let (ws, path, turn) = (Workspace::open(&folder), path(), (desk.reload)());
        let (kept, light) = (store.peek().clone(), *dark.peek());
        async move {
            let build = move || {
                let made = preview::build(&ws, &path, &kept);
                (made.map(|html| preview::in_light(&html, light)), turn)
            };
            tokio::task::spawn_blocking(build).await.ok()
        }
    });
    let pages = use_resource(move || {
        let (ws, _) = (Workspace::open(&root), (desk.reload)());
        async move {
            let read = move || ws.files(400).unwrap_or_default();
            let files = tokio::task::spawn_blocking(read).await.unwrap_or_default();
            files
                .into_iter()
                .map(|(p, _)| p)
                .filter(|p| previewable(p))
                .collect::<Vec<_>>()
        }
    });
    let errors: u32 = (desk.lines)()
        .iter()
        .filter(|l| l.level == "error")
        .map(|l| l.times)
        .sum();
    let here = path();
    let mut choices = pages.read().clone().unwrap_or_default();
    if !choices.contains(&here) {
        choices.insert(0, here.clone());
    }
    let choices: Vec<_> = choices
        .into_iter()
        .map(|p| (p.clone(), p, String::new()))
        .collect();
    let shown = here.clone();
    let busy = desk.live.read().running;
    let mut again = desk.reload;
    let mut printed = desk.lines;
    let (class, style) = screen.stage();
    let night = dark().unwrap_or(device() == Some(true));
    let (wrong_page, name) = (here.clone(), here.clone());
    rsx! {
        aside { class: if full() { "preview-pane full" } else { "preview-pane" }, role: "dialog", "aria-label": "{text::PREVIEW} {shown}",
            div { class: "preview-bar",
                button { class: "icon", "aria-label": text::CLOSE_PREVIEW, title: text::CLOSE_PREVIEW, onclick: move |_| nav.preview.set(None), Icon { glyph: Glyph::Close } }
                if choices.len() > 1 {
                    Dropdown { label: text::PAGE, value: name, choices, class: "page-pick", on_pick: move |p: String| desk.show(p) }
                } else {
                    span { class: "page-name", "{shown}" }
                }
                button { class: "icon", "aria-label": text::RELOAD, title: text::RELOAD, onclick: move |_| { printed.set(Vec::new()); again += 1; }, Icon { glyph: Glyph::Rotate } }
                button { class: "icon", "aria-label": text::OPTIONS, title: text::OPTIONS, onclick: move |_| nav.sheet.set(Some(Sheet::PageMenu)), Icon { glyph: Glyph::DotsUp } }
            }
            div { class, style: "{style}",
                match page.read().as_ref() {
                    Some(Some((Ok(html), turn))) => rsx! {
                        iframe { key: "{shown}-{turn}", class: "preview-frame", title: "{shown}", "sandbox": "allow-scripts allow-modals allow-forms", "allow": "autoplay; fullscreen", srcdoc: "{html}" }
                    },
                    Some(Some((Err(e), _))) => rsx! { div { class: "preview-none", Icon { glyph: Glyph::File } p { "{e}" } } },
                    Some(None) => rsx! { div { class: "preview-none", p { "{text::FOLDER_FAILED}" } } },
                    None => rsx! { div { class: "preview-none", span { class: "pulse" } } },
                }
            }
            if full() {
                button { class: "icon full-end", "aria-label": text::PAGE_FULL_END, title: text::PAGE_FULL_END, onclick: move |_| full.set(false), Icon { glyph: Glyph::Collapse } }
            }
            if errors > 0 && !console() && picked.read().is_none() {
                div { class: "preview-alert", role: "status",
                    span { "{errors} " if errors == 1 { "{text::ONE_ERROR}" } else { "{text::MANY_ERRORS}" } }
                    button { class: "outline", onclick: move |_| console.set(true), "{text::SHOW}" }
                    button { class: "primary", disabled: busy, onclick: move |_| on_fix.call(fix_request(&wrong_page, &desk.lines.peek())), "{text::FIX}" }
                }
            }
            if let Some(part) = picked() {
                PickedBox { key: "{part.0}", picked: part, page: here.clone(), on_ask: on_fix, on_close: move |()| { picked.set(None); order("pick", "off"); } }
            } else if picking() {
                div { class: "picked hint", role: "status", span { "{text::PICK_HINT}" } button { class: "outline", onclick: move |_| { picking.set(false); order("pick", "off"); }, "{crate::config::strings::CANCEL}" } }
            } else if console() {
                Tools { page: here.clone(), desk, requests, store, open: console, on_fix, on_clear: clear }
            }
            Dock { desk, screen, trail,
                button { class: if dark().is_some() { "icon on" } else { "icon" }, "aria-label": if night { text::LIGHT_PAGE } else { text::DARK_PAGE }, title: if night { text::LIGHT_PAGE } else { text::DARK_PAGE },
                    onclick: move |_| { let next = !night; dark.set(Some(next)); order("scheme", light_name(next)); }, Icon { glyph: if night { Glyph::Sun } else { Glyph::Moon } } }
                button { class: if picking() { "icon on" } else { "icon" }, "aria-pressed": "{picking()}", "aria-label": text::PICK, title: text::PICK,
                    onclick: move |_| { let next = !picking(); picked.set(None); picking.set(next); order("pick", if next { "on" } else { "off" }); }, Icon { glyph: Glyph::Pointer } }
                button { class: if console() { "icon console-btn on" } else { "icon console-btn" }, "aria-label": "{text::TOOLS}: {errors}", title: text::TOOLS, "aria-expanded": "{console()}", onclick: move |_| console.toggle(),
                    Icon { glyph: Glyph::Terminal } if errors > 0 { b { "{errors.min(99)}" } } }
            }
            match (nav.sheet)() {
                Some(Sheet::Screens) => rsx! { ScreenPopup { page: nav, screen } },
                Some(Sheet::PageMenu) => rsx! { PageMenu { root: menu_root, page: here, desk, screen, on_clear: clear } },
                _ => rsx! {},
            }
        }
    }
}
