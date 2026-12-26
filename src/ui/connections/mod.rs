//! Connections: MCP servers whose tools the coding agent may use.

mod form;

use dioxus::prelude::*;

use crate::config::{care_strings as care, code_strings as text};
use crate::mcp::{self, ready::READY, Link, Server};
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::page_header::PageHeader;
use crate::ui::market::Tile;
use form::{AddForm, KeyRow};

/// What is known about a server while the page is open.
#[derive(Clone, PartialEq)]
pub enum Standing {
    Asking,
    Failed(String),
}

pub type States = Signal<std::collections::HashMap<String, Standing>>;

/// Connects to a server and keeps the list of its tools.
pub fn learn(ctx: Ctx, server: Server, mut states: States, mut turn: Signal<u32>) {
    let id = server.id.clone();
    if states.peek().get(&id) == Some(&Standing::Asking) {
        return;
    }
    states.write().insert(id.clone(), Standing::Asking);
    spawn(async move {
        match mcp::learn(&ctx, &server).await {
            Ok(tools) => {
                states.write().remove(&id);
                // It may have been removed or switched meanwhile.
                if let Some(now) = mcp::all(&ctx).into_iter().find(|s| s.id == id) {
                    mcp::save(&ctx, Server { tools, ..now });
                }
            }
            Err(e) => {
                states.write().insert(id, Standing::Failed(e));
            }
        }
        turn += 1;
    });
}

/// Adds a server and asks it for its tools.
pub fn connect(
    ctx: &Ctx,
    (name, link, key): (String, Link, String),
    states: States,
    turn: Signal<u32>,
) {
    let server = Server {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        link,
        on: true,
        tools: Vec::new(),
    };
    mcp::save_key(ctx, &server.id, &key);
    mcp::save(ctx, server.clone());
    learn(ctx.clone(), server, states, turn);
}

#[component]
pub fn ConnectionsPage(ctx: Ctx, mut page: Nav) -> Element {
    let mut turn = use_signal(|| 0u32);
    let states: States = use_signal(Default::default);
    let mut adding = use_signal(|| false);
    let c = ctx.clone();
    let list = use_memo(move || {
        let _ = turn();
        mcp::all(&c)
    });
    let c_add = ctx.clone();
    let add = use_callback(move |what: (String, Link, String)| {
        connect(&c_add, what, states, turn);
        adding.set(false);
        turn += 1;
    });
    let rest = READY
        .iter()
        .filter(|r| !list.read().iter().any(|s| s.name == r.name));
    rsx! {
        main { class: "main",
            PageHeader { title: text::CONNECTIONS.to_string(), on_back: move |()| page.back(),
                button { class: "icon", "aria-label": text::CONNECT_OWN, title: text::CONNECT_OWN, "aria-expanded": "{adding()}", onclick: move |_| adding.toggle(), Icon { glyph: Glyph::Plus } }
            }
            div { class: "page", div { class: "column shelf",
                p { class: "muted shelf-hint", "{text::CONNECTIONS_HINT}" }
                if adding() { AddForm { on_add: add } }
                if !list.read().is_empty() {
                    div { class: "shelf-list",
                        for s in list.read().iter().cloned() {
                            One { key: "{s.id}", ctx: ctx.clone(), server: s, states, turn }
                        }
                    }
                }
                div { class: "section-title", "{text::CONNECT_READY}" }
                div { class: "shelf-list",
                    for r in rest {
                        div { key: "{r.name}", class: "shelf-row",
                            Tile { id: r.name.to_string(), name: r.name.to_string() }
                            span { class: "shelf-text", strong { "{r.name}" } small { "{r.about}" } }
                            button { class: "shelf-btn", "aria-label": "{text::CONNECT_ADD} {r.name}", onclick: move |_| add.call((r.name.to_string(), r.link(), String::new())), "{text::CONNECT_ADD}" }
                        }
                    }
                }
            } }
        }
    }
}

