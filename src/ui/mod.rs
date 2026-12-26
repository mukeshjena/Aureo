//! User interface.

pub mod chat;
pub mod chat_actions;
pub mod chat_head;
pub mod chat_panels;
pub mod code;
pub mod components;
pub mod connections;
pub mod layout;
pub mod learn;
pub mod library;
pub mod market;
pub mod onboarding;
pub mod pages;
pub mod pilot;
pub mod search;
pub mod settings;
pub mod sheets;
pub mod source;
pub mod terminal;

use dioxus::prelude::*;

use crate::config::strings;
use crate::providers::effort::catalog;
use crate::state::Ctx;

/// All styles are inlined so the first paint is already themed (no unstyled flash).
const CSS: &str = concat!(
    include_str!("../../assets/tokens.css"),
    include_str!("../../assets/base.css"),
    include_str!("../../assets/layout.css"),
    include_str!("../../assets/chat.css"),
    include_str!("../../assets/markdown.css"),
    include_str!("../../assets/sheets.css"),
    include_str!("../../assets/parity.css"),
    include_str!("../../assets/composer.css"),
    include_str!("../../assets/drawer.css"),
    include_str!("../../assets/settings.css"),
    include_str!("../../assets/code.css"),
    include_str!("../../assets/studio.css"),
    include_str!("../../assets/work.css"),
    include_str!("../../assets/preview.css"),
    include_str!("../../assets/vendor/xterm.css"),
    include_str!("../../assets/terminal.css"),
    include_str!("../../assets/pop.css"),
    include_str!("../../assets/pilot.css"),
    include_str!("../../assets/look.css"),
    include_str!("../../assets/talks.css"),
    include_str!("../../assets/source.css"),
    include_str!("../../assets/sidebar.css"),
    include_str!("../../assets/projects.css"),
    include_str!("../../assets/learn.css"),
    include_str!("../../assets/memory.css"),
    include_str!("../../assets/files.css"),
    include_str!("../../assets/office-fonts.css"),
    include_str!("../../assets/jobs.css"),
    include_str!("../../assets/care.css"),
    include_str!("../../assets/reach.css"),
    include_str!("../../assets/rich.css"),
    include_str!("../../assets/voice.css"),
    include_str!("../../assets/forms.css"),
    include_str!("../../assets/finders.css"),
);

/// Short confirmation that fades by itself.
const TOAST_JS: &str = r#"
window.aureoToast = function (text) {
  var old = document.querySelector('.toast'); if (old) old.remove();
  var t = document.createElement('div'); t.className = 'toast'; t.setAttribute('role', 'status'); t.textContent = text;
  document.body.appendChild(t); setTimeout(function () { t.remove(); }, 1900);
};
"#;

/// Lets what `which` selects fall to dust, then does `then`, which draws the list anew. What was
/// deleted should be gone from the store before, so that leaving the page changes nothing.
pub fn dust(which: &str, then: impl FnOnce() + 'static) {
    let which = serde_json::to_string(which).unwrap_or_default();
    let mut gone = document::eval(&format!(
        "try {{ await window.aureoDust({which}); }} catch (e) {{}} dioxus.send(true);"
    ));
    spawn(async move {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(4), gone.recv::<bool>()).await;
        then();
    });
}

/// Shows a toast.
pub fn toast(text: &str) {
    // Work in the background has no page of its own to speak to: the screen says it for it.
    if dioxus::core::Runtime::try_current().is_none() {
        LATER.send_modify(|l| l.push(text.to_string()));
        return;
    }
    let json = serde_json::to_string(text).unwrap_or_default();
    let _ = document::eval(&format!("window.aureoToast && window.aureoToast({json})"));
}

/// Puts the cursor behind the words in the message box, of a chat or of a coding project.
pub fn focus_box() {
    let _ = document::eval("setTimeout(function(){var t=document.querySelector('.code-composer textarea, .composer textarea');if(t){t.focus();t.selectionStart=t.selectionEnd=t.value.length}},60)");
}

/// Says that something was copied. Android says so itself since version 13.
pub fn copied() {
    let said = serde_json::to_string(crate::config::strings::COPIED).unwrap_or_default();
    let _ = document::eval(&format!(
        "if (!(+(/Android (\\d+)/.exec(navigator.userAgent) || [])[1] >= 13) && window.aureoToast) window.aureoToast({said})"
    ));
}

/// Opens an address in the system's browser.
pub fn open_outside(url: &str) {
    if !["http://", "https://", "mailto:", "tel:"]
        .iter()
        .any(|s| url.starts_with(s))
    {
        return;
    }
    let url = serde_json::to_string(url).unwrap_or_default();
    let _ = document::eval(&format!(
        "const a=document.createElement('a');a.href={url};a.target='_blank';a.rel='noopener';document.body.appendChild(a);a.click();a.remove();"
    ));
}

