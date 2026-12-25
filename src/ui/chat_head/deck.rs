//! The stack of starter cards on a new chat: swipe left or up for the next one, right or
//! down for the one before, tap to use it.

use dioxus::prelude::*;

use crate::config::strings;
use crate::services::suggestions::Idea;
use crate::ui::components::icon::{Glyph, Icon};

/// Cards drawn at once: the top one and two peeking out behind it.
const DEPTH: usize = 3;

/// The top card follows the finger; past the threshold it leaves and is told, as an arrow
/// key, to move the stack on. A drag never counts as a tap.
const DRAG_JS: &str = r#"
(function () {
  if (window.__aureoDeck) return; window.__aureoDeck = 1;
  var FAR = 56, st = null, swallow = 0;
  function set(el, x, y) { el.style.setProperty('--dx', x + 'px'); el.style.setProperty('--dy', y + 'px'); }
  document.addEventListener('pointerdown', function (e) {
    var el = e.target.closest && e.target.closest('.deck .idea[data-depth="0"]');
    if (!el) return;
    st = { el: el, x: e.clientX, y: e.clientY, drag: false };
    try { el.setPointerCapture(e.pointerId); } catch (_) {}
  });
  document.addEventListener('pointermove', function (e) {
    if (!st) return;
    var dx = e.clientX - st.x, dy = e.clientY - st.y;
    if (!st.drag && Math.hypot(dx, dy) < 8) return;
    st.drag = true; st.el.classList.add('dragging'); set(st.el, dx, dy);
  });
  function end(e) {
    if (!st) return;
    var s = st; st = null;
    if (!s.drag) return;
    swallow = Date.now() + 350;
    s.el.classList.remove('dragging');
    var dx = e.clientX - s.x, dy = e.clientY - s.y, side = Math.abs(dx) >= Math.abs(dy);
    var d = side ? dx : dy;
    if (e.type === 'pointercancel' || Math.abs(d) < FAR) { set(s.el, 0, 0); return; }
    set(s.el, side ? Math.sign(d) * 420 : dx, side ? dy : Math.sign(d) * 240);
    s.el.classList.add('gone');
    setTimeout(function () {
      s.el.classList.remove('gone'); set(s.el, 0, 0);
      s.el.dispatchEvent(new KeyboardEvent('keydown', { key: d < 0 ? 'ArrowRight' : 'ArrowLeft', bubbles: true }));
    }, 180);
  }
  document.addEventListener('pointerup', end);
  document.addEventListener('pointercancel', end);
  document.addEventListener('click', function (e) {
    if (Date.now() < swallow && e.target.closest && e.target.closest('.deck')) { e.stopPropagation(); e.preventDefault(); }
  }, true);
})();
"#;

/// `ideas` is never longer than a batch; `start` is where this chat session begins.
#[component]
pub fn Deck(ideas: Vec<Idea>, start: usize, on_pick: EventHandler<String>) -> Element {
    let mut moved = use_signal(|| 0usize);
    use_hook(|| {
        document::eval(DRAG_JS);
    });
    let n = ideas.len();
    if n == 0 {
        return rsx! {};
    }
    let top = (start % n + moved()) % n;
    rsx! {
        div { class: "deck-wrap",
            div { class: "deck", role: "group", "aria-roledescription": "carousel", "aria-label": strings::IDEA_CARDS,
                // Deepest first, so the top card is painted last.
                for depth in (0..DEPTH.min(n)).rev() {
                    {
                        let idea = ideas[(top + depth) % n].clone();
                        let prompt = idea.prompt.clone();
                        rsx! {
                            button { key: "{idea.title}", class: "idea", "data-depth": "{depth}",
                                tabindex: if depth == 0 { "0" } else { "-1" }, "aria-hidden": "{depth != 0}",
                                onclick: move |_| on_pick.call(prompt.clone()),
                                onkeydown: move |e| match e.key() {
                                    Key::ArrowRight | Key::ArrowDown => moved.set((moved() + 1) % n),
                                    Key::ArrowLeft | Key::ArrowUp => moved.set((moved() + n - 1) % n),
                                    _ => {}
                                },
                                Icon { glyph: Glyph::Compose }
                                span { strong { "{idea.title}" } small { "{idea.about}" } }
                            }
                        }
                    }
                }
            }
        }
    }
}
