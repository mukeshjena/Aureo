//! The Market: everything that can be added to Aureo. Nothing in it is there until it is asked
//! for.

mod links;
mod starters;
pub mod tools;

use std::sync::{Mutex, PoisonError};

use dioxus::prelude::*;

use crate::agent::context::skills;
use crate::config::terminal_strings as text;
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::terminal::setup::tools::{self as known, Kind};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::page_header::PageHeader;

/// The shelf the page opens with, when another page leads to one.
static AT: Mutex<Option<&'static str>> = Mutex::new(None);

/// Makes the Market open with the shelf of this name.
pub fn open_at(shelf: &'static str) {
    *AT.lock().unwrap_or_else(PoisonError::into_inner) = Some(shelf);
}

fn first_shelf() -> Shelf {
    let at = AT.lock().unwrap_or_else(PoisonError::into_inner).take();
    let found = SHELVES.iter().find(|(_, name)| Some(*name) == at);
    found.map_or(Shelf::All, |(s, _)| *s)
}

/// Entries of a shelf shown on the first page; the rest comes with its own page.
const FIRST: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shelf {
    All,
    Skills,
    Links,
    Starters,
    Tools(Kind),
    Added,
}

const KINDS: [(Kind, &str); 5] = [
    (Kind::Language, text::LANGUAGES),
    (Kind::Framework, text::FRAMEWORKS),
    (Kind::Tool, text::TOOLS),
    (Kind::Data, text::DATA),
    (Kind::Deploy, text::DEPLOY),
];

const SHELVES: [(Shelf, &str); 10] = [
    (Shelf::All, text::ALL),
    (Shelf::Added, text::ADDED),
    (Shelf::Skills, text::SKILLS),
    (Shelf::Links, text::CONNECTIONS),
    (Shelf::Starters, text::STARTERS),
    (Shelf::Tools(Kind::Language), text::LANGUAGES),
    (Shelf::Tools(Kind::Framework), text::FRAMEWORKS),
    (Shelf::Tools(Kind::Tool), text::TOOLS),
    (Shelf::Tools(Kind::Data), text::DATA),
    (Shelf::Tools(Kind::Deploy), text::DEPLOY),
];

/// Whether any of `fields` holds the words that were typed.
fn holds(typed: &str, fields: &[&str]) -> bool {
    typed.is_empty() || fields.iter().any(|f| f.to_lowercase().contains(typed))
}

/// A colour of its own for every entry, always the same one.
fn hue(id: &str) -> u32 {
    let sum = id
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b.into()));
    sum % 360
}

/// The coloured tile in front of an entry.
#[component]
pub fn Tile(id: String, name: String) -> Element {
    let letters: String = {
        let mut words = name
            .split([' ', '-', '.'])
            .filter_map(|w| w.chars().next())
            .filter(|c| c.is_alphanumeric());
        match (words.next(), words.next()) {
            (Some(a), Some(b)) => format!("{a}{b}").to_uppercase(),
            _ => name.chars().take(2).collect(),
        }
    };
    rsx! { span { class: "shelf-mark hued", style: "--h: {hue(&id)}", "aria-hidden": "true", "{letters}" } }
}

/// The line above a shelf, with the way to all of it.
#[component]
fn Heading(label: String, more: Option<EventHandler<()>>) -> Element {
    rsx! {
        div { class: "shelf-head",
            div { class: "section-title", "{label}" }
            if let Some(go) = more { button { class: "link-btn", onclick: move |_| go.call(()), "{text::SEE_ALL}" Icon { glyph: Glyph::Chevron } } }
        }
    }
}

