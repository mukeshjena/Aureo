//! What the app remembers: every fact with its age, to change, delete or add to.

use dioxus::prelude::*;

use crate::config::strings;
use crate::memory::{own, LONGEST};
use crate::state::prompt::KEY_MEMORY_ENABLED;
use crate::state::session::Nav;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::memory::{self, Change, Fact, Origin};
use crate::storage::repos::settings;
use crate::ui::chat::under::learned::Learned;
use crate::ui::code::sheets::talks::ago;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::inline_confirm::InlineConfirm;
use crate::ui::components::page_header::PageHeader;
use crate::ui::components::toggle::Toggle;

/// "From a chat · 2 h ago", and "Changed" when the text is not the first one.
fn story(f: &Fact, now: i64) -> String {
    let from = match f.origin {
        Origin::Person => strings::MEMORY_FROM_YOU,
        Origin::Chat => strings::MEMORY_FROM_CHAT,
        Origin::Code => strings::MEMORY_FROM_CODE,
        Origin::Pilot => strings::MEMORY_FROM_PILOT,
        Origin::Unknown => "",
    };
    let when = ago(f.updated_at, now);
    let when = if f.updated_at > f.created_at {
        format!("{} {when}", strings::MEMORY_CHANGED)
    } else {
        when
    };
    if from.is_empty() {
        when
    } else {
        format!("{from} \u{b7} {when}")
    }
}

/// Why a text was not stored, for the person.
fn refused(ctx: &Ctx, text: &str) -> &'static str {
    let count = memory::list(&ctx.db, &ctx.owner_id).map_or(0, |all| all.len());
    match own(text) {
        None => strings::MEMORY_REFUSED,
        Some(_) if count >= memory::MOST => strings::MEMORY_FULL,
        Some(_) => strings::MEMORY_KNOWN,
    }
}

/// One change by the person; `true` when it was made. Says why when it was not.
pub fn change(ctx: &Ctx, change: Change) -> bool {
    let (change, text) = match change {
        Change::Add(text) => (own(&text).map(Change::Add), text),
        Change::Update { id, was, text } => {
            let new = own(&text).map(|text| Change::Update { id, was, text });
            (new, text)
        }
        gone @ Change::Remove { .. } => (Some(gone), String::new()),
    };
    let tally = change
        .and_then(|c| memory::apply(&ctx.db, &ctx.owner_id, &[c], Origin::Person, now_secs()).ok());
    let done = tally.is_some_and(|t| t.any());
    if !done && !text.is_empty() {
        crate::ui::toast(refused(ctx, &text));
    }
    done
}

/// One fact, or the box to change it in.
#[component]
fn FactRow(ctx: Ctx, fact: Fact, on_change: EventHandler<()>) -> Element {
    let mut draft = use_signal(|| None::<String>);
    let (start, was) = (fact.text.clone(), fact.clone());
    let (c_save, c_drop, gone) = (ctx.clone(), ctx, fact.clone());
    let save = move |_| {
        let text = draft.peek().clone().unwrap_or_default();
        let same = text.trim() == was.text;
        let update = Change::Update {
            id: was.id.clone(),
            was: was.text.clone(),
            text,
        };
        if same || change(&c_save, update) {
            draft.set(None);
            on_change.call(());
        }
    };
    if let Some(text) = draft() {
        return rsx! {
            div { class: "mem-row editing",
                textarea { rows: "3", maxlength: "{LONGEST}", value: "{text}", "aria-label": strings::EDIT, oninput: move |e| draft.set(Some(e.value())) }
                div { class: "mem-acts",
                    button { class: "outline", onclick: move |_| draft.set(None), "{strings::CANCEL}" }
                    button { class: "primary", disabled: text.trim().is_empty(), onclick: save, "{strings::SAVE}" }
                }
            }
        };
    }
    rsx! {
        div { class: "mem-row",
            div { class: "mem-fact",
                span { "{fact.text}" }
                small { class: "muted", {story(&fact, now_secs())} }
            }
            button { class: "icon", "aria-label": strings::EDIT, title: strings::EDIT, onclick: move |_| draft.set(Some(start.clone())), Icon { glyph: Glyph::Edit } }
            InlineConfirm { label: strings::DELETE_PROFILE.to_string(),
                on_confirm: move |()| {
                    change(&c_drop, Change::Remove { id: gone.id.clone(), was: gone.text.clone() });
                    on_change.call(());
                }
            }
        }
    }
}

