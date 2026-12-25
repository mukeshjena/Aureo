//! Voice conversation: listen, answer out loud sentence by sentence as the reply arrives,
//! listen again. Everything said is kept in the chat like typed messages.

pub mod aloud;
pub mod settings;

use std::time::Duration;

use dioxus::prelude::*;

use crate::config::strings;
use crate::domain::MessageKind;
use crate::markdown::aloud::{speak_end, speakable, unsaid};
use crate::online::{content, ran, ran::before_tag};
use crate::state::session::Nav;
use crate::state::{versions, Ctx};
use crate::ui::chat_actions::runs::Runs;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::layout::shell::PhoneView;
use crate::ui::sheets::attach::pick_photo;
use crate::ui::sheets::Popup;
use settings::VoiceSettings;

/// How many silent rounds pass before the microphone rests until tapped.
const MAX_SILENCES: u8 = 8;
/// Breathing space before the microphone opens again, so the recogniser is ready.
const AGAIN: Duration = Duration::from_millis(120);

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Listening,
    Thinking,
    Speaking,
}

impl Phase {
    fn class(self) -> &'static str {
        match self {
            Self::Idle => "orb idle",
            Self::Listening => "orb listening",
            Self::Thinking => "orb thinking",
            Self::Speaking => "orb speaking",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Idle => strings::TAP_TO_SPEAK,
            Self::Listening => strings::LISTENING,
            Self::Thinking => strings::THINKING,
            Self::Speaking => strings::SPEAKING,
        }
    }
}

/// The signals one conversation turn moves through.
#[derive(Clone, Copy)]
struct Talk {
    phase: Signal<Phase>,
    heard: Signal<String>,
    said: Signal<String>,
    note: Signal<Option<String>>,
    muted: Signal<bool>,
    /// A menu over the voice screen is open, so the microphone waits.
    paused: Signal<bool>,
    silences: Signal<u8>,
    /// A question was sent and its answer is not fully queued for speech yet.
    awaiting: Signal<bool>,
    /// Speech is queued or playing.
    audible: Signal<bool>,
    /// What of the answer is queued for speech already.
    spoken: Signal<String>,
}

impl Talk {
    fn listen(mut self) {
        if *self.muted.peek() || *self.paused.peek() {
            self.phase.set(Phase::Idle);
        } else if crate::platform::listen() {
            self.heard.set(String::new());
            self.phase.set(Phase::Listening);
        } else {
            self.phase.set(Phase::Idle);
            self.note.set(Some(strings::VOICE_UNAVAILABLE.to_string()));
        }
    }

    /// Silences speech and the microphone before something new is said.
    fn hush(mut self) {
        crate::platform::stop_listening();
        crate::platform::stop_speaking();
        self.awaiting.set(false);
        self.audible.set(false);
    }

    fn ask(mut self, text: String, on_send: EventHandler<String>) {
        self.hush();
        self.note.set(None);
        self.silences.set(0);
        self.heard.set(text.clone());
        self.said.set(String::new());
        self.spoken.set(String::new());
        self.phase.set(Phase::Thinking);
        on_send.call(text);
        self.awaiting.set(true);
    }

    fn say(mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        if crate::platform::voice_queue(text) {
            self.audible.set(true);
            self.phase.set(Phase::Speaking);
        }
    }
}

/// What can be said of an answer that is still being written, and whether that part is complete
/// because a search follows it.
fn so_far(live: &str) -> (String, bool) {
    let plain = content::plain(live);
    let words = before_tag(&plain);
    let whole = words.len() < plain.trim_end().len() || ran::ends_with_step(live);
    (speakable(words), whole)
}