/// A server that was added: whether it works, its tools, and its key.
#[component]
fn One(ctx: Ctx, server: Server, states: States, mut turn: Signal<u32>) -> Element {
    let mut open = use_signal(|| false);
    let state = states.read().get(&server.id).cloned();
    let says = match &state {
        Some(Standing::Asking) => text::CONNECTING.to_string(),
        Some(Standing::Failed(_)) => text::NOT_CONNECTED.to_string(),
        None if server.tools.is_empty() => text::NOT_CONNECTED.to_string(),
        None if server.tools.len() == 1 => format!("1 {}", text::TOOL_WORD),
        None => format!("{} {}", server.tools.len(), text::TOOL_WORDS),
    };
    let address = match &server.link {
        Link::Url(u) | Link::Command(u) => u.clone(),
    };
    let from = READY
        .iter()
        .find(|r| r.name == server.name)
        .and_then(|r| r.key);
    let (c_on, s_on) = (ctx.clone(), server.clone());
    let (c_try, s_try) = (ctx.clone(), server.clone());
    let (c_key, s_key) = (ctx.clone(), server.clone());
    let (c_gone, id) = (ctx.clone(), server.id.clone());
    let bad = matches!(state, Some(Standing::Failed(_)));
    let refused = matches!(&state, Some(Standing::Failed(e)) if e == mcp::REFUSED);
    let web = matches!(server.link, Link::Url(_));
    let mut signing = use_signal(|| false);
    let (c_in, s_in) = (ctx.clone(), server.clone());
    let mut states = states;
    rsx! {
        div { class: "shelf-item",
            div { class: "shelf-row",
                button { class: "shelf-text", "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                    strong { "{server.name}" }
                    small { class: if bad { "bad" } else { "" }, "{says}" }
                }
                button { class: "shelf-switch", role: "switch", "aria-checked": "{server.on}", "aria-label": "{server.name}", onclick: move |_| {
                    let on = !s_on.on;
                    mcp::save(&c_on, Server { on, ..s_on.clone() });
                    if !on { mcp::close(&s_on.id); }
                    turn += 1;
                }, span { class: if server.on { "switch on" } else { "switch" }, i {} } }
            }
            if open() || bad {
                div { class: "shelf-more",
                    if let Some(Standing::Failed(e)) = &state { p { class: "bad", role: "alert", "{e}" } }
                    code { "{address}" }
                    if !server.tools.is_empty() {
                        ul { for t in server.tools.iter() { li { key: "{t.name}", b { "{t.name}" } " {t.about}" } } }
                    }
                    if web && (!mcp::has_key(&ctx, &server) || refused) {
                        button { class: "primary wide", disabled: signing(), onclick: move |_| {
                            let (ctx, server) = (c_in.clone(), s_in.clone());
                            signing.set(true);
                            spawn(async move {
                                match mcp::sign_in::sign_in(&ctx, &server, crate::ui::open_outside).await {
                                    Ok(()) => learn(ctx, server, states, turn),
                                    Err(e) => { states.write().insert(server.id.clone(), Standing::Failed(e)); }
                                }
                                signing.set(false);
                            });
                        }, if signing() { "{care::CONFIRM_THERE}" } else { "{care::SIGN_IN_WEB}" } }
                    }
                    KeyRow { has: mcp::has_key(&ctx, &server), from: from.map(str::to_string), on_key: move |key: String| {
                        mcp::save_key(&c_key, &s_key.id, &key);
                        learn(c_key.clone(), s_key.clone(), states, turn);
                    } }
                    div { class: "shelf-acts",
                        button { class: "shelf-btn", onclick: move |_| learn(c_try.clone(), s_try.clone(), states, turn), "{text::CONNECT_AGAIN}" }
                        button { class: "shelf-btn bad", onclick: move |_| { mcp::remove(&c_gone, &id); turn += 1; }, "{text::CONNECT_REMOVE}" }
                    }
                }
            }
        }
    }
}
