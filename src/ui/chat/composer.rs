//! Composer: rounded card with a growing text area, a token/time estimate and a round Send / Stop button.

use dioxus::prelude::*;

use crate::config::strings;
use crate::services::metrics::{estimate_tokens, estimate_wait_secs};
use crate::state::session::{drafts, Nav, Target, Tool};
use crate::ui::chat::dictation::Dictation;
use crate::ui::chat_head::brought::QuickAsk;
use crate::ui::components::forms::tap::Sent;
use crate::ui::components::icon::{Glyph, Icon};

/// Inputs for the pre-send estimate.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct EstimateInputs {
    pub history_tokens: u32,
    pub chars_per_token: f64,
    pub prompt_tps: Option<f64>,
    pub gen_tps: Option<f64>,
    pub expected_out: u32,
}

/// Message input. `on_send` receives the text; `on_stop` cancels generation.
/// Puts words into the message box from elsewhere on the page.
#[derive(Clone, Copy)]
pub struct Prefill {
    pub words: Signal<Option<String>>,
    place: Signal<String>,
}

impl Prefill {
    pub fn new(place: Signal<String>) -> Self {
        let words = Signal::new(None);
        Self { words, place }
    }

    /// Adds words to those that are there, and puts the cursor behind them.
    pub fn add(mut self, words: &str) {
        let there = drafts::get(&self.place.peek());
        let all = format!("{}\n{words}", there.trim_end());
        self.words.set(Some(all.trim_start().to_string()));
        crate::ui::focus_box();
    }
}

