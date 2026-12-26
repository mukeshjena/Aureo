//! Message list with a streaming tail, collapsible reasoning and copy actions.

use std::path::PathBuf;

use dioxus::prelude::*;

use crate::agent::run::Decision;
use crate::online::web::{sites, Looking};
use crate::online::{content, ran};

use crate::config::strings;
use crate::domain::{Message, MessageKind};
use crate::failover::notice;
use crate::made::Peek;
use crate::markdown::code_block::{copy_to_clipboard, share_or_copy};
use crate::markdown::rich::said;
use crate::services::metrics::footer_line;
use crate::services::versions::Position;
use crate::state::stream::Partial;
use crate::ui::chat::composer::Prefill;
use crate::ui::chat::sent::SentWords;
use crate::ui::chat::thinking::looked::{IconStack, LookingLine};
use crate::ui::chat::thinking::ran::{Busy, GoingStep, Said};
use crate::ui::chat::under::learned::MemoryNote;
use crate::ui::chat::under::viewer::{show, Acts, Shown, Source};
use crate::ui::chat_actions::commands::Going;
use crate::ui::chat_panels::metrics_bar::{Live, MetricsBar};
use crate::ui::chat_panels::versions::{RegenWith, VersionInfo, VersionSwitch};
use crate::ui::components::feedback::ask::ChatAsks;
use crate::ui::components::feedback::skeleton::{Shape, Skeleton};
use crate::ui::components::feedback::wave::{CompactedWave, Wave};
use crate::ui::components::forms::dropdown::Choice;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::learn::next::NextMessages;
use crate::ui::learn::Kept;
use crate::ui::sheets::voice::aloud::ReadButton;

/// Cost of one reply when its profile has known prices; never guessed.
fn reply_cost(m: &Message, prices: &std::collections::HashMap<String, (f64, f64)>) -> Option<f64> {
    let (pin, pout) = *prices.get(m.profile_id.as_deref()?)?;
    crate::services::metrics::cost(m.tokens_in?, m.tokens_out?, Some(pin), Some(pout))
}