/// The page confirms each update from an animation frame, and the next update waits for that.
/// Coming back from the background Android can lose such a frame, which would freeze the page.
/// A timer now runs the work when the frame does not come.
const FRAME_JS: &str = r#"
(function () {
  if (window.__aureoRAF) return; window.__aureoRAF = 1;
  var ask = window.requestAnimationFrame.bind(window), drop = window.cancelAnimationFrame.bind(window), late = new Map();
  window.requestAnimationFrame = function (work) {
    var id = ask(function (now) { if (late.has(id)) { clearTimeout(late.get(id)); late.delete(id); work(now); } });
    late.set(id, setTimeout(function () { if (late.delete(id)) { drop(id); work(performance.now()); } }, 400));
    return id;
  };
  window.cancelAnimationFrame = function (id) { clearTimeout(late.get(id)); late.delete(id); drop(id); };
})();
"#;

/// Android does not resize the page for the keyboard; it pans the visual
/// viewport instead. This follows that viewport so the layout always fits the
/// visible area (composer above the keyboard, nothing clipped at the top).
const KEYBOARD_JS: &str = r#"
(function () {
  var vv = window.visualViewport; if (!vv || window.__aureoVV) return; window.__aureoVV = 1;
  var root = document.documentElement, tall = {};
  function fit() {
    var open = window.innerHeight - vv.height > 120;
    root.style.setProperty('--vvh', vv.height + 'px');
    root.style.setProperty('--vvt', vv.offsetTop + 'px');
    // Some phones shrink the whole window instead, so the tallest one seen is compared too.
    var w = Math.round(vv.width); tall[w] = Math.max(tall[w] || 0, vv.height);
    root.classList.toggle('keys-up', open || tall[w] - vv.height > 120);
    if (open) root.style.setProperty('--sab', '0px'); else root.style.removeProperty('--sab');
    if (!open) { root.style.removeProperty('--vvh'); root.style.removeProperty('--vvt'); }
  }
  vv.addEventListener('resize', fit); vv.addEventListener('scroll', fit); fit();
  // A button must not take focus first: the keyboard closing would move it away mid-tap and the
  // tap would be lost. It does its work, then the keyboard is put away. The terminal keeps its own.
  function field() { var a = document.activeElement; return a && a.matches('textarea, input') && !a.closest('.term-box') ? a : null; }
  function button(e) { return e.target.closest && e.target.closest('button'); }
  var left = null;
  document.addEventListener('mousedown', function (e) {
    left = button(e) && !button(e).contains(document.activeElement) ? field() : null;
    if (left) e.preventDefault();
  }, true);
  document.addEventListener('click', function () {
    var f = left; left = null;
    if (f) setTimeout(function () { if (document.activeElement === f) f.blur(); }, 0);
  }, true);
})();
"#;

/// Keeps the chat pinned to the newest text while a reply streams, unless the
/// reader scrolled up. A new user message or a freshly opened chat re-pins it.
const AUTOSCROLL_JS: &str = r#"
(function () {
  if (window.__aureoAS) return; window.__aureoAS = 1;
  var sticky = true, cur = null, last = 0, queued = false, older = null, loading = false;
  var tall = 0, shrunk = 0, hand = 0;
  ['touchmove', 'wheel', 'keydown', 'mousedown'].forEach(function (n) {
    document.addEventListener(n, function () { hand = Date.now(); }, { capture: true, passive: true });
  });
  function box() { return document.querySelector('.messages'); }
  function away(m) { return m.scrollHeight - m.scrollTop - m.clientHeight >= 140; }
  // A page without messages is read from its top.
  function start(m) { return !!m.querySelector('.code-empty'); }
  function jump(m) {
    var b = document.querySelector('.jump-btn'); if (b) b.classList.toggle('show', !!m && !start(m) && away(m));
  }
  function down() { queued = false; var m = box(); if (m && sticky && !older && !start(m)) m.scrollTop = m.scrollHeight; jump(m); }
  // Near the top of a long chat: load the page above and keep the reader where they were.
  function more(m) {
    var top = m.querySelector('.older');
    if (!top || loading || m.scrollTop > top.offsetHeight + 160) return;
    loading = true;
    setTimeout(function () {
      var el = box() && box().querySelector('.older');
      if (!el) { loading = false; return; }
      older = { box: box(), height: box().scrollHeight, top: box().scrollTop, count: box().querySelectorAll('.msg').length };
      el.click();
      setTimeout(function () { older = null; loading = false; }, 600);
    }, 220);
  }
  document.addEventListener('scroll', function (e) {
    var m = e.target; if (m && m.classList && m.classList.contains('messages')) {
      // Only a move up lets go: the text may also have grown since the last jump down.
      // Steps that fold away move the page up as well, without anybody's hand.
      var folded = Date.now() - shrunk < 900 && Date.now() - hand > 1200;
      if (!away(m)) sticky = true; else if (m.scrollTop < last - 1 && !folded) sticky = false;
      last = m.scrollTop; jump(m); more(m);
    }
  }, true);
  // The keyboard changes the height of the page: the newest text stays in view.
  window.addEventListener('resize', function () { if (!queued) { queued = true; requestAnimationFrame(down); } });
  document.addEventListener('click', function (e) {
    var b = e.target.closest && e.target.closest('.jump-btn'), m = box();
    if (b && m) { sticky = true; m.scrollTo({ top: m.scrollHeight, behavior: 'smooth' }); }
    // Working in a reply makes it grow and shrink; the reader stays where they are.
    else if (e.target.closest && e.target.closest('.road, .task-box')) sticky = false;
  });
  new MutationObserver(function (list) {
    var m = box(); if (!m) { cur = null; return; }
    var high = m.scrollHeight; if (m === cur && high < tall - 20) shrunk = Date.now(); tall = high;
    if (m !== cur) { cur = m; last = 0; sticky = true; older = null; loading = false; }
    if (older && older.box === m && m.querySelectorAll('.msg').length > older.count) {
      // Older messages arriving are not new ones: restore the place instead of jumping down.
      m.scrollTop = older.top + (m.scrollHeight - older.height);
      older = null; loading = false;
      return;
    }
    for (var i = 0; i < list.length; i++) for (var j = 0; j < list[i].addedNodes.length; j++) {
      var n = list[i].addedNodes[j];
      if (n.nodeType === 1 && n.classList && n.classList.contains('msg') && n.classList.contains('user')) sticky = true;
    }
    if (!queued) { queued = true; requestAnimationFrame(down); }
  }).observe(document.body, { childList: true, subtree: true, characterData: true });
})();
"#;