/// Skills to add with one tap.
#[component]
fn Skills(ctx: Ctx, list: Vec<skills::Skill>, turn: Signal<u32>) -> Element {
    let _ = turn();
    let mut turn = turn;
    let have = skills::added(&ctx);
    rsx! {
        div { class: "shelf-list",
            for s in list {
                {
                    let on = have.iter().any(|h| h.id == s.id);
                    let ctx = ctx.clone();
                    rsx! {
                        div { key: "{s.id}", class: "shelf-row",
                            Tile { id: s.id, name: s.name }
                            span { class: "shelf-text", strong { "{s.name}" } small { "{s.about}" } }
                            button { class: if on { "shelf-btn on" } else { "shelf-btn" }, "aria-pressed": "{on}", "aria-label": if on { "{text::REMOVE} {s.name}" } else { "{text::ADD} {s.name}" },
                                onclick: move |_| { skills::set(&ctx, s.id, !on); turn += 1; },
                                if on { Icon { glyph: Glyph::Check } "{text::IN_USE}" } else { "{text::TURN_ON}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Starters(ctx: Ctx, page: Nav, typed: String, most: usize) -> Element {
    let list = starters::ALL
        .iter()
        .filter(|s| holds(&typed, &[s.name, s.about]))
        .take(most);
    rsx! {
        div { class: "shelf-list",
            for s in list {
                {
                    let ctx = ctx.clone();
                    rsx! {
                        div { key: "{s.name}", class: "shelf-row",
                            Tile { id: s.name, name: s.name }
                            span { class: "shelf-text", strong { "{s.name}" } small { "{s.about}" } }
                            button { class: "shelf-btn", "aria-label": "{text::START} {s.name}", onclick: move |_| {
                                if let Err(e) = starters::begin(&ctx, page, s) { crate::ui::toast(&e); }
                            }, "{text::START}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn MarketPage(ctx: Ctx, mut page: Nav) -> Element {
    let mut words = use_signal(String::new);
    let mut shelf = use_signal(first_shelf);
    let turn = use_signal(|| 0u32);
    let state = tools::use_adding(turn);
    let links = links::use_links(&ctx);
    let typed = words.read().trim().to_lowercase();
    let at = shelf();
    let searching = !typed.is_empty();
    let only_added = at == Shelf::Added && !searching;
    let most = if at == Shelf::All && !searching {
        FIRST
    } else {
        usize::MAX
    };
    let shows = |s: Shelf| searching || only_added || at == Shelf::All || at == s;
    let more = move |s: Shelf| {
        (most == FIRST).then(|| {
            EventHandler::new(move |()| {
                shelf.set(s);
                document::eval("document.querySelector('.page')?.scrollTo(0, 0)");
            })
        })
    };
    let _ = (turn(), (links.turn)());
    let have = skills::added(&ctx);
    let skill_list: Vec<skills::Skill> = skills::ALL
        .into_iter()
        .filter(|s| holds(&typed, &[s.id, s.name, s.about]))
        .filter(|s| !only_added || have.contains(s))
        .take(most)
        .collect();
    let link_list = links.list(&typed, only_added, most);
    let any_starter = starters::ALL
        .iter()
        .any(|s| holds(&typed, &[s.name, s.about]));
    let kinds: Vec<(Kind, &str, Vec<&known::Tool>)> = KINDS
        .into_iter()
        .filter(|(k, _)| shows(Shelf::Tools(*k)))
        .map(|(k, label)| {
            let list = known::ALL
                .iter()
                .filter(|t| t.kind == k && holds(&typed, &[t.id, t.name, t.about]))
                .filter(|t| !only_added || known::has(t))
                .take(most)
                .collect();
            (k, label, list)
        })
        .filter(|(_, _, l): &(Kind, &str, Vec<&known::Tool>)| !l.is_empty())
        .collect();
    let hint = match at {
        _ if searching => "",
        Shelf::Skills => text::SKILLS_HINT,
        Shelf::Links => text::CONNECTIONS_HINT,
        Shelf::Starters => text::STARTERS_HINT,
        Shelf::Tools(_) => text::TERMINAL_HINT,
        _ => "",
    };
    let nothing = only_added && skill_list.is_empty() && link_list.is_empty() && kinds.is_empty();
    rsx! {
        main { class: "main",
            PageHeader { title: text::MARKET.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column shelf",
                label { class: "shelf-find", Icon { glyph: Glyph::Search }
                    input { r#type: "search", autocapitalize: "off", autocomplete: "off", spellcheck: "false", "aria-label": text::MARKET_FIND, placeholder: text::MARKET_FIND, value: "{words}", oninput: move |e| words.set(e.value()) }
                }
                if !searching {
                    div { class: "shelf-kinds", role: "tablist",
                        for (s, label) in SHELVES {
                            button { key: "{label}", role: "tab", "aria-selected": "{at == s}", class: if at == s { "chip on" } else { "chip" }, onclick: move |_| shelf.set(s), "{label}" }
                        }
                    }
                }
                tools::Preparing {}
                if !hint.is_empty() { p { class: "muted shelf-hint", "{hint}" } }
                if shows(Shelf::Skills) && !skill_list.is_empty() {
                    section { Heading { label: text::SKILLS, more: more(Shelf::Skills) } Skills { ctx: ctx.clone(), list: skill_list, turn } }
                }
                if shows(Shelf::Links) && !link_list.is_empty() {
                    section { Heading { label: text::CONNECTIONS, more: more(Shelf::Links) } links::Links { ctx: ctx.clone(), page, links, list: link_list } }
                }
                if shows(Shelf::Starters) && !only_added && any_starter {
                    section { Heading { label: text::STARTERS, more: more(Shelf::Starters) } Starters { ctx: ctx.clone(), page, typed: typed.clone(), most } }
                }
                for (k, label, list) in kinds {
                    section { key: "{label}",
                        Heading { label, more: more(Shelf::Tools(k)) }
                        tools::Tools { page, state, list: list.into_iter().map(|t| (t.id.to_string(), t.name.to_string(), t.about.to_string(), known::has(t))).collect::<Vec<_>>() }
                    }
                }
                if searching { tools::Packages { page, state, words } }
                if nothing { p { class: "muted center shelf-hint", "{text::NOTHING_ADDED}" } }
                if at == Shelf::Added && !searching { tools::Storage { state } }
            } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_found_by_any_of_their_words() {
        assert!(holds("", &["x"]) && holds("type", &["ts", "TypeScript"]));
        assert!(!holds("go", &["rust"]));
        assert!(hue("go") < 360 && hue("go") == hue("go") && hue("go") != hue("rust"));
        for s in &starters::ALL {
            assert_eq!(starters::ALL.iter().filter(|o| o.name == s.name).count(), 1);
        }
    }
}