#[component]
fn Assistant(
    m: Message,
    show_stats: bool,
    prices: std::collections::HashMap<String, (f64, f64)>,
    show_thinking: bool,
    can_regen: bool,
    on_regen: EventHandler<()>,
    /// Sends a message as the person.
    on_say: EventHandler<String>,
    /// The message that followed this reply.
    said: Option<String>,
    pos: Option<Position>,
    busy: bool,
    choices: Vec<Choice>,
    on_step: EventHandler<i32>,
    on_regen_with: EventHandler<String>,
    on_menu: EventHandler<()>,
    /// Shows all replies to this question beside each other.
    on_compare: EventHandler<()>,
    /// Goes on from here in a new chat.
    on_fork: EventHandler<()>,
    dir: PathBuf,
    sources: Vec<(String, String)>,
    on_sources: EventHandler<Vec<(String, String)>>,
) -> Element {
    let view = content::view(&m.content);
    let reply = view.reply.clone();
    // What is copied, shared and read aloud is the answer, not the way to it.
    let words = content::view(&ran::answer(&m.content)).text;
    let prefill = use_context::<Prefill>();
    let mut picking = use_signal(|| false);
    let listed = sources.clone();
    let kept = use_context::<Kept>();
    let (raw, shared) = (m.clone(), m.clone());
    let more = if crate::learn::roadmap::within(&m.content) {
        crate::ui::learn::strings::REDO
    } else {
        strings::CONTINUE_PROMPT
    };
    // Only the newest reply suggests something, and not while it asks or was cut off.
    let ended = can_regen && !m.truncated && !m.interrupted && view.asks.is_empty();
    let next = if ended && kept.suggests {
        view.next
    } else {
        Vec::new()
    };
    let stats = footer_line(
        m.tokens_in,
        m.tokens_out,
        m.total_ms,
        m.first_token_ms,
        reply_cost(&m, &prices),
    );
    rsx! {
        div { class: "msg assistant",
            for id in view.images { Picture { key: "{id}", dir: dir.clone(), id, save: true } }
            Said { content: reply, sources: sources.clone(), message: m.id.clone(), busy, on_say: Some(on_say), thoughts: if show_thinking { m.reasoning.clone() } else { String::new() }, secs: m.total_ms.map(|ms| u64::from(ms) / 1000) }
            if !view.asks.is_empty() { ChatAsks { asks: view.asks, answerable: can_regen && !m.truncated, said: said.map(|s| content::plain(&s)), on_say } }
            if m.interrupted { div { class: "muted", "{strings::INTERRUPTED}" } }
            if can_regen && m.truncated { button { class: "continue-btn", onclick: move |_| on_say.call(more.to_string()), "{strings::CONTINUE_REPLY}" } }
            if show_stats && !stats.is_empty() { div { class: "stats", "{stats}" } }
            div { class: "actions",
                if let Some(p) = pos { VersionSwitch { pos: p, disabled: busy, on_step, on_compare } }
                if !words.is_empty() {
                button { class: "icon", "aria-label": strings::COPY, onclick: move |_| { copy_to_clipboard(&said::readable(&content::ticked(&raw.content, &kept.now(&raw.id)))); crate::ui::copied(); }, Icon { glyph: Glyph::Copy } }
                ReadButton { id: m.id.clone(), text: words.clone() }
                button { class: "icon", "aria-label": strings::SHARE, onclick: move |_| share_or_copy(&said::readable(&content::ticked(&shared.content, &kept.now(&shared.id)))), Icon { glyph: Glyph::Share } }
                }
                button { class: "icon", disabled: busy, "aria-label": strings::BRANCH, title: strings::BRANCH, onclick: move |_| on_fork.call(()), Icon { glyph: Glyph::Fork } }
                if can_regen {
                    div { class: "regen-split",
                        button { class: "icon", "aria-label": strings::REGENERATE, onclick: move |_| on_regen.call(()), Icon { glyph: Glyph::Rotate } }
                        if choices.len() > 1 { button { class: if picking() { "icon caret open" } else { "icon caret" }, "aria-label": strings::REGENERATE_WITH, "aria-expanded": "{picking()}", onclick: move |_| picking.set(!picking()), Icon { glyph: Glyph::ChevronDown } } }
                    }
                }
                button { class: "icon", "aria-label": strings::MORE, onclick: move |_| on_menu.call(()), Icon { glyph: Glyph::DotsUp } }
                if !sources.is_empty() {
                    button { class: "sources-btn", onclick: move |_| on_sources.call(listed.clone()),
                        IconStack { urls: sites(sources.iter().map(|s| s.1.as_str())) }
                        "{strings::SOURCES}"
                    }
                }
            }
            MemoryNote { reply: m.id.clone() }
            NextMessages { list: next, on_say, on_edit: move |words: String| prefill.add(&words) }
            if can_regen && picking() { RegenWith { choices, on_close: move |()| picking.set(false), on_compare: move |()| { picking.set(false); on_compare.call(()); }, on_pick: move |id| { picking.set(false); on_regen_with.call(id); } } }
        }
    }
}

/// Messages drawn at first, and added each time the reader reaches the top.
const PAGE: usize = 20;

/// Where drawing starts in a chat of `total` messages with `shown` asked for.
fn window_start(total: usize, shown: usize) -> usize {
    total.saturating_sub(shown.max(PAGE))
}

/// The part of a chat a summary stands for.
#[derive(Debug, Clone, PartialEq)]
pub struct Compacted {
    /// The last message it covers.
    pub upto: String,
    pub auto: bool,
    pub from: u64,
    pub to: u64,
    pub summary: String,
}

/// A message, whether the compaction line follows it, and the sources under it.
type Row = (Message, bool, Vec<(String, String)>);

/// A stored picture, with a way to keep it outside the app.
#[component]
fn Picture(dir: PathBuf, id: String, save: bool) -> Element {
    // Read beside the screen: a large picture would hold up scrolling.
    let folder = dir.clone();
    let data = use_resource(move || {
        let (dir, id) = (folder.clone(), id.clone());
        async move {
            let read = tokio::task::spawn_blocking(move || content::load_picture(&dir, &id));
            read.await.ok().flatten()
        }
    });
    let Some(data) = data() else {
        return rsx! { div { class: "picture", Skeleton { rows: 1, shape: Shape::Picture } } };
    };
    let Some(src) = data else {
        return rsx! { div { class: "muted", "{strings::PICTURE_MISSING}" } };
    };
    let source = Source::Stored {
        dir,
        data: src.clone(),
    };
    let shown = Shown {
        name: strings::PICTURE.to_string(),
        about: String::new(),
        source: source.clone(),
        peek: Peek::Picture(src.clone()),
        pages: 0,
    };
    rsx! {
        div { class: "picture",
            button { class: "file-view", "aria-label": strings::PICTURE, onclick: move |_| show(shown.clone()), img { src: "{src}", alt: "" } }
            if save { Acts { source } }
        }
    }
}

