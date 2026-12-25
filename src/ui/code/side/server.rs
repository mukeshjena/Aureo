//! A server of the project in the preview: the page it answers with, live.

use dioxus::prelude::*;

use super::preview::bars::{Dock, Trail};
use super::preview::screen::{use_screen, ScreenPopup};
use crate::config::code_strings as text;
use crate::state::session::Sheet;
use crate::terminal::address;
use crate::ui::code::desk::Desk;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::open_outside;

/// Whether what the preview shows is a server rather than a file.
pub fn is_server(path: &str) -> bool {
    path.starts_with("http://localhost:") || path.starts_with("https://localhost:")
}

/// The address a person typed, kept on this server.
fn at(url: &str, typed: &str) -> String {
    let origin = url.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
    let typed = typed.trim();
    let path = match address::find(typed).first() {
        Some(a) => return a.url.clone(),
        None => typed.trim_start_matches('/'),
    };
    format!("{origin}/{path}")
}

#[component]
pub fn ServerPane(url: ReadSignal<String>, desk: Desk) -> Element {
    let mut nav = desk.page;
    let screen = use_screen();
    let mut full = screen.full;
    let mut trail = use_signal(Trail::default);
    use_effect(move || {
        let here = url();
        trail.write().visit(&here);
    });
    let mut turn = use_signal(|| 0u32);
    let mut typed = use_signal(|| None::<String>);
    // A server that is starting again, or has ended, is waited for.
    let up = use_resource(move || {
        let (port, _) = (address::find(&url()).first().map(|a| a.port), turn());
        async move {
            let port = port?;
            for _ in 0..40 {
                if address::answers(port).await {
                    return Some(());
                }
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
            None
        }
    });
    let here = url();
    let path = here.splitn(4, '/').nth(3).unwrap_or_default().to_string();
    let host = here.split('/').nth(2).unwrap_or_default();
    let (name, port) = host.split_at(host.find(':').unwrap_or(host.len()));
    let (name, port) = (name.to_string(), port.to_string());
    let outside = here.clone();
    let changed = use_memo(move || desk.live.read().changed);
    use_effect(move || {
        // Pages of plain servers do not reload themselves after a change.
        if changed() > 0 {
            spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(900)).await;
                turn += 1;
            });
        }
    });
    let (class, style) = screen.stage();
    rsx! {
        aside { class: if full() { "preview-pane full" } else { "preview-pane" }, role: "dialog", "aria-label": "{text::PREVIEW} {here}",
            div { class: "preview-bar",
                button { class: "icon", "aria-label": text::CLOSE_PREVIEW, title: text::CLOSE_PREVIEW, onclick: move |_| nav.preview.set(None), Icon { glyph: Glyph::Close } }
                div { class: "address",
                    span { b { class: "host", "{name}" } "{port}/" }
                    input { "aria-label": text::ADDRESS, inputmode: "url", autocapitalize: "off", spellcheck: "false", value: typed().unwrap_or(path),
                        oninput: move |e| typed.set(Some(e.value())),
                        onkeydown: move |e| if e.key() == Key::Enter {
                            e.prevent_default();
                            if let Some(t) = typed.take() { desk.show(at(&url.peek(), &t)); }
                            turn += 1;
                        } }
                }
                button { class: "icon", "aria-label": text::RELOAD, title: text::RELOAD, onclick: move |_| turn += 1, Icon { glyph: Glyph::Rotate } }
            }
            div { class, style: "{style}",
                match *up.read() {
                    Some(Some(())) => rsx! { iframe { key: "{here}-{turn}", class: "preview-frame", title: "{here}", "sandbox": "allow-scripts allow-modals allow-forms allow-same-origin allow-popups", "allow": "autoplay; fullscreen", src: "{here}" } },
                    Some(None) => rsx! { div { class: "preview-none", Icon { glyph: Glyph::Server } p { "{text::SERVER_SILENT}" } } },
                    None => rsx! { div { class: "preview-none", span { class: "pulse" } p { "{text::SERVER_WAIT}" } } },
                }
            }
            if full() {
                button { class: "icon full-end", "aria-label": text::PAGE_FULL_END, title: text::PAGE_FULL_END, onclick: move |_| full.set(false), Icon { glyph: Glyph::Collapse } }
            }
            Dock { desk, screen, trail,
                button { class: "icon", "aria-label": text::PAGE_FULL, title: text::PAGE_FULL, onclick: move |_| full.set(true), Icon { glyph: Glyph::Fit } }
                button { class: "icon", "aria-label": text::OPEN_BROWSER, title: text::OPEN_BROWSER, onclick: move |_| open_outside(&outside), Icon { glyph: Glyph::External } }
            }
            if (nav.sheet)() == Some(Sheet::Screens) { ScreenPopup { page: nav, screen } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{at, is_server};

    #[test]
    fn typed_addresses_stay_on_the_server() {
        let u = "http://localhost:3000/a/b?c=1";
        assert_eq!(at(u, "/login"), "http://localhost:3000/login");
        assert_eq!(at(u, ""), "http://localhost:3000/");
        assert_eq!(at(u, "http://127.0.0.1:8080/x"), "http://localhost:8080/x");
        assert!(is_server(u) && !is_server("index.html") && !is_server("http://x.com"));
    }
}
