//! Connections in the Market: services whose tools the agent may use.

use dioxus::prelude::*;

use super::{holds, Tile};
use crate::config::terminal_strings as text;
use crate::mcp::{self, ready::READY, Link};
use crate::state::session::{Nav, Page};
use crate::state::Ctx;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::connections::{connect, Standing, States};

/// What is connected, and how asking the servers goes.
#[derive(Clone, Copy, PartialEq)]
pub struct Known {
    have: Memo<Vec<String>>,
    states: States,
    pub turn: Signal<u32>,
}

pub fn use_links(ctx: &Ctx) -> Known {
    let turn = use_signal(|| 0u32);
    let states: States = use_signal(Default::default);
    let ctx = ctx.clone();
    let have = use_memo(move || {
        let _ = (turn(), states.read().len());
        mcp::all(&ctx).into_iter().map(|s| s.name).collect()
    });
    Known { have, states, turn }
}

impl Known {
    /// Names of the entries to show.
    pub fn list(&self, typed: &str, only_added: bool, most: usize) -> Vec<&'static str> {
        let have = self.have.read();
        READY
            .iter()
            .filter(|r| holds(typed, &[r.name, r.about]))
            .filter(|r| !only_added || have.iter().any(|h| h == r.name))
            .map(|r| r.name)
            .take(most)
            .collect()
    }
}

#[component]
pub fn Links(ctx: Ctx, page: Nav, links: Known, list: Vec<&'static str>) -> Element {
    let mut nav = page;
    let mut turn = links.turn;
    rsx! {
        div { class: "shelf-list",
            for r in READY.iter().filter(|r| list.contains(&r.name)) {
                {
                    let on = links.have.read().iter().any(|h| h == r.name);
                    let asking = links.states.read().values().any(|s| *s == Standing::Asking);
                    let ctx = ctx.clone();
                    rsx! {
                        div { key: "{r.name}", class: "shelf-row",
                            Tile { id: r.name, name: r.name }
                            span { class: "shelf-text", strong { "{r.name}" } small { "{r.about}" } }
                            if on {
                                button { class: "shelf-btn on", "aria-label": "{text::MANAGE} {r.name}", onclick: move |_| nav.set(Page::Connections), Icon { glyph: Glyph::Check } "{text::ADDED}" }
                            } else {
                                button { class: "shelf-btn", disabled: asking, "aria-label": "{text::ADD} {r.name}", onclick: move |_| {
                                    let link: Link = r.link();
                                    connect(&ctx, (r.name.to_string(), link, String::new()), links.states, turn);
                                    turn += 1;
                                    // Its key is typed on the page that manages connections.
                                    if r.key.is_some() { nav.set(Page::Connections); }
                                }, "{text::ADD}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
