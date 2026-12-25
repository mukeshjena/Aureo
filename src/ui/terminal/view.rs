//! One session on the screen.

use base64::Engine;
use dioxus::prelude::*;

use crate::config::terminal_strings as text;
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::terminal::session::{self, Row};
use crate::ui::components::icon::{Glyph, Icon};

/// The drawing component, loaded with the first terminal.
const DRAWER: &str = concat!(
    include_str!("../../../assets/vendor/xterm.js"),
    "\n",
    include_str!("../../../assets/term.js")
);

/// Setting: size of the letters.
const KEY_SIZE: &str = "terminal.size";
const SIZES: std::ops::RangeInclusive<u32> = 8..=26;

fn letters(ctx: &Ctx) -> u32 {
    settings::get(&ctx.db, &ctx.owner_id, KEY_SIZE)
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .filter(|n| SIZES.contains(n))
        .unwrap_or(13)
}

/// Passes typing and output between the page and the program until the screen is left.
async fn attach(
    ctx: Ctx,
    id: u64,
    letters: u32,
    mut held: Signal<String>,
    mut ask: Signal<Option<String>>,
) {
    let Some(s) = session::get(id) else { return };
    let mut ev = document::eval(&format!(
        "if (!window.aureoTerm) {{ {DRAWER} }}
let box = null; for (let i = 0; i < 60 && !box; i++) {{ box = document.getElementById('term-{id}'); if (!box) await new Promise(r => setTimeout(r, 16)); }}
if (!box) return;
const t = window.aureoTerm.open(box, m => dioxus.send(m), {letters});
for (;;) {{ const m = await dioxus.recv(); if (m === null) break; await t.write(m[0], m[1]); dioxus.send(['drawn', '']); }}
t.close();"
    ));
    let (mut news, mut seen) = (s.news(), 0u64);
    // Output waits until the page knows its size and has drawn what it was given before.
    let (mut free, mut sized) = (true, false);
    loop {
        tokio::select! {
            m = ev.recv::<(String, String)>() => {
                let Ok((kind, data)) = m else { break };
                match kind.as_str() {
                    "in" => s.write(data.as_bytes()),
                    "drawn" => free = true,
                    "held" => held.set(data),
                    "size" => {
                        if let Some((c, r)) = data.split_once('x') {
                            s.resize(r.parse().unwrap_or(24), c.parse().unwrap_or(80));
                            sized = true;
                        }
                    }
                    "letters" => {
                        let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_SIZE, &data);
                    }
                    "ask" => ask.set(Some(data)),
                    "copied" => crate::ui::copied(),
                    "say" => crate::ui::toast(&data),
                    "link" => super::keys::open_link(&data),
                    _ => {}
                }
            }
            r = news.changed(), if free && sized => if r.is_err() { break },
        }
        if free && sized {
            let (bytes, now, again) = s.draw(seen);
            seen = now;
            if !bytes.is_empty() {
                let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                if ev.send((b64, again)).is_err() {
                    break;
                }
                free = false;
            }
        }
    }
}

#[component]
pub fn TermView(ctx: Ctx, mut page: Nav, row: Row) -> Element {
    let id = row.id;
    let size = use_hook(|| letters(&ctx));
    let held = use_context::<super::keys::Held>().0;
    let mut ask = use_signal(|| None::<String>);
    let c = ctx.clone();
    use_future(move || attach(c.clone(), id, size, held, ask));
    use_drop(|| {
        document::eval(
            "window.aureoTerm && window.aureoTerm.now() && window.aureoTerm.now().close()",
        );
    });
    let title = row.title.clone();
    rsx! {
        div { class: "term-box", id: "term-{id}" }
        if let Some(url) = ask() {
            div { class: "term-over", role: "status",
                span { class: "grow cut", "{url}" }
                button { class: "outline", onclick: { let url = url.clone(); move |_| { super::keys::open_link(&url); ask.set(None); } }, "{text::OPEN}" }
                button { class: "icon", "aria-label": text::CLOSE, onclick: move |_| ask.set(None), Icon { glyph: Glyph::Close } }
            }
        }
        if !row.alive {
            div { class: "term-over", role: "status",
                span { class: "grow", match row.code {
                    Some(0) => rsx! { "{text::ENDED}" },
                    Some(c) => rsx! { "{text::ENDED_CODE} {c}" },
                    None => rsx! { "{text::ENDED}" },
                } }
                button { class: "outline", onclick: move |_| {
                    let Some(old) = session::get(id) else { return };
                    super::new_shell(page, &old.dir, text::SHELL, old.project.as_deref());
                    session::close(id);
                }, Icon { glyph: Glyph::Plus } "{text::AGAIN}" }
                button { class: "icon", "aria-label": "{text::CLOSE} {title}", onclick: move |_| { page.terminal.set(None); session::close(id); }, Icon { glyph: Glyph::Close } }
            }
        }
    }
}
