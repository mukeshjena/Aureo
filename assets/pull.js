// Pull down at the top of a page marked [data-pull] to press the [data-refresh] buttons of it, or
// those in the header beside it. Buttons may be hidden: on a touch screen they are.
(function () {
  if (window.aureoPull) return;
  window.aureoPull = true;
  var page = null, y0 = 0, x0 = 0, d = 0, sign = null, from = null, FULL = 64;
  function show() {
    if (!sign) { sign = document.createElement('div'); sign.className = 'pull'; sign.setAttribute('aria-hidden', 'true'); sign.innerHTML = '<i></i>'; }
    if (!sign.isConnected) document.body.appendChild(sign);
    return sign;
  }
  function move(px) { var s = show(); s.style.transform = 'translate(-50%,' + px + 'px)'; s.style.opacity = Math.min(1, px / 40); s.firstChild.style.transform = 'rotate(' + px * 4 + 'deg)'; }
  function away() { if (!sign) return; sign.classList.remove('spin'); sign.classList.add('ease'); move(0); setTimeout(function () { if (sign) sign.classList.remove('ease'); }, 220); }
  // Whatever scrolls between the finger and the page has to be at its top.
  function atTop(el, p) {
    for (; el; el = el.parentElement) { if (el.scrollTop > 0) return false; if (el === p) return true; }
    return true;
  }
  // The page of a finger, unless it is in a popup that lies over the page.
  function pageOf(el) {
    var p = el && el.closest && el.closest('[data-pull]'), over = p && el.closest('[role="dialog"], .pop-scrim, .side-scrim');
    return p && !(over && p.contains(over)) && atTop(el, p) ? p : null;
  }
  function buttons(p) {
    var own = p.querySelectorAll('[data-refresh]'), whole = p.closest('main');
    return Array.prototype.slice.call(own.length || !whole ? own : whole.querySelectorAll('[data-refresh]'));
  }
  document.addEventListener('touchstart', function (e) {
    from = e.target;
    page = e.touches.length === 1 && !(sign && sign.classList.contains('spin')) ? pageOf(from) : null;
    if (page) { y0 = e.touches[0].clientY; x0 = e.touches[0].clientX; d = 0; }
  }, { passive: true });
  document.addEventListener('touchmove', function (e) {
    if (!page) return;
    if (e.touches.length > 1) { page = null; if (d) away(); return; }
    var dy = e.touches[0].clientY - y0, dx = Math.abs(e.touches[0].clientX - x0);
    if (dy < 8 && d === 0) { if (dy < -4 || dx > 12) page = null; return; }
    if (!atTop(from, page)) { page = null; away(); return; }
    d = Math.max(0, Math.min(96, dy * 0.45)); move(d);
  }, { passive: true });
  function end() {
    if (!page) return;
    var all = buttons(page);
    page = null;
    if (d < FULL || !all.length) { if (d) away(); return; }
    all.forEach(function (b) { b.click(); });
    sign.classList.add('ease', 'spin'); move(FULL);
    // Spins until every part of the page says it is done, but long enough to be seen.
    var t0 = Date.now(), t = setInterval(function () {
      var now = Date.now() - t0, busy = all.some(function (b) { return b.isConnected && b.getAttribute('aria-busy') === 'true'; });
      if (now > 500 && (!busy || now > 20000)) { clearInterval(t); away(); }
    }, 120);
  }
  document.addEventListener('touchend', end, { passive: true });
  document.addEventListener('touchcancel', function () { if (page) { page = null; away(); } }, { passive: true });
})();
