//! "Memory updated" under the reply that changed it, which leads to the memory page.

use std::collections::HashSet;

use dioxus::prelude::*;
use tokio::sync::broadcast::error::RecvError;

use crate::config::strings;
use crate::memory;
use crate::state::session::{Nav, Page};
use crate::storage::repos::memory::Origin;
use crate::ui::components::icon::{Glyph, Icon};

/// The replies that changed the memory since the app started. Coding conversations go by their
/// own name, as only their newest reply is meant.
#[derive(Clone, Copy)]
pub struct Learned {
    all: Signal<HashSet<String>>,
    /// Counts every change, for the memory page.
    pub changes: Signal<u32>,
    nav: Nav,
}

impl Learned {
    /// Forgets a coding conversation's note, as a new request began.
    pub fn over(mut self, reply: &str) {
        if self.all.peek().contains(reply) {
            self.all.write().remove(reply);
        }
    }
}

/// Listens for changes to the memory for as long as the app is open.
pub fn use_news(nav: Nav) {
    let learned = use_context_provider(|| Learned {
        all: Signal::new(HashSet::new()),
        changes: Signal::new(0),
        nav,
    });
    use_hook(|| {
        spawn(async move {
            let (mut all, mut changes) = (learned.all, learned.changes);
            let mut news = memory::news();
            loop {
                match news.recv().await {
                    Ok(n) => {
                        changes += 1;
                        if n.origin == Origin::Pilot {
                            crate::ui::toast(strings::MEMORY_UPDATED);
                        } else {
                            all.write().insert(n.reply);
                        }
                    }
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => break,
                }
            }
        })
    });
}

/// The note, when the reply with this name changed something.
#[component]
pub fn MemoryNote(reply: String) -> Element {
    let Some(learned) = try_use_context::<Learned>() else {
        return rsx! {};
    };
    if !learned.all.read().contains(&reply) {
        return rsx! {};
    }
    let mut nav = learned.nav;
    rsx! {
        button { class: "mem-note", role: "status", onclick: move |_| nav.set(Page::Memory),
            Icon { glyph: Glyph::Memory }
            span { "{strings::MEMORY_UPDATED}" }
            Icon { glyph: Glyph::Chevron }
        }
    }
}
