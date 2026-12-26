//! The message box of a coding project.

pub mod menu;

use dioxus::prelude::*;

use super::desk::{model_label, models, short, Desk};
use crate::agent::context::helpers::{orders, written_out};
use crate::agent::context::{self, skills, window_for};
use crate::agent::run;
use crate::agent::workspace::Workspace;
use crate::config::{code_strings as text, strings};
use crate::state::session::Sheet;
use crate::state::Ctx;
use crate::storage::repos::code::{self, Entry};
use crate::ui::chat::dictation::Dictation;
use crate::ui::components::forms::tap::Sent;
use crate::ui::components::icon::{Glyph, Icon};
pub use menu::Command;
use menu::{hints, mention, typed_out, Pick};

/// The three ways of working: label, what it means, icon, auto, plan.
const MODES: [(&str, &str, Glyph, bool, bool); 3] = [
    (text::ASK, text::ASK_HINT, Glyph::Shield, false, false),
    (text::AUTO, text::AUTO_HINT, Glyph::Bolt, true, false),
    (text::PLAN, text::PLAN_HINT, Glyph::Tasks, false, true),
];

/// Chooses between asking, changing at once and only planning.
#[component]
fn ModePick(auto: bool, plan: bool, on_pick: EventHandler<(bool, bool)>) -> Element {
    let mut open = use_signal(|| false);
    let now = match (auto, plan) {
        (_, true) => 2,
        (true, _) => 1,
        _ => 0,
    };
    let (label, hint, glyph, ..) = MODES[now];
    rsx! {
        div { class: "mode-wrap",
            button { class: "chip mode m{now}", title: "{hint}", "aria-haspopup": "menu", "aria-expanded": "{open()}", onclick: move |_| open.set(!open()),
                Icon { glyph } span { "{label}" } Icon { glyph: Glyph::ChevronDown }
            }
            if open() {
                div { class: "backdrop", onclick: move |_| open.set(false) }
                div { class: "menu-up", role: "menu",
                    for (i, (label, hint, glyph, a, p)) in MODES.into_iter().enumerate() {
                        button { key: "{label}", role: "menuitemradio", "aria-checked": "{i == now}", class: if i == now { "menu-row on" } else { "menu-row" },
                            onclick: move |_| { open.set(false); on_pick.call((a, p)); },
                            Icon { glyph }
                            span { class: "grow", strong { "{label}" } small { "{hint}" } }
                            if i == now { Icon { glyph: Glyph::Check } }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn Composer(
    ctx: Ctx,
    id: String,
    desk: Desk,
    entries: Memo<Vec<Entry>>,
    version: u32,
    on_send: EventHandler<String>,
    on_command: EventHandler<Command>,
) -> Element {
    let _ = version;
    let mut draft = desk.draft;
    let mut at = use_signal(|| 0usize);
    let mut closed = use_signal(|| false);
    let mut recording = use_signal(|| false);
    let running = use_memo(move || desk.live.read().running);
    let project = code::get(&ctx.db, &ctx.owner_id, &id);
    let root = project.as_ref().map(|p| p.root.clone()).unwrap_or_default();
    let own_root = root.clone();
    // File names are read once `@` is typed, and again for the next mention.
    let naming = use_memo(move || mention(&draft.read()).is_some());
    let files = use_resource(move || {
        let (wanted, root) = (naming(), root.clone());
        async move {
            if !wanted {
                return Vec::new();
            }
            let read = move || Workspace::open(&root).files(600).unwrap_or_default();
            let list = tokio::task::spawn_blocking(read).await.unwrap_or_default();
            list.into_iter().map(|(p, _)| p).collect::<Vec<_>>()
        }
    });
    // The project's own commands and helpers, read when a command is begun.
    let ordering = use_memo(move || draft.read().starts_with('/'));
    let c_own = ctx.clone();
    let own = use_resource(move || {
        let (wanted, root) = (ordering(), own_root.clone());
        let picked = skills::orders(&c_own);
        async move {
            if !wanted {
                return Vec::new();
            }
            let read = move || orders(&Workspace::open(&root));
            let mut list = tokio::task::spawn_blocking(read).await.unwrap_or_default();
            list.extend(picked);
            list
        }
    });
    let Some(project) = project else {
        return rsx! {};
    };
    let (_, active) = models(&ctx, &project);
    let window = active.as_ref().map_or(0, |p| window_for(&ctx, p));
    let model = active
        .as_ref()
        .map(model_label)
        .unwrap_or_else(|| text::NO_MODEL_SHORT.into());
    let used = context::tokens(&entries.read(), ctx.cfg.estimator.chars_per_token);
    let used = (used * 100 / u64::from(window.max(1))).min(100);

    let words = draft();
    let list = if closed() {
        Vec::new()
    } else {
        hints(
            &words,
            files.read().as_deref().unwrap_or_default(),
            own.read().as_deref().unwrap_or_default(),
        )
    };
    let chosen = at().min(list.len().saturating_sub(1));
    let mut take = move |pick: Pick| {
        at.set(0);
        match pick {
            Pick::Do(c) => {
                draft.set(String::new());
                on_command.call(c);
            }
            Pick::Text(t) => {
                draft.set(t);
                let _ = document::eval("var t=document.querySelector('.code-composer textarea');if(t){t.focus();setTimeout(function(){t.selectionStart=t.selectionEnd=t.value.length},30)}");
            }
        }
    };
    let sent = use_hook(Sent::new);
    let mut send = move || {
        let words = draft.peek().trim().to_string();
        if words.is_empty() {
            return;
        }
        if let Some(c) = typed_out(&words) {
            draft.set(String::new());
            return on_command.call(c);
        }
        sent.now();
        let order = written_out(own.peek().as_deref().unwrap_or_default(), &words);
        draft.set(String::new());
        on_send.call(order.unwrap_or(words));
    };
    let typed = !words.trim().is_empty();
    let keys = list.clone();
    let asked = desk.live.read().question.is_some();
    rsx! {
        div { class: "code-composer",
            if !list.is_empty() {
                div { class: "hints", role: "listbox",
                    for (i, h) in list.into_iter().enumerate() {
                        button { key: "{h.label}{h.detail}", role: "option", "aria-selected": "{i == chosen}", class: if i == chosen { "hint on" } else { "hint" },
                            onclick: move |_| take(h.pick.clone()),
                            strong { "{h.label}" } span { class: "muted", "{h.detail}" }
                        }
                    }
                }
            }
            if recording() {
                Dictation { on_end: move |(said, now): (String, bool)| {
                    recording.set(false);
                    if !said.is_empty() {
                        let before = draft.peek().trim_end().to_string();
                        draft.set(if before.is_empty() { said } else { format!("{before} {said}") });
                        if now { send(); }
                    }
                } }
            } else {
                textarea { "aria-label": text::DESCRIBE, rows: "1", value: "{words}",
                    placeholder: if asked { text::ASK_OPEN } else if running() { text::DESCRIBE_MORE } else { text::DESCRIBE },
                    oninput: move |e| { closed.set(false); at.set(0); draft.set(e.value()); },
                    onkeydown: move |e| {
                        let n = keys.len();
                        match e.key() {
                            Key::ArrowDown if n > 0 => { e.prevent_default(); at.set((chosen + 1) % n); }
                            Key::ArrowUp if n > 0 => { e.prevent_default(); at.set((chosen + n - 1) % n); }
                            Key::Escape if n > 0 => { e.prevent_default(); e.stop_propagation(); closed.set(true); }
                            Key::Tab if n > 0 => { e.prevent_default(); take(keys[chosen].pick.clone()); }
                            // A keyboard sends with Enter; on phones Enter stays a new line.
                            Key::Enter if !cfg!(target_os = "android") && !e.modifiers().shift() && !e.is_composing() => {
                                e.prevent_default();
                                if n > 0 { take(keys[chosen].pick.clone()); } else { send(); }
                            }
                            _ => {}
                        }
                    }
                }
            }
            div { class: "code-tools",
                ModePick { auto: project.auto, plan: project.plan, on_pick: move |(a, p)| on_command.call(Command::Mode(a, p)) }
                button { class: "chip model-chip", title: "{model}", onclick: move |_| desk.sheet(Sheet::CodeModel),
                    span { class: "mname", "{model}" } Icon { glyph: Glyph::ChevronDown } }
                span { class: "space" }
                button { class: "ctx-meter", title: "{used}% {text::CONTEXT_USED} {short(window)}", "aria-label": "{used}% {text::CONTEXT_USED} {short(window)}", onclick: move |_| desk.sheet(Sheet::CodeContext),
                    span { class: "ring", style: "--p: {used}" } "{used}%" }
                if !running() && !typed && !recording() {
                    button { class: "round-btn quiet", "aria-label": strings::VOICE_INPUT, title: strings::VOICE_INPUT, onclick: move |_| recording.set(true), Icon { glyph: Glyph::Mic } }
                }
                if running() {
                    button { class: "round-btn", "aria-label": text::STOP, title: text::STOP, onclick: move |_| {
                        if sent.just_now() { return; }
                        // Messages the agent has not read come back to the box.
                        let at = desk.place();
                        let back = run::take_back(&at).join("\n\n");
                        run::stop(&at);
                        // Builds and tests it started end with it; servers have a button of their own.
                        crate::agent::jobs::stop_all(&at, false);
                        if !back.is_empty() && draft.peek().trim().is_empty() { draft.set(back); }
                    }, Icon { glyph: Glyph::Stop } }
                }
                if typed || (!running() && recording()) {
                    button { class: "round-btn send", "aria-label": strings::SEND_LABEL, disabled: !typed, onclick: move |_| send(), Icon { glyph: Glyph::Send } }
                }
            }
        }
    }
}