#[component]
pub fn VoiceMode(
    ctx: Ctx,
    mut page: Nav,
    mut view: Signal<PhoneView>,
    mut spoken_turn: Signal<bool>,
    runs: Runs,
    current: Signal<Option<String>>,
    on_send: EventHandler<String>,
    on_stop: EventHandler<()>,
) -> Element {
    let talk = Talk {
        phase: use_signal(|| Phase::Idle),
        heard: use_signal(String::new),
        said: use_signal(String::new),
        note: use_signal(|| None),
        muted: use_signal(|| false),
        paused: use_signal(|| false),
        silences: use_signal(|| 0),
        awaiting: use_signal(|| false),
        audible: use_signal(|| false),
        spoken: use_signal(String::new),
    };
    let mut typed = use_signal(String::new);
    let mut adding = use_signal(|| false);
    let mut options = use_signal(|| false);
    let mut captions = use_signal(|| true);
    let mut ask = use_signal(|| false);

    use_hook(move || {
        spoken_turn.set(true);
        aloud::quiet();
        ask.set(aloud::must_ask());
        crate::platform::voice_screen(true);
        spawn(async move {
            let mut ev = document::eval(
                "window.aureoHeard = (t) => dioxus.send(['heard', t]);
                 window.aureoPartial = (t) => dioxus.send(['partial', t]);
                 window.aureoSpoke = () => dioxus.send(['spoke', '']);
                 window.aureoIdle = () => dioxus.send(['idle', '']);
                 window.aureoDenied = () => dioxus.send(['denied', '']);
                 window.aureoLevel = (v) => { const o = document.querySelector('.voice .orb'); if (o) o.style.setProperty('--level', v); };
                 await new Promise(() => {});",
            );
            let mut talk = talk;
            while let Ok((kind, text)) = ev.recv::<(String, String)>().await {
                let phase = *talk.phase.peek();
                match kind.as_str() {
                    "heard" if !text.trim().is_empty() && phase == Phase::Listening => {
                        talk.ask(text, on_send)
                    }
                    "partial" if phase == Phase::Listening => talk.heard.set(text),
                    "denied" => {
                        talk.note.set(Some(strings::VOICE_DENIED.to_string()));
                        talk.phase.set(Phase::Idle);
                    }
                    "spoke" => {
                        talk.audible.set(false);
                        if phase == Phase::Speaking {
                            if *talk.awaiting.peek() {
                                talk.phase.set(Phase::Thinking);
                            } else {
                                talk.listen();
                            }
                        }
                    }
                    "idle" if phase == Phase::Listening => {
                        let quiet = *talk.silences.peek() + 1;
                        talk.silences.set(quiet);
                        if quiet < MAX_SILENCES {
                            tokio::time::sleep(AGAIN).await;
                            if *talk.phase.peek() == Phase::Listening {
                                talk.listen();
                            }
                        } else {
                            talk.phase.set(Phase::Idle);
                        }
                    }
                    _ => {}
                }
            }
        });
        talk.listen();
    });

    // Speaks each finished sentence while the model is still writing the next one.
    let busy = move || {
        let open = current.peek().clone();
        open.is_some_and(|id| runs.is_running(&id))
    };
    let store = ctx.clone();
    use_effect(move || {
        let chat = current().unwrap_or_default();
        let reply = runs.reply(&chat);
        let running = reply.is_some();
        let live = reply.and_then(|r| r.partial).map(|p| p.text);
        let mut talk = talk;
        if !*talk.awaiting.peek() {
            return;
        }
        let done = talk.spoken.peek().clone();
        if running {
            let Some(live) = live else { return };
            let (text, whole) = so_far(&live);
            let rest = unsaid(&text, &done);
            let end = if whole { rest.len() } else { speak_end(rest) };
            if end > 0 {
                talk.say(&rest[..end]);
                talk.spoken.write().push_str(&rest[..end]);
                talk.said.set(text);
            }
            return;
        }
        talk.awaiting.set(false);
        if let Some(why) = runs.error(&chat) {
            talk.note.set(Some(why));
            talk.phase.set(Phase::Idle);
            return;
        }
        let reply = versions::load(&store, &chat)
            .1
            .last()
            .filter(|m| m.kind == MessageKind::Assistant)
            .map(|m| speakable(&content::plain(&m.content)));
        if let Some(reply) = reply {
            talk.say(unsaid(&reply, &done));
            talk.said.set(reply);
        }
        if !*talk.audible.peek() {
            talk.listen();
        }
    });

    use_drop(move || {
        crate::platform::stop_listening();
        crate::platform::stop_speaking();
        crate::platform::voice_screen(false);
        spoken_turn.set(false);
        document::eval(
            "window.aureoHeard = window.aureoPartial = window.aureoSpoke = window.aureoIdle = window.aureoLevel = window.aureoDenied = null;",
        );
    });

    use_effect(move || {
        let covered = options() || adding();
        let mut talk = talk;
        if covered == *talk.paused.peek() {
            return;
        }
        talk.paused.set(covered);
        let phase = *talk.phase.peek();
        if covered && phase == Phase::Listening {
            crate::platform::stop_listening();
            talk.phase.set(Phase::Idle);
        } else if !covered && phase == Phase::Idle && !*talk.awaiting.peek() {
            talk.listen();
        }
    });

    let interrupt = move || {
        talk.hush();
        if busy() {
            on_stop.call(());
        }
        talk.listen();
    };
    let mut send_typed = move || {
        let text = typed.peek().trim().to_string();
        if !text.is_empty() {
            if busy() {
                on_stop.call(());
            }
            typed.set(String::new());
            document::eval("document.activeElement?.blur()");
            talk.ask(text, on_send);
        }
    };
    let phase = (talk.phase)();
    let muted = (talk.muted)();
    let caption = match phase {
        Phase::Speaking => (talk.said)(),
        _ => (talk.heard)(),
    };
    rsx! {
        aloud::AskVoice { open: ask }
        div { class: "voice", role: "dialog", "aria-label": strings::VOICE_MODE,
            div { class: "voice-top",
                button { class: "voice-round", "aria-label": strings::MENU,
                    onclick: move |_| { page.sheet.set(None); view.set(PhoneView::List); }, Icon { glyph: Glyph::Menu } }
                div { class: "voice-pill",
                    button { class: "icon", "aria-label": strings::VOICE_CAPTIONS, "aria-pressed": "{captions()}",
                        onclick: move |_| captions.set(!captions()), Icon { glyph: Glyph::Captions } }
                    button { class: "icon", "aria-label": strings::VOICE_SETTINGS, "aria-expanded": "{options()}",
                        onclick: move |_| options.set(!options()), Icon { glyph: Glyph::Sliders } }
                }
            }
            div { class: "voice-stage",
                button { class: phase.class(), "aria-label": phase.label(),
                    onclick: move |_| if phase != Phase::Listening { interrupt() },
                    span { class: "cloud a" } span { class: "cloud b" } span { class: "cloud c" }
                }
                div { class: "voice-state", if muted && phase == Phase::Idle { "{strings::VOICE_MUTED}" } else { "{phase.label()}" } }
                if let Some(why) = (talk.note)() {
                    div { class: "voice-note", "{why}" }
                } else if captions() && !caption.is_empty() {
                    div { class: "voice-note", span { "{caption}" } }
                }
                if !page.photos.read().is_empty() {
                    div { class: "voice-chip", "{strings::PHOTO_ATTACHED}" }
                }
            }
            if options() {
                Popup { title: strings::VOICE_SETTINGS.to_string(), form: true, on_close: move |_| options.set(false),
                    VoiceSettings { ctx: ctx.clone() }
                }
            }
            if adding() {
                Popup { label: strings::ADD_TO_CHAT.to_string(), on_close: move |_| adding.set(false),
                    button { class: "plus-row", role: "menuitem", onclick: move |_| { pick_photo(true); adding.set(false); },
                        span { class: "plus-mark", Icon { glyph: Glyph::Camera } } span { "{strings::CAMERA}" } }
                    button { class: "plus-row", role: "menuitem", onclick: move |_| { pick_photo(false); adding.set(false); },
                        span { class: "plus-mark", Icon { glyph: Glyph::Picture } } span { "{strings::PHOTOS}" } }
                }
            }
            div { class: "voice-bar",
                div { class: "voice-input",
                    button { class: "icon", "aria-label": strings::ADD_TO_CHAT, onclick: move |_| adding.set(!adding()), Icon { glyph: Glyph::Plus } }
                    input { r#type: "text", placeholder: strings::VOICE_ASK, value: "{typed}", enterkeyhint: "send",
                        oninput: move |e| typed.set(e.value()),
                        onfocusin: move |_| { talk.hush(); let mut t = talk; t.phase.set(Phase::Idle); },
                        onkeydown: move |e| if e.key() == Key::Enter { send_typed() },
                    }
                }
                button { class: if muted { "voice-round muted" } else { "voice-round" }, "aria-label": if muted { strings::UNMUTE } else { strings::MUTE }, "aria-pressed": "{muted}",
                    onclick: move |_| {
                        let mut t = talk;
                        let on = !*t.muted.peek();
                        t.muted.set(on);
                        t.silences.set(0);
                        if on && *t.phase.peek() == Phase::Listening {
                            crate::platform::stop_listening();
                            t.phase.set(Phase::Idle);
                        } else if !on && *t.phase.peek() == Phase::Idle {
                            t.listen();
                        }
                    },
                    Icon { glyph: if muted { Glyph::MicOff } else { Glyph::Mic } }
                }
                button { class: "voice-round end", "aria-label": strings::END_VOICE, onclick: move |_| page.sheet.set(None), Icon { glyph: Glyph::Close } }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::so_far;

    #[test]
    fn words_before_a_search_are_said_at_once() {
        let of = |t: &str| so_far(t);
        assert_eq!(of("One moment. I lo"), ("One moment. I lo".into(), false));
        let asks = "Let me look.\n<aureo:web query=\"a. b\"";
        assert_eq!(of(asks), ("Let me look.".into(), true));
    }
}