/// Root component: boots the context, loads styles, shows the shell.
pub fn app() -> Element {
    use_hook(|| {
        let _ = document::eval(FRAME_JS);
        let _ = document::eval(KEYBOARD_JS);
        let _ = document::eval(AUTOSCROLL_JS);
        let _ = document::eval(layout::swipe::SWIPE_JS);
        let _ = document::eval(layout::swipe::DRAWER_JS);
        let _ = document::eval(TOAST_JS);
        let _ = document::eval(include_str!("../../assets/copy.js"));
        let _ = document::eval(include_str!("../../assets/typing.js"));
        let _ = document::eval(include_str!("../../assets/pop.js"));
        let _ = document::eval(include_str!("../../assets/pull.js"));
        let _ = document::eval(include_str!("../../assets/dust.js"));
        let _ = document::eval(include_str!("../../assets/hold.js"));
        let _ = document::eval(include_str!("../../assets/sidebar.js"));
        let _ = document::eval(include_str!("../../assets/chat.js"));
        let _ = document::eval(include_str!("../../assets/learn.js"));
        let _ = document::eval(&crate::markdown::rich::frame_js());
    });
    source::work::back::use_returns();
    source::menu::enter::use_sign_in();
    settings::provider_models::check::use_check();
    #[cfg(feature = "desktop")]
    use_hook(|| {
        spawn(async {
            loop {
                crate::platform::single::called().await;
                let window = dioxus::desktop::window();
                window.set_minimized(false);
                window.set_visible(true);
                window.set_focus();
            }
        })
    });
    let boot = use_hook(|| {
        Ctx::boot()
            .inspect(sheets::voice::settings::take_own)
            .map_err(|e| e.to_string())
    });
    let insets_css = match &boot {
        Ok(c) => {
            let (top, bottom) = c.platform.system_insets();
            format!(":root{{--sat:{top}px;--sab:{bottom}px}}")
        }
        Err(_) => String::new(),
    };
    rsx! {
        style { dangerous_inner_html: "{CSS}{insets_css}" }
        match boot.clone() {
            Ok(ctx) => rsx! { Root { ctx } crate::markdown::rich::view::Viewer {} },
            Err(e) => rsx! { div { class: "column", role: "alert", "{strings::STARTUP_FAILED}: {e}" } },
        }
    }
}

/// Chooses between the first-run flow and the app, based on the stored profile.
#[component]
fn Root(ctx: Ctx) -> Element {
    use_hook(|| {
        let rules = ctx.cfg.thinking.clone();
        spawn(catalog::keep_fresh(
            ctx.db.clone(),
            ctx.owner_id.clone(),
            rules,
        ))
    });
    let profile = use_hook({
        let c = ctx.clone();
        move || crate::state::session::ProfileStore::load(&c)
    });
    rsx! {
        if profile.get().is_complete() {
            layout::shell::Shell { ctx: ctx.clone(), profile }
        } else {
            onboarding::Onboarding { ctx: ctx.clone(), profile }
        }
    }
}

/// Lines of work outside of the screen.
static LATER: std::sync::LazyLock<tokio::sync::watch::Sender<Vec<String>>> =
    std::sync::LazyLock::new(|| tokio::sync::watch::Sender::new(Vec::new()));

/// Shows them; runs once, for the whole app.
pub fn use_later_lines() {
    use_future(|| async {
        let mut news = LATER.subscribe();
        loop {
            let lines = news.borrow_and_update().clone();
            if !lines.is_empty() {
                LATER.send_if_modified(|l| {
                    l.drain(..lines.len().min(l.len()));
                    false
                });
                lines.iter().for_each(|l| toast(l));
            }
            if news.changed().await.is_err() {
                return;
            }
        }
    });
}

#[cfg(test)]
mod toast_tests {
    #[test]
    fn a_line_from_another_thread_does_no_harm() {
        let t = std::thread::spawn(|| super::toast("x"));
        assert!(t.join().is_ok());
    }
}