#[component]
pub fn Composer(
    /// The open chat, for keeping what is typed with it.
    chat: ReadSignal<Option<String>>,
    busy: bool,
    estimate: EstimateInputs,
    show_estimate: bool,
    on_send: EventHandler<String>,
    on_stop: EventHandler<()>,
    mut prefill: Signal<Option<String>>,
    on_plus: EventHandler<()>,
    mut page: Nav,
) -> Element {
    let mut text = use_signal(String::new);
    // The conversation the words belong to.
    let mut place = use_signal(String::new);
    let mut attachment = use_signal(|| None::<(String, String)>);
    let mut recording = use_signal(|| false);
    use_hook(|| {
        spawn(async move {
            let mut ev = document::eval(
                "window.aureoFile = (n, t) => dioxus.send([n, t]); await new Promise(() => {});",
            );
            while let Ok(a) = ev.recv::<(String, String)>().await {
                attachment.set(Some(a));
            }
        });
    });
    use_hook(move || {
        spawn(async move {
            let mut ev = document::eval(
                "window.aureoPhoto = (u) => dioxus.send(u); await new Promise(() => {});",
            );
            while let Ok(photo) = ev.recv::<String>().await {
                if page.photos.peek().len() < drafts::MAX_PHOTOS {
                    page.photos.write().push(photo);
                }
            }
        });
    });
    use_effect(move || {
        let now = drafts::place(chat().as_deref(), (page.brought)());
        if *place.peek() != now {
            text.set(drafts::get(&now));
            let kept = drafts::things(&now);
            attachment.set(kept.file);
            page.photos.set(kept.photos);
            page.tool.set(kept.tool);
            page.place.set(now.clone());
            place.set(now);
        }
    });
    use_effect(move || {
        let go = chat().map(|id| Target::Chat(id).to_string());
        crate::platform::on_screen(&go.unwrap_or_default());
    });
    use_drop(move || {
        if let Some(id) = chat.peek().clone() {
            crate::platform::off_screen(&Target::Chat(id).to_string());
        }
    });
    use_effect(move || drafts::set(&place.peek(), &text.read()));
    use_effect(move || {
        let things = drafts::Things {
            file: attachment(),
            photos: (page.photos)(),
            tool: (page.tool)(),
        };
        // Before the first message box is known there is nothing to keep.
        if !place.peek().is_empty() {
            drafts::set_things(&place.peek(), things);
        }
    });
    use_effect(move || {
        if let Some(t) = prefill() {
            text.set(t);
            prefill.set(None);
        }
    });
    let sent = use_hook(Sent::new);
    // `lead` is what a quick choice asks about the words in the box.
    let mut send = move |lead: Option<String>| {
        let mut t = text.read().trim().to_string();
        if let Some(lead) = lead {
            t = format!("{lead}\n\n{t}").trim_end().to_string();
        }
        if !t.is_empty() || !page.photos.peek().is_empty() {
            if let Some((name, body)) = attachment.take() {
                t = format!(
                    "{t}\n\n[{}: {name}]\n```\n{body}\n```",
                    strings::ATTACHED_FILE
                );
            }
            sent.now();
            // Sending may turn "new chat" into a stored one, so this place is cleared by name.
            drafts::set(&place.peek(), "");
            drafts::set_things(&place.peek(), Default::default());
            on_send.call(t);
            text.set(String::new());
        }
    };
    let typed = !text.read().trim().is_empty() || !page.photos.read().is_empty();
    // There are words from another app to do something with.
    let quick = !busy
        && drafts::is_brought(&place.read())
        && (attachment.read().is_some() || !text.read().trim().is_empty());
    let prompt_tokens =
        estimate.history_tokens + estimate_tokens(&text.read(), estimate.chars_per_token);
    let wait = match estimate_wait_secs(
        prompt_tokens,
        estimate.expected_out,
        estimate.prompt_tps,
        estimate.gen_tps,
    ) {
        Some((lo, hi)) => format!("{} {lo:.0} to {hi:.0} s", strings::ESTIMATE_PREFIX),
        None => strings::NO_ESTIMATE.to_string(),
    };
    let tool = (page.tool)();
    let placeholder = match tool {
        Tool::Search => strings::TOOL_SEARCH_PLACEHOLDER,
        Tool::None => strings::COMPOSER_PLACEHOLDER,
    };
    rsx! {
        div { class: "composer",
            if quick {
                QuickAsk {
                    on_pick: move |lead| send(Some(lead)),
                    on_drop: move |()| {
                        let number = *page.brought.peek();
                        drafts::drop_brought(number);
                        page.brought.set(number + 1);
                    },
                }
            }
            div { class: "bar",
                div { class: "pill",
                    if !page.photos.read().is_empty() || attachment().is_some() || tool != Tool::None {
                        div { class: "tray",
                            for (i, photo) in (page.photos)().into_iter().enumerate() {
                                div { class: "thumb", key: "{i}",
                                    img { src: "{photo}", alt: "" }
                                    button { "aria-label": strings::REMOVE_ATTACHMENT, onclick: move |_| page.photos.write().retain({ let mut at = 0; move |_| { at += 1; at != i + 1 } }), Icon { glyph: Glyph::Close } }
                                }
                            }
                            if let Some((name, _)) = attachment() {
                                button { class: "tag", "aria-label": strings::REMOVE_ATTACHMENT, onclick: move |_| attachment.set(None),
                                    Icon { glyph: Glyph::Paperclip } span { "{name}" } Icon { glyph: Glyph::Close } }
                            }
                            if tool != Tool::None {
                                button { class: "tag tool", "aria-label": strings::REMOVE_ATTACHMENT, onclick: move |_| page.tool.set(Tool::None),
                                    Icon { glyph: Glyph::Globe }
                                    span { "{strings::SEARCH_CHIP}" }
                                    Icon { glyph: Glyph::Close } }
                            }
                        }
                    }
                    if recording() {
                        Dictation {
                            on_end: move |(said, now): (String, bool)| {
                                recording.set(false);
                                if said.is_empty() {
                                    return;
                                }
                                let mut t = text.peek().trim_end().to_string();
                                if !t.is_empty() {
                                    t.push(' ');
                                }
                                t.push_str(&said);
                                text.set(t);
                                if now && !busy {
                                    send(None);
                                }
                            },
                        }
                    } else {
                        div { class: if busy { "line busy" } else if typed { "line typed" } else { "line" },
                            if !busy {
                                button { class: "round plus", "aria-label": strings::ADD_TO_CHAT, onclick: move |_| on_plus.call(()), Icon { glyph: Glyph::Plus } }
                            }
                            textarea {
                                rows: "1",
                                placeholder,
                                "aria-label": placeholder,
                                value: "{text}",
                                oninput: move |e| text.set(e.value()),
                                onkeydown: move |e| {
                                    let enter_sends = !cfg!(target_os = "android");
                                    if enter_sends && e.key() == Key::Enter && !e.modifiers().shift() && !busy {
                                        e.prevent_default();
                                        send(None);
                                    }
                                },
                            }
                            if !busy && !typed {
                                button { class: "round mic", "aria-label": strings::VOICE_INPUT, onclick: move |_| recording.set(true), Icon { glyph: Glyph::Mic } }
                            }
                            if busy {
                                button { class: "round main-act", "aria-label": strings::STOP_LABEL, onclick: move |_| if !sent.just_now() { on_stop.call(()) }, Icon { glyph: Glyph::Stop } }
                            } else if typed {
                                button { class: "round main-act", "aria-label": strings::SEND_LABEL, onclick: move |_| send(None), Icon { glyph: Glyph::Send } }
                            }
                        }
                    }
                }
            }
            if show_estimate && !text.read().trim().is_empty() {
                div { class: "estimate", "\u{2248} {prompt_tokens} {strings::TOKENS_WORD} {strings::IN_WORD} \u{b7} {wait}" }
            }
        }
    }
}
