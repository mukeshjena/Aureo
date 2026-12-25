// Puts a popup next to what was pressed, inside the visible part of the screen.
(function () {
  if (window.aureoPop) return;
  var at = null, last = null, GAP = 8, EDGE = 12;
  function box(l, t, r, b) { return { left: l, top: t, right: r, bottom: b }; }
  document.addEventListener('pointerdown', function (e) {
    var el = e.target.closest ? e.target : e.target.parentElement;
    // A popup opened from another popup takes its place; a list opens at its own field.
    if (!el || (el.closest('.pop, .menu-up') && !el.closest('.drop'))) return;
    var hit = el.closest('button, a, [role=button]'), r = hit && hit.getBoundingClientRect();
    at = r && r.height < 90 ? box(r.left, r.top, r.right, r.bottom) : box(e.clientX, e.clientY, e.clientX, e.clientY);
    last = null;
  }, true);
  document.addEventListener('keydown', function (e) {
    if (e.key !== 'Enter' && e.key !== ' ') return;
    var a = document.activeElement;
    if (!a || a.closest('.pop')) return;
    last = a;
    if (!a.matches('button, a')) { at = null; return; }
    var r = a.getBoundingClientRect(); at = box(r.left, r.top, r.right, r.bottom);
  }, true);
  function px(name) { return parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name)) || 0; }
  function place(el) {
    var vv = window.visualViewport, top = (vv ? vv.offsetTop : 0) + px('--sat') + EDGE;
    var bottom = (vv ? vv.offsetTop + vv.height : innerHeight) - px('--sab') - EDGE;
    var room = bottom - top, a = el.aureoAt, wide = el.classList.contains('wide');
    // Menus stay short enough to see what they belong to; forms may use the whole height.
    var cap = wide ? room : Math.min(room, el.classList.contains('form') ? 640 : 460), up = false;
    if (a && !wide) {
      var under = bottom - a.bottom - GAP, over = a.top - GAP - top;
      el.style.maxHeight = cap + 'px';
      up = el.offsetHeight > under && over > under;
      if (Math.max(under, over) >= 260) cap = Math.min(cap, up ? over : under);
    }
    el.style.maxHeight = Math.max(160, cap) + 'px';
    var w = el.offsetWidth, h = el.offsetHeight, x, y;
    if (!a || wide) {
      x = (innerWidth - w) / 2; y = top + (room - h) / 2;
      el.style.transformOrigin = 'center';
    } else {
      var right = (a.left + a.right) / 2 > innerWidth / 2;
      x = right ? a.right - w : a.left;
      y = up ? a.top - GAP - h : a.bottom + GAP;
      el.style.transformOrigin = (up ? 'bottom ' : 'top ') + (right ? 'right' : 'left');
    }
    el.style.left = Math.round(Math.max(EDGE, Math.min(x, innerWidth - w - EDGE))) + 'px';
    el.style.top = Math.round(Math.max(top, Math.min(y, bottom - h))) + 'px';
  }
  function all() { document.querySelectorAll('.pop[data-in]').forEach(place); }
  var grown = new ResizeObserver(all);
  window.addEventListener('resize', all);
  if (window.visualViewport) { visualViewport.addEventListener('resize', all); visualViewport.addEventListener('scroll', all); }
  // A question that unfolds at the lower edge is scrolled into view with its buttons.
  var asked = new MutationObserver(function (list) {
    list.forEach(function (m) { m.addedNodes.forEach(function (n) {
      var b = n.querySelector && (n.matches('button.danger') ? n : n.querySelector('button.danger'));
      if (b) requestAnimationFrame(function () { b.scrollIntoView({ block: 'nearest' }); });
    }); });
  });
  // Opened with the keyboard: the focus returns to where it was.
  window.aureoPopGone = function () { if (last && last.isConnected && !document.querySelector('.pop')) { last.focus(); last = null; } };
  window.aureoPop = function () {
    document.querySelectorAll('.pop:not([data-in])').forEach(function (el) {
      el.aureoAt = at; place(el); el.dataset.in = '1'; grown.observe(el);
      asked.observe(el, { childList: true, subtree: true });
      if (last) { el.focus({ preventScroll: true }); }
    });
  };
})();
