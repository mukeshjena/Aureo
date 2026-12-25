//! First-run flow: welcome, device, name and photo, done.

mod photo;
mod steps;

pub use photo::PhotoEditor;

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::{Profile, ProfileStore};
use crate::state::Ctx;
use crate::ui::components::logo::Logo;

const LAST: usize = 3;
const NAME_STEP: usize = 2;

/// Moving between the slides: +1 is forward, -1 is back. Fingers swipe; a mouse drags the same way,
/// and the arrow keys and Enter work too.
const SWIPE_JS: &str = r#"
let sx = 0, sy = 0, skip = true;
const here = () => !!document.querySelector('.onboarding');
const down = (t, e) => { sx = t.clientX; sy = t.clientY; skip = !here() || !!e.target.closest('.crop-stage, input, textarea'); };
const up = t => {
  if (skip) return; skip = true; const dx = t.clientX - sx, dy = t.clientY - sy;
  if (Math.abs(dx) > 50 && Math.abs(dx) > Math.abs(dy) * 1.4) dioxus.send(dx < 0 ? 1 : -1);
};
document.addEventListener('touchstart', e => down(e.touches[0], e), { passive: true });
document.addEventListener('touchend', e => up(e.changedTouches[0]), { passive: true });
document.addEventListener('pointerdown', e => { if (e.pointerType === 'mouse' && e.button === 0) down(e, e); });
document.addEventListener('pointerup', e => { if (e.pointerType === 'mouse') up(e); });
document.addEventListener('keydown', e => {
  if (!here() || e.target.closest('input, textarea') || document.querySelector('.crop-stage:not(.empty)')) return;
  if (e.key === 'ArrowRight' || (e.key === 'Enter' && !e.target.closest('button'))) dioxus.send(1);
  if (e.key === 'ArrowLeft') dioxus.send(-1);
});
await new Promise(() => {});
"#;

/// Onboarding. Saves the profile locally when the user taps "Get started".
#[component]
pub fn Onboarding(ctx: Ctx, mut profile: ProfileStore) -> Element {
    let mut step = use_signal(|| 0usize);
    let name = use_signal(String::new);
    let photo = use_signal(|| None::<String>);
    let mut error = use_signal(|| false);

    let mut open = move |to: usize| {
        let (at, missing) = reach(to, !name().trim().is_empty());
        // Coming to the name slide is no mistake yet; trying to leave it without a name is.
        error.set(missing && step() == NAME_STEP);
        step.set(at);
    };
    let mut go = move |delta: i32| open((step() as i32 + delta).clamp(0, LAST as i32) as usize);
    use_hook(|| {
        spawn(async move {
            let mut ev = document::eval(SWIPE_JS);
            while let Ok(d) = ev.recv::<i32>().await {
                go(d);
            }
        });
    });

    let finish = {
        let ctx = ctx.clone();
        move |_| {
            let n = name();
            if !n.trim().is_empty() {
                profile.save(&ctx, &n, Some(photo()));
            }
        }
    };
    let preview = Profile {
        name: name(),
        photo: photo(),
    };
    let device_name = ctx
        .platform
        .device_name()
        .unwrap_or_else(|| strings::OB_DEVICE_TITLE.to_string());
    let device_id = ctx.platform.device_id().unwrap_or_else(|| "—".to_string());

    rsx! {
        div { class: "onboarding",
            div { class: "ob-viewport",
                div { class: "ob-track", style: "transform: translateX(-{step() * 100}%)",
                    {steps::welcome()}
                    {steps::device(&device_name, &device_id)}
                    {steps::profile(preview.clone(), name, photo, error(), EventHandler::new(move |()| go(1)))}
                    {steps::done(&preview)}
                }
            }
            div { class: "ob-foot",
                div { class: "ob-dots",
                    for i in 0..=LAST {
                        button {
                            key: "{i}",
                            class: if i == step() { "ob-dot on" } else { "ob-dot" },
                            aria_label: "{strings::OB_PAGE} {i + 1}",
                            aria_current: if i == step() { "step" },
                            onclick: move |_| open(i),
                        }
                    }
                }
                if step() == LAST {
                    button { class: "primary", onclick: finish, "{strings::OB_START}" }
                }
            }
        }
    }
}

/// The slide that opens when `to` is asked for, and whether the name still stands in the way.
fn reach(to: usize, named: bool) -> (usize, bool) {
    let missing = to > NAME_STEP && !named;
    (if missing { NAME_STEP } else { to.min(LAST) }, missing)
}

/// Brand mark used on the welcome slide.
pub fn mark() -> Element {
    rsx! { Logo { class: "ob-logo" } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_gets_past_the_name_slide_without_a_name() {
        assert_eq!(reach(1, false), (1, false));
        assert_eq!(reach(NAME_STEP, false), (NAME_STEP, false));
        assert_eq!(reach(LAST, false), (NAME_STEP, true));
        assert_eq!(reach(LAST, true), (LAST, false));
        assert_eq!(reach(LAST + 5, true), (LAST, false));
    }
}
