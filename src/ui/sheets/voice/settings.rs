//! Which voice reads replies, how fast and how high. The phone keeps the choice.

pub mod words;

use dioxus::prelude::*;
use serde::Deserialize;

use crate::config::strings;
use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::ui::components::forms::dropdown::Dropdown;

/// The app's own voice. It speaks unless another one was picked by hand.
const AUREO: &str = "aureo";
/// The phone's voice, left to the phone to choose.
const PHONE: &str = "phone";

const KEY_VOICE: &str = "voice.name";
const KEY_RATE: &str = "voice.speed";
const KEY_PITCH: &str = "voice.tone";
const KEY_OWN_VOICE: &str = "seed.own_voice.v1";
const NATURAL: &str = "1.0";

const SPEEDS: [(&str, &str); 4] = [
    ("0.85", "Slow"),
    ("1.0", "Normal"),
    ("1.15", "Brisk"),
    ("1.35", "Fast"),
];
const TONES: [(&str, &str); 3] = [("0.85", "Deep"), ("1.0", "Natural"), ("1.15", "Bright")];

/// One voice the phone offers.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Voice {
    id: String,
    name: String,
    online: bool,
}

/// How far the app's own voice is.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct Aureo {
    state: String,
    percent: u32,
}

/// Asks about the own voice, see `platform::voice_aureo`.
fn aureo(op: &str) -> Aureo {
    serde_json::from_str(&crate::platform::voice_aureo(op)).unwrap_or_default()
}

fn read(ctx: &Ctx, key: &str, or: &str) -> String {
    settings::get(&ctx.db, &ctx.owner_id, key)
        .ok()
        .flatten()
        .unwrap_or_else(|| or.to_string())
}

/// Voices picked before the app had its own hide it. Once, its own voice is taken, in its natural
/// tone; a pick made after that stays. The phone does the same with what it keeps, see `AureoVoice.kt`.
pub fn take_own(ctx: &Ctx) {
    let (db, owner) = (&ctx.db, &ctx.owner_id);
    if settings::get_bool(db, owner, KEY_OWN_VOICE, false) {
        return;
    }
    for (key, value) in [(KEY_VOICE, AUREO), (KEY_PITCH, NATURAL)] {
        let _ = settings::set(db, owner, key, value);
    }
    let _ = settings::set_bool(db, owner, KEY_OWN_VOICE, true);
}

fn choices(
    label: &'static str,
    all: &'static [(&'static str, &'static str)],
    mut value: Signal<String>,
    mut pick: impl FnMut() + Copy + 'static,
) -> Element {
    rsx! {
        div { class: "voice-field", "{label}" }
        div { class: "segmented", role: "radiogroup", "aria-label": label,
            for (v, name) in all {
                button { key: "{v}", class: if value() == *v { "seg on" } else { "seg" }, role: "radio", "aria-checked": "{value() == *v}",
                    onclick: move |_| { value.set((*v).to_string()); pick(); }, "{name}" }
            }
        }
    }
}

/// What the own voice still needs: its files are fetched once, and then it speaks offline.
#[component]
fn AureoState(mut now: Signal<Aureo>) -> Element {
    let Aureo { state, percent } = now();
    let (text, button) = match state.as_str() {
        "ready" => (words::READY.to_string(), None),
        "loading" => (words::loading(percent), None),
        "ask" => (words::ASK.to_string(), Some((words::GET, "get"))),
        "wait" => (words::WAIT.to_string(), None),
        "space" => (words::SPACE.to_string(), Some((words::AGAIN, "again"))),
        "failed" => (words::FAILED.to_string(), Some((words::AGAIN, "again"))),
        "unfit" => (words::UNFIT.to_string(), None),
        _ => return rsx! {},
    };
    rsx! {
        div { class: "muted", role: "status", "{text}" }
        if state == "loading" {
            progress { max: "100", value: "{percent}", "aria-label": words::LOADING }
        }
        if let Some((label, op)) = button {
            button { class: "primary", onclick: move |_| now.set(aureo(op)), "{label}" }
        }
    }
}

