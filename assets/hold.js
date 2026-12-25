// Touch and hold an entry of a list, then move it up or down. The list is `.holds`, an entry has
// `data-hold` with its name. `aureoHold(list)` makes a list listen; `aureoHeld(names)` gets the new order.
(function () {
  if (window.aureoHold) return;
  var HOLD = 350, SLIP = 9, EDGE = 90, BACK = 170;
  var s = null, swallow = 0;
  function names(list) { return [].map.call(list, function (e) { return e.dataset.hold; }); }
  function wait(list, t, y, x) {
    var el = t.closest && t.closest('[data-hold]');
    if (s || !el || el.querySelector('.confirm')) return;
    s = { list: list, el: el, x: x, y: y, now: y, up: false };
    s.timer = setTimeout(lift, HOLD);
  }
  function lift() {
    s.up = true; s.all = [].slice.call(s.list.querySelectorAll('[data-hold]'));
    s.at = s.to = s.all.indexOf(s.el);
    s.box = s.all.map(function (e) { return { top: e.offsetTop, tall: e.offsetHeight }; });
    s.view = s.list.closest('.page'); s.from = s.view ? s.view.scrollTop : 0;
    s.gap = s.all.length > 1 ? s.box[1].top - s.box[0].top - s.box[0].tall : 0;
    s.list.classList.add('sorting'); s.el.classList.add('held');
    if (navigator.vibrate) navigator.vibrate(12);
    s.frame = requestAnimationFrame(glide);
  }
  function put() {
    var b = s.box, me = b[s.at], last = b[b.length - 1];
    var dy = s.now - s.y + (s.view ? s.view.scrollTop - s.from : 0);
    dy = Math.max(b[0].top - me.top, Math.min(last.top + last.tall - me.top - me.tall, dy));
    s.el.style.transform = 'translateY(' + dy + 'px)';
    var top = me.top + dy, end = top + me.tall, to = s.at;
    b.forEach(function (o, i) {
      var half = o.top + o.tall / 2;
      if (i < s.at && top < half) to = Math.min(to, i);
      if (i > s.at && end > half) to = Math.max(to, i);
    });
    if (to === s.to) return;
    s.to = to;
    s.all.forEach(function (e, i) {
      if (i === s.at) return;
      var way = i > s.at && i <= to ? -1 : i < s.at && i >= to ? 1 : 0;
      e.style.transform = way ? 'translateY(' + way * (me.tall + s.gap) + 'px)' : '';
    });
  }
  // Near the upper or lower edge the page moves along.
  function glide() {
    if (!s || !s.up) return;
    if (s.view) {
      var r = s.view.getBoundingClientRect(), a = s.now - r.top, z = r.bottom - s.now;
      var by = a < EDGE ? a - EDGE : z < EDGE ? EDGE - z : 0;
      if (by && s.now !== s.y) { s.view.scrollTop += Math.max(-12, Math.min(12, by / 6)); put(); }
    }
    s.frame = requestAnimationFrame(glide);
  }
  function move(e, x, y) {
    if (!s) return;
    if (!s.up) { if (Math.hypot(x - s.x, y - s.y) > SLIP) drop(true); return; }
    if (e.cancelable) e.preventDefault();
    s.now = y; put();
  }
  function drop(calm) {
    if (!s) return;
    var d = s; s = null; clearTimeout(d.timer); cancelAnimationFrame(d.frame);
    if (!d.up) return;
    swallow = Date.now() + 350;
    if (calm) d.to = d.at;
    var b = d.box, me = b[d.at], o = b[d.to];
    var goal = d.to > d.at ? o.top + o.tall - me.tall - me.top : o.top - me.top;
    d.el.classList.add('down'); d.el.style.transform = 'translateY(' + goal + 'px)';
    if (calm) d.all.forEach(function (e) { if (e !== d.el) e.style.transform = ''; });
    function clear() {
      if (!d.list) return;
      var l = d.list; d.list = null; seen.disconnect();
      l.classList.remove('sorting'); d.el.classList.remove('held', 'down');
      d.all.forEach(function (e) { e.style.transform = ''; });
    }
    // The page draws the new order itself; in that moment nothing may be pushed aside any more.
    var seen = new MutationObserver(clear);
    setTimeout(function () {
      if (d.to === d.at) return clear();
      seen.observe(d.list, { childList: true });
      var next = d.all.slice(); next.splice(d.at, 1); next.splice(d.to, 0, d.el);
      tell(next); setTimeout(clear, 600);
    }, BACK);
  }
  function tell(all) { if (window.aureoHeld) window.aureoHeld(names(all)); }
  window.aureoHold = function (list) {
    if (!list || list.aureoHolds) return;
    list.aureoHolds = true;
    list.addEventListener('touchstart', function (e) {
      if (e.touches.length > 1) return drop(true);
      wait(list, e.target, e.touches[0].clientY, e.touches[0].clientX);
    }, { passive: true });
    list.addEventListener('touchmove', function (e) { move(e, e.touches[0].clientX, e.touches[0].clientY); }, { passive: false });
    list.addEventListener('touchend', function () { drop(false); });
    list.addEventListener('touchcancel', function () { drop(true); });
    list.addEventListener('pointerdown', function (e) { if (e.pointerType === 'mouse' && !e.button) wait(list, e.target, e.clientY, e.clientX); });
    list.addEventListener('contextmenu', function (e) { if (s) e.preventDefault(); });
    list.addEventListener('click', function (e) { if (Date.now() < swallow) { e.stopPropagation(); e.preventDefault(); } }, true);
    // With a keyboard the arrows do the same.
    list.addEventListener('keydown', function (e) {
      var way = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0, el = e.target;
      if (!way || !el.dataset || !el.dataset.hold) return;
      var all = [].slice.call(list.querySelectorAll('[data-hold]')), i = all.indexOf(el), j = i + way;
      e.preventDefault(); if (j < 0 || j >= all.length) return;
      all.splice(i, 1); all.splice(j, 0, el); tell(all);
      setTimeout(function () { el.focus(); }, 80);
    });
  };
  document.addEventListener('pointermove', function (e) { if (s && e.pointerType === 'mouse') move(e, e.clientX, e.clientY); });
  document.addEventListener('pointerup', function (e) { if (e.pointerType === 'mouse') drop(false); });
})();
