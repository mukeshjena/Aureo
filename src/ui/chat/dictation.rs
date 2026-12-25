//! Dictation bar in the composer: a live waveform with cancel, stop and send.

use std::time::Duration;

use dioxus::prelude::*;

use crate::config::strings;
use crate::ui::components::icon::{Glyph, Icon};

/// Gap before the recogniser is asked again after a quiet round.
const AGAIN: Duration = Duration::from_millis(80);
/// Time for the last words to arrive after stop or send.
const SETTLE: Duration = Duration::from_millis(450);
/// Quiet rounds in a row after which dictation ends by itself.
const MAX_QUIET: u32 = 6;

/// Routes the recogniser here and scrolls the sound level across the bar.
const WAVE_JS: &str = "
let level = 0;
window.aureoLevel = v => { level = v; };
window.aureoHeard = t => dioxus.send(['heard', t]);
window.aureoPartial = t => dioxus.send(['partial', t]);
window.aureoIdle = () => dioxus.send(['idle', '']);
window.aureoDenied = () => dioxus.send(['denied', '']);
const timer = setInterval(() => {
  const wave = document.querySelector('.dictation .levels');
  if (!wave) return;
  while (wave.childElementCount < 64) wave.appendChild(document.createElement('i'));
  wave.firstChild.remove();
  const bar = document.createElement('i');
  bar.style.height = (3 + Math.max(0, level - 0.25) * 36) + 'px';
  wave.appendChild(bar);
  level *= 0.75;
}, 90);
window.aureoDictationEnd = () => {
  clearInterval(timer);
  window.aureoHeard = window.aureoPartial = window.aureoIdle = window.aureoLevel = window.aureoDenied = null;
};
await new Promise(() => {});
";

/// Joins two spoken pieces with one space.
fn join(a: &str, b: &str) -> String {
    let (a, b) = (a.trim(), b.trim());
    if a.is_empty() || b.is_empty() {
        format!("{a}{b}")
    } else {
        format!("{a} {b}")
    }
}

/// `on_end` receives the words (empty when cancelled) and whether to send them at once.
#[component]
pub fn Dictation(on_end: EventHandler<(String, bool)>) -> Element {
    let mut done = use_signal(String::new);
    let mut live = use_signal(String::new);
    let mut ending = use_signal(|| false);

    let mut finish = move |send: bool| {
        if ending() {
            return;
        }
        ending.set(true);
        spawn(async move {
            tokio::time::sleep(SETTLE).await;
            on_end.call((join(&done.peek(), &live.peek()), send));
        });
    };

    use_hook(move || {
        spawn(async move {
            let mut ev = document::eval(WAVE_JS);
            let mut quiet = 0;
            while let Ok((kind, text)) = ev.recv::<(String, String)>().await {
                match kind.as_str() {
                    "partial" => {
                        quiet = 0;
                        live.set(text);
                        continue;
                    }
                    "heard" => {
                        quiet = 0;
                        let all = join(&done.peek(), &text);
                        done.set(all);
                        live.set(String::new());
                    }
                    "idle" => {
                        quiet += 1;
                        let all = join(&done.peek(), &live.peek());
                        done.set(all);
                        live.set(String::new());
                    }
                    "denied" => {
                        crate::ui::toast(strings::VOICE_DENIED);
                        finish(false);
                        continue;
                    }
                    _ => continue,
                }
                if *ending.peek() {
                    continue;
                }
                if quiet >= MAX_QUIET {
                    finish(false);
                    continue;
                }
                tokio::time::sleep(AGAIN).await;
                if !*ending.peek() {
                    crate::platform::listen();
                }
            }
        });
        if !crate::platform::listen() {
            crate::ui::toast(strings::VOICE_UNAVAILABLE);
            on_end.call((String::new(), false));
        }
    });
    use_drop(|| {
        crate::platform::stop_listening();
        document::eval("window.aureoDictationEnd && window.aureoDictationEnd()");
    });

    let said = join(&done.read(), &live.read());
    rsx! {
        div { class: "dictation",
            // Mostly the newest words are in view; they stand from below.
            if !said.is_empty() { div { class: "dictation-said", "aria-live": "polite", p { "{said}" } } }
            button { class: "round soft", "aria-label": strings::DICTATE_CANCEL, onclick: move |_| on_end.call((String::new(), false)), Icon { glyph: Glyph::Close } }
            div { class: if ending() { "levels working" } else { "levels" }, "aria-hidden": "true" }
            button { class: "round soft", "aria-label": strings::DICTATE_STOP, disabled: ending(), onclick: move |_| finish(false), Icon { glyph: Glyph::Stop } }
            button { class: "round main-act", "aria-label": strings::SEND_LABEL, disabled: ending(), onclick: move |_| finish(true), Icon { glyph: Glyph::Send } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::join;

    #[test]
    fn joins_pieces_without_stray_spaces() {
        assert_eq!(join("", " hello "), "hello");
        assert_eq!(join("hello", ""), "hello");
        assert_eq!(join("hello", "there"), "hello there");
    }
}