/// Whether nothing on the screen tells that the model is at work.
fn quiet(p: &Partial, show_thinking: bool) -> bool {
    ran::ends_with_step(&p.text) || p.text.is_empty() && (!show_thinking || p.reasoning.is_empty())
}

/// Why the last reply failed.
fn failure(why: &str, on_retry: EventHandler<()>) -> Element {
    rsx! {
        div { class: "error", role: "alert", span { "{why}" }
            button { onclick: move |_| on_retry.call(()), "{strings::RETRY}" }
        }
    }
}

/// Renders stored messages plus the live partial reply.
#[component]
pub fn MessageList(
    messages: Vec<Message>,
    partial: Option<Partial>,
    waiting: bool,
    error: Option<String>,
    show_stats: bool,
    prices: std::collections::HashMap<String, (f64, f64)>,
    show_thinking: bool,
    live: Option<Live>,
    /// When the reply in progress was asked for.
    since: Option<std::time::Instant>,
    /// What was folded into a summary.
    folded: Option<Compacted>,
    /// Draws the whole chat, for finding words in it.
    #[props(default)]
    whole: bool,
    /// The model picked now.
    selected: Option<String>,
    on_retry: EventHandler<()>,
    busy: bool,
    on_regen: EventHandler<()>,
    on_say: EventHandler<String>,
    versions: VersionInfo,
    on_switch: EventHandler<(String, i32)>,
    on_regen_with: EventHandler<String>,
    on_compare: EventHandler<String>,
    on_menu: EventHandler<String>,
    on_fork: EventHandler<String>,
    /// A command of the reply in progress.
    going: Option<Going>,
    /// A web search of the reply in progress.
    looking: Option<Looking>,
    on_answer: EventHandler<Decision>,
    dir: PathBuf,
    status: Option<&'static str>,
    on_sources: EventHandler<Vec<(String, String)>>,
) -> Element {
    let last_chat = messages
        .iter()
        .rev()
        .find(|m| m.kind != MessageKind::Notice)
        .map(|m| m.id.clone());
    let names: Vec<_> = versions
        .choices
        .iter()
        .map(|(id, name, _)| (id.clone(), name.clone()))
        .collect();
    let switched = notice::lines(&messages);
    let (above, next) = notice::picks(&messages, &names, selected.as_deref());
    // How far back this chat has been opened. Switching to another chat forgets it; the
    // signal only asks for a redraw when the reader wants more.
    let mut opened = use_hook(|| CopyValue::new((String::new(), PAGE)));
    let mut more = use_signal(|| 0u32);
    let _ = more();
    let chat = messages.first().map(|m| m.id.clone()).unwrap_or_default();
    if opened.read().0 != chat {
        opened.set((chat, PAGE));
    }
    let shown = if whole { usize::MAX } else { opened.read().1 };
    let start = window_start(messages.len(), shown);
    // What the person wrote after each reply, which marks the answer to its question.
    let talk: Vec<&Message> = messages
        .iter()
        .filter(|m| m.kind != MessageKind::Notice)
        .collect();
    let mut answers: std::collections::HashMap<String, String> = talk
        .windows(2)
        .filter(|p| p[0].kind == MessageKind::Assistant && p[1].kind == MessageKind::User)
        .map(|p| (p[0].id.clone(), p[1].content.clone()))
        .collect();
    // Search sources belong under the reply, but are stored with the request.
    let mut found = Vec::new();
    let rows: Vec<Row> = messages
        .into_iter()
        .map(|m| {
            let d = folded.as_ref().is_some_and(|f| f.upto == m.id);
            let sources = match m.kind {
                MessageKind::User => {
                    found = content::view(&m.content).sources;
                    Vec::new()
                }
                // The reply has them itself when it searched.
                MessageKind::Assistant => match ran::sources(&m.content) {
                    own if own.is_empty() => found.clone(),
                    own => own,
                },
                MessageKind::Notice => Vec::new(),
            };
            (m, d, sources)
        })
        .collect::<Vec<Row>>();
    let rows: Vec<Row> = rows.into_iter().skip(start).collect();
    rsx! {
        div { class: "messages", role: "log", "aria-live": "polite",
            div { class: "column",
                if start > 0 {
                    // Scrolling near this loads the page above it; a tap does too.
                    div { class: "older", onclick: move |_| { opened.write().1 = shown + PAGE; more += 1; },
                        Skeleton { rows: 1, shape: Shape::Talk }
                    }
                }
                for (m, divider, sources) in rows {
                    if let Some(words) = above.get(&m.id) { Wave { text: words.clone() } }
                    match m.kind {
                        MessageKind::User => {
                            let switch_id = m.id.clone();
                            let menu_id = m.id.clone();
                            let pos = versions.positions.get(&m.id).copied();
                            let v = content::view(&m.content);
                            let held = menu_id.clone();
                            rsx! {
                                div { key: "{m.id}", class: "msg user",
                                    if v.draw { span { class: "asked", Icon { glyph: Glyph::Picture } "{strings::IMAGE_CHIP}" } }
                                    if v.find { span { class: "asked", Icon { glyph: Glyph::Globe } "{strings::SEARCH_CHIP}" } }
                                    for id in v.images { div { key: "{id}", oncontextmenu: { let held = held.clone(); move |e: Event<MouseData>| { e.prevent_default(); on_menu.call(held.clone()); } }, Picture { dir: dir.clone(), id, save: false } } }
                                    SentWords { text: v.text, on_menu: move |()| on_menu.call(menu_id.clone()) }
                                    if let Some(p) = pos { VersionSwitch { pos: p, disabled: busy, on_step: move |d| on_switch.call((switch_id.clone(), d)) } }
                                }
                            }
                        }
                        MessageKind::Assistant => {
                            let can_regen = !busy && last_chat.as_deref() == Some(m.id.as_str());
                            let pos = versions.positions.get(&m.id).copied();
                            let switch_id = m.id.clone();
                            let (menu_id, fork_id, both_id) = (m.id.clone(), m.id.clone(), m.id.clone());
                            let said = answers.remove(&m.id);
                            rsx! { Assistant { on_compare: move |()| on_compare.call(both_id.clone()), dir: dir.clone(), sources, on_sources, on_fork: move |()| on_fork.call(fork_id.clone()), on_menu: move |()| on_menu.call(menu_id.clone()), key: "{m.id}", m, show_stats, prices: prices.clone(), show_thinking, can_regen, on_regen, on_say, said, pos, busy, choices: versions.choices.clone(), on_step: move |d| on_switch.call((switch_id.clone(), d)), on_regen_with } }
                        }
                        MessageKind::Notice => rsx! { if let Some(line) = switched.get(&m.id) { Wave { key: "{m.id}", text: line.clone() } } },
                    }
                    if let Some(f) = folded.clone().filter(|_| divider) { CompactedWave { auto: f.auto, from: f.from, to: f.to, summary: f.summary } }
                }
                if let Some(words) = next { Wave { text: words } }
                if let Some(p) = partial {
                    div { class: "msg assistant",
                        // Something always moves: thoughts, words, or this line.
                        Said { content: p.text.clone(), sources: ran::sources(&p.text), thoughts: if show_thinking { p.reasoning.clone() } else { String::new() }, since }
                        if let Some(now) = looking.clone() { LookingLine { now } }
                        if quiet(&p, show_thinking) && status.is_none() && looking.is_none() && going.is_none() { Busy { label: strings::THINKING } }
                        if let Some(g) = going { GoingStep { going: g, on_answer } }
                        if let Some(s) = status { Busy { label: s } }
                        if let Some(l) = live { MetricsBar { live: l } }
                    }
                } else if waiting {
                    div { class: "msg waiting",
                        Busy { label: status.unwrap_or(strings::THINKING) }
                    }
                }
                if let Some(e) = error {
                    {failure(&e, on_retry)}
                }
            }
        }
        div { class: "jump-wrap", button { class: "jump-btn", "aria-label": strings::JUMP_TO_LATEST, Icon { glyph: Glyph::ChevronDown } } }
    }
}

#[cfg(test)]
mod tests {
    use super::{window_start, PAGE};

    #[test]
    fn long_chats_open_at_the_newest_page() {
        assert_eq!(window_start(5, PAGE), 0);
        assert_eq!(window_start(95, PAGE), 95 - PAGE);
        assert_eq!(window_start(95, PAGE * 2), 95 - PAGE * 2);
        assert_eq!(window_start(30, PAGE * 2), 0);
    }
}