/// Memory page.
#[component]
pub fn MemoryPage(ctx: Ctx, mut page: Nav) -> Element {
    let mut version = use_signal(|| 0u32);
    let _ = version();
    // Facts that are learned while the page is open show up by themselves.
    if let Some(learned) = try_use_context::<Learned>() {
        let _ = (learned.changes)();
    }
    let mut enabled = use_signal({
        let ctx = ctx.clone();
        move || ctx.memory_enabled()
    });
    let mut draft = use_signal(String::new);
    let mut sure = use_signal(|| false);
    let (c_on, c_add, c_all) = (ctx.clone(), ctx.clone(), ctx.clone());
    let mut facts = memory::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    facts.sort_by_key(|f| std::cmp::Reverse(f.updated_at));
    let count = facts.len();
    rsx! {
        main { class: "main",
            PageHeader { title: strings::MEMORY_PAGE.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column",
                div { class: "card-list",
                    Toggle { label: strings::MEMORY_ON.to_string(), hint: Some(strings::MEMORY_ON_HINT.to_string()), value: enabled(),
                        on_change: move |v| { enabled.set(v); let _ = settings::set_bool(&c_on.db, &c_on.owner_id, KEY_MEMORY_ENABLED, v); } }
                }
                form { class: "rename-row", onsubmit: move |e| {
                        e.prevent_default();
                        let text = draft.peek().clone();
                        if !text.trim().is_empty() && change(&c_add, Change::Add(text)) {
                            draft.set(String::new());
                            version += 1;
                        }
                    },
                    input { value: "{draft}", maxlength: "{LONGEST}", placeholder: strings::MEMORY_ADD_HINT, "aria-label": strings::MEMORY_ADD_HINT, oninput: move |e| draft.set(e.value()) }
                    button { class: "solid", r#type: "submit", disabled: draft.read().trim().is_empty(), "{strings::ADD}" }
                }
                if facts.is_empty() {
                    div { class: "mem-empty",
                        span { class: "mark-tile", Icon { glyph: Glyph::Memory } }
                        h2 { "{strings::MEMORY_EMPTY}" }
                        p { class: "muted", if enabled() { "{strings::MEMORY_EMPTY_HINT}" } else { "{strings::MEMORY_OFF_HINT}" } }
                    }
                } else {
                    div { class: "section-title mem-title", span { "{strings::MEMORY_LIST}" } span { "{count}" } }
                    div { class: "card-list mem-list",
                        for f in facts {
                            FactRow { key: "{f.id}", ctx: ctx.clone(), fact: f, on_change: move |()| version += 1 }
                        }
                    }
                    if sure() {
                        div { class: "mem-sure", role: "alertdialog", "aria-label": strings::CLEAR_MEMORY,
                            p { "{strings::MEMORY_CLEAR_SURE}" }
                            div { class: "mem-acts",
                                button { class: "outline", onclick: move |_| sure.set(false), "{strings::CANCEL}" }
                                button { class: "danger", onclick: move |_| { let _ = memory::clear(&c_all.db, &c_all.owner_id); sure.set(false); version += 1; }, "{strings::CLEAR_MEMORY}" }
                            }
                        }
                    } else {
                        button { class: "danger mem-clear", onclick: move |_| sure.set(true), Icon { glyph: Glyph::Trash } "{strings::CLEAR_MEMORY}" }
                    }
                }
                super::own_files::OwnFiles { ctx: ctx.clone() }
            } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fact_says_where_it_is_from_and_when_it_changed() {
        let mut f = Fact {
            id: "1".into(),
            text: "Likes tea".into(),
            created_at: 1_000,
            updated_at: 1_000,
            origin: Origin::Chat,
        };
        assert_eq!(story(&f, 1_000 + 7_200), "From a chat \u{b7} 2 h ago");
        f.updated_at = 4_600;
        assert_eq!(
            story(&f, 1_000 + 7_200),
            "From a chat \u{b7} Changed 1 h ago"
        );
        f.origin = Origin::Unknown;
        assert_eq!(story(&f, 4_600 + 7_200), "Changed 2 h ago");
    }
}
