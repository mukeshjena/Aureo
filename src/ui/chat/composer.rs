//! Composer: rounded card with a growing text area, a token/time estimate and a round Send / Stop button.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::config::{care_strings as text, strings};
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

/// A file that was picked and copied into the app.
#[derive(Deserialize)]
pub struct Picked {
    pub name: String,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

impl Picked {
    /// Where its copy lies, when it could be taken in.
    pub fn path(&self) -> Option<std::path::PathBuf> {
        self.path.clone().map(Into::into)
    }

    /// Its words; reading a large one takes a moment.
    pub async fn read(&self) -> Result<crate::made::words::Read, String> {
        let Some(path) = self.path.clone() else {
            return Err(self.error.clone().unwrap_or_default());
        };
        let read = move || {
            let file = std::path::PathBuf::from(path);
            let out = crate::made::words::read(&file);
            if let Some(dir) = file.parent() {
                let _ = std::fs::remove_dir_all(dir);
            }
            out
        };
        let done = tokio::task::spawn_blocking(read).await;
        done.map_err(|e| e.to_string())?.map_err(str::to_string)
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
    let mut files = use_signal(Vec::<(String, String)>::new);
    // Files that are being read.
    let mut reading = use_signal(|| 0usize);
    let mut recording = use_signal(|| false);
    use_hook(|| {
        spawn(async move {
            let mut ev = document::eval(
                "window.aureoFiles = l => dioxus.send(l); await new Promise(() => {});",
            );
            while let Ok(list) = ev.recv::<Vec<Picked>>().await {
                for one in list {
                    if files.peek().len() >= drafts::MAX_FILES {
                        crate::ui::toast(text::TOO_MANY);
                        break;
                    }
                    reading += 1;
                    let got = one.read().await;
                    reading -= 1;
                    match got {
                        Ok(read) => {
                            let room = drafts::MAX_PHOTOS.saturating_sub(page.photos.peek().len());
                            let pages = read.pictures.into_iter().take(room);
                            page.photos.write().extend(pages);
                            files.write().push((one.name, read.words));
                        }
                        Err(why) => crate::ui::toast(&format!("{}: {why}", one.name)),
                    }
                }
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
            files.set(kept.files);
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
            files: files(),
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
        let given = !files.peek().is_empty();
        if reading() == 0 && (!t.is_empty() || given || !page.photos.peek().is_empty()) {
            for (name, body) in files.take() {
                t = format!(
                    "{t}\n\n[{}: {name}]\n```\n{body}\n```",
                    strings::ATTACHED_FILE
                );
            }
            let t = t.trim_start().to_string();
            sent.now();
            // Sending may turn "new chat" into a stored one, so this place is cleared by name.
            drafts::set(&place.peek(), "");
            drafts::set_things(&place.peek(), Default::default());
            on_send.call(t);
            text.set(String::new());
        }
    };
    let typed = !text.read().trim().is_empty()
        || !page.photos.read().is_empty()
        || !files.read().is_empty();
    // There are words from another app to do something with.
    let quick = !busy
        && drafts::is_brought(&place.read())
        && (!files.read().is_empty() || !text.read().trim().is_empty());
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
        Tool::Draw => text::DRAW_PLACEHOLDER,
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
                    if !page.photos.read().is_empty() || !files.read().is_empty() || reading() > 0 || tool != Tool::None {
                        div { class: "tray",
                            for (i, photo) in (page.photos)().into_iter().enumerate() {
                                div { class: "thumb", key: "{i}",
                                    img { src: "{photo}", alt: "" }
                                    button { "aria-label": strings::REMOVE_ATTACHMENT, onclick: move |_| page.photos.write().retain({ let mut at = 0; move |_| { at += 1; at != i + 1 } }), Icon { glyph: Glyph::Close } }
                                }
                            }
                            for (i, (name, _)) in files().into_iter().enumerate() {
                                button { key: "{name}{i}", class: "tag", "aria-label": "{strings::REMOVE_ATTACHMENT} {name}", onclick: move |_| { files.write().remove(i); },
                                    Icon { glyph: Glyph::Paperclip } span { "{name}" } Icon { glyph: Glyph::Close } }
                            }
                            if reading() > 0 { span { class: "tag", role: "status", span { "{text::READING}" } } }
                            if tool != Tool::None {
                                button { class: "tag tool", "aria-label": strings::REMOVE_ATTACHMENT, onclick: move |_| page.tool.set(Tool::None),
                                    if tool == Tool::Draw { Icon { glyph: Glyph::Sparkle } span { "{text::DRAW_CHIP}" } }
                                    else { Icon { glyph: Glyph::Globe } span { "{strings::SEARCH_CHIP}" } }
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
