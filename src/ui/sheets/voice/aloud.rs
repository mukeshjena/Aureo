//! Reading one reply aloud: only one is read at a time, and its button goes back to its first
//! picture when the last word was said.

use dioxus::prelude::*;

use crate::config::strings;
use crate::markdown::aloud::speakable;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::voice::settings::words;
use crate::ui::sheets::Popup;

/// The message that is being read.
static READING: GlobalSignal<Option<String>> = Signal::global(|| None);

/// Waits for the end of the speech. A newer reading ends the wait of the one before.
const UNTIL_READ: &str = "
if (window.aureoSpoke) window.aureoSpoke();
await new Promise(done => {
  window.aureoSpoke = () => { window.aureoSpoke = null; done(); };
  dioxus.send(0);
});
dioxus.send(1);
";

/// Nothing is read any more, for example because a voice conversation begins.
pub fn quiet() {
    if READING.peek().is_some() {
        crate::platform::stop_speaking();
        *READING.write() = None;
        document::eval("window.aureoSpoke && window.aureoSpoke();");
    }
}

fn read(id: String, text: String) {
    *READING.write() = Some(id.clone());
    // It goes on when the chat is left, so it belongs to no page.
    dioxus::core::spawn_forever(async move {
        let mut ev = document::eval(UNTIL_READ);
        let mine = || READING.peek().as_deref() == Some(id.as_str());
        if ev.recv::<i32>().await.is_ok() && mine() {
            if crate::platform::speak(&speakable(&text)) {
                let _ = ev.recv::<i32>().await;
            } else {
                crate::ui::toast(strings::SPEAK_UNAVAILABLE);
            }
        }
        if mine() {
            *READING.write() = None;
        }
    });
}

/// Asks once whether the app's own voice may be fetched over a network that costs money.
#[component]
pub fn AskVoice(open: Signal<bool>) -> Element {
    let mut open = open;
    rsx! {
        if open() {
            Popup { title: words::AUREO_NAME.to_string(), form: true, on_close: move |()| open.set(false),
                div { class: "voice-options",
                    div { class: "muted", "{words::ASK}" }
                    button { class: "primary", onclick: move |_| { crate::platform::voice_aureo("get"); open.set(false); }, "{words::GET}" }
                    button { class: "ghost", onclick: move |_| open.set(false), "{words::LATER}" }
                }
            }
        }
    }
}

/// True a single time: when the voice is wanted and the person has to decide.
pub fn must_ask() -> bool {
    crate::platform::voice_aureo("ask") == "yes"
}

#[component]
pub fn ReadButton(id: String, text: String) -> Element {
    let own = id.clone();
    let on = use_memo(move || READING.read().as_deref() == Some(own.as_str()));
    let mut ask = use_signal(|| false);
    rsx! {
        button { class: if on() { "icon on" } else { "icon" },
            "aria-label": if on() { strings::STOP_READING } else { strings::READ_ALOUD },
            onclick: move |_| {
                if on() {
                    quiet();
                } else {
                    read(id.clone(), text.clone());
                    ask.set(must_ask());
                }
            },
            Icon { glyph: if on() { Glyph::Stop } else { Glyph::Speaker } }
        }
        AskVoice { open: ask }
    }
}