#[component]
pub fn VoiceSettings(ctx: Ctx) -> Element {
    let ctx = use_signal(move || ctx);
    let mut voices = use_signal(Vec::<Voice>::new);
    let mut chosen = use_signal(move || {
        let id = read(&ctx.peek(), KEY_VOICE, AUREO);
        // Kept like this by older versions when only the speed was changed.
        if id.is_empty() {
            AUREO.to_string()
        } else {
            id
        }
    });
    let mut own = use_signal(Aureo::default);
    let rate = use_signal(move || read(&ctx.peek(), KEY_RATE, "1.0"));
    let pitch = use_signal(move || read(&ctx.peek(), KEY_PITCH, "1.0"));
    use_hook(move || {
        spawn(async move {
            let mut ev = document::eval(
                "window.aureoVoices = (j) => dioxus.send(j); dioxus.send(''); await new Promise(() => {});",
            );
            while let Ok(json) = ev.recv::<String>().await {
                // The page listens now, so the phone can answer.
                if json.is_empty() {
                    crate::platform::voice_list();
                    continue;
                }
                voices.set(serde_json::from_str(&json).unwrap_or_default());
            }
        });
    });
    use_hook(move || {
        spawn(async move {
            let mut ev = document::eval(
                "window.aureoVoiceState = (j) => dioxus.send(j); dioxus.send(''); await new Promise(() => {});",
            );
            while let Ok(json) = ev.recv::<String>().await {
                own.set(if json.is_empty() {
                    aureo(if *chosen.peek() == AUREO {
                        "warm"
                    } else {
                        "state"
                    })
                } else {
                    serde_json::from_str(&json).unwrap_or_default()
                });
            }
        });
    });
    // Saves the choice, hands it to the speech engine and lets the user hear it.
    let mut apply = move || {
        let ctx = ctx.peek();
        let (id, rate, pitch) = (chosen.peek(), rate.peek(), pitch.peek());
        for (key, value) in [(KEY_VOICE, &*id), (KEY_RATE, &*rate), (KEY_PITCH, &*pitch)] {
            let _ = settings::set(&ctx.db, &ctx.owner_id, key, value);
        }
        crate::platform::voice_config(&format!("{id}\t{rate}\t{pitch}"));
        if *id == AUREO {
            let now = aureo("warm");
            let there = matches!(now.state.as_str(), "ready" | "unfit" | "");
            own.set(now);
            // Another voice is no sample of this one.
            if !there {
                return;
            }
        }
        crate::platform::speak(strings::VOICE_SAMPLE);
    };
    let mut pick = move |id: String| {
        chosen.set(id);
        apply();
    };
    let mut names = vec![
        (
            AUREO.to_string(),
            words::AUREO_NAME.to_string(),
            words::AUREO_ASIDE.to_string(),
        ),
        (
            PHONE.to_string(),
            strings::VOICE_DEFAULT.to_string(),
            String::new(),
        ),
    ];
    names.extend(voices().into_iter().map(|v| {
        let aside = if v.online { strings::VOICE_ONLINE } else { "" };
        (v.id, v.name, aside.to_string())
    }));
    rsx! {
        div { class: "voice-options",
            {choices(strings::VOICE_SPEED, &SPEEDS, rate, apply)}
            {choices(strings::VOICE_TONE, &TONES, pitch, apply)}
            div { class: "voice-field", "{strings::VOICE_CHOICE}" }
            if !cfg!(target_os = "android") {
                div { class: "muted", "{strings::VOICE_PHONE_ONLY}" }
            } else {
                Dropdown { label: strings::VOICE_CHOICE, value: chosen(), choices: names, class: "wide", on_pick: move |id: String| pick(id) }
                if chosen() == AUREO { AureoState { now: own } }
            }
        }
    }
}
