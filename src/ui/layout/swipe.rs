//! WhatsApp-style swipe on the rows of a list: the row follows the finger, a quick flick opens or
//! closes it at once, and a slow drag settles on whichever side is nearer.

pub const SWIPE_JS: &str = r#"
(function () {
  if (window.__aureoSW) return; window.__aureoSW = 1;
  var st = null, openEl = null, swallow = 0;
  function width(el) { var a = el.querySelector('.swipe-actions'); return a ? a.offsetWidth : 0; }
  function put(el, x, anim) { el.style.setProperty('--sx', x + 'px'); el.classList.toggle('anim', !!anim); }
  function rowOf(t) { return t && t.closest ? t.closest('.swipe') : null; }
  document.addEventListener('touchstart', function (e) {
    var el = rowOf(e.target);
    if (openEl && openEl !== el) { put(openEl, 0, true); openEl = null; }
    if (!el) { st = null; return; }
    var t = e.touches[0];
    st = { el: el, x: t.clientX, y: t.clientY, base: el === openEl ? -width(el) : 0, drag: false, lx: t.clientX, lt: performance.now(), v: 0 };
  }, { passive: true });
  document.addEventListener('touchmove', function (e) {
    if (!st) return;
    var t = e.touches[0], dx = t.clientX - st.x, dy = t.clientY - st.y;
    if (!st.drag) {
      if (Math.abs(dy) > 10 && Math.abs(dy) > Math.abs(dx)) { st = null; return; }
      if (Math.abs(dx) < 8) return;
      st.drag = true; st.el.classList.remove('anim');
    }
    var w = width(st.el), x = st.base + dx;
    if (x > 0) x = x / 4; else if (x < -w) x = -w + (x + w) / 4;
    put(st.el, x, false);
    var now = performance.now(), dt = now - st.lt;
    if (dt > 0) st.v = 0.6 * st.v + 0.4 * ((t.clientX - st.lx) / dt);
    st.lx = t.clientX; st.lt = now;
  }, { passive: true });
  function end() {
    if (!st) return;
    var s = st; st = null;
    if (!s.drag) return;
    var w = width(s.el), cur = parseFloat(s.el.style.getPropertyValue('--sx')) || 0;
    var open = s.v < -0.35 ? true : s.v > 0.35 ? false : cur < -w * 0.4;
    put(s.el, open ? -w : 0, true);
    openEl = open ? s.el : null;
    swallow = Date.now() + 350;
  }
  document.addEventListener('touchend', end, { passive: true });
  document.addEventListener('touchcancel', end, { passive: true });
  document.addEventListener('click', function (e) {
    if (Date.now() < swallow && rowOf(e.target)) { e.stopPropagation(); e.preventDefault(); }
  }, true);
})();
"#;

/// A quick swipe right on the chat opens the drawer; a swipe left on the scrim or the
/// sidebar closes it. Code blocks, tables and chat rows keep their own sideways gestures.
pub const DRAWER_JS: &str = r#"
(function () {
  if (window.__aureoDR) return; window.__aureoDR = 1;
  var s = null;
  document.addEventListener('touchstart', function (e) {
    var t = e.touches[0];
    s = { x: t.clientX, y: t.clientY, at: Date.now(), el: e.target };
  }, { passive: true });
  document.addEventListener('touchend', function (e) {
    if (!s) return;
    var g = s; s = null;
    var t = e.changedTouches[0], dx = t.clientX - g.x, dy = t.clientY - g.y;
    if (Date.now() - g.at > 600 || Math.abs(dx) < 70 || Math.abs(dy) > Math.abs(dx) / 2) return;
    var el = g.el.closest ? g.el : g.el.parentElement;
    var open = document.querySelector('.shell.drawer-open');
    if (dx > 0 && !open && el.closest('.messages, .empty') && !el.closest('pre, .table-wrap, .deck')) {
      var menu = document.querySelector('.menu-btn'); if (menu) menu.click();
    } else if (dx > 0 && el.closest('.side-right, .side-scrim') && !el.closest('pre, input, textarea')) {
      var beside = document.querySelector('.side-scrim'); if (beside) beside.click();
    } else if (dx < 0 && open && el.closest('.scrim, .sidebar') && !el.closest('.swipe')) {
      var scrim = document.querySelector('.scrim'); if (scrim) scrim.click();
    }
  }, { passive: true });
})();
"#;
