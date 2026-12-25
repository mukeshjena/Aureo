// The sidebar's destinations glide into one row of icons while the chats scroll up, and back.
// `--p` on .side-pin says how far they are: 0 is the list of rows, 1 the row of icons. Everything
// listens on the document and looks the elements up, so a sidebar drawn anew needs nothing.
(function () {
  if (window.aureoSide) return;
  // Moved less than this from where it rested, it goes back there.
  var FIRM = 48;
  var queued = false, rest = 0, tall = 0, easing = 0, quiet = 0, down = false;
  var calm = matchMedia('(prefers-reduced-motion: reduce)');
  function find() { return document.querySelector('.side-home'); }
  // How far to scroll until the chats touch the row of icons; less when chats went missing.
  function reach(b, most) {
    var room = b.querySelector('.side-room'), head = b.querySelector('.side-head');
    return Math.max(1, Math.min(room.offsetHeight - head.offsetHeight, most));
  }
  function whole(b) { return b.querySelector('.side-room').offsetHeight - b.querySelector('.side-head').offsetHeight; }
  function draw() {
    queued = false;
    var b = find(); if (!b) return;
    var pin = b.querySelector('.side-pin'), at = Math.max(0, b.scrollTop), most = b.scrollHeight - b.clientHeight;
    var far = reach(b, most), few = pin.classList.contains('few');
    // Too few chats to get there: the rows scroll with them. Decided at the top, where it is not seen.
    if (at < 1) few = most < whole(b);
    var p = few ? 0 : at / far; p = p > .995 ? 1 : p;
    if (p >= 1) rest = 1; else if (at < 1) rest = 0;
    // Without motion the rows just scroll away, and the icons are there at the end.
    var loose = few || (calm.matches && p < 1); if (loose) p = 0;
    var was = parseFloat(pin.style.getPropertyValue('--p')) || 0;
    if (Math.abs(p - was) > .4 && !calm.matches) ease(pin);
    if (p !== was) pin.style.setProperty('--p', p === 1 || p === 0 ? p : p.toFixed(4));
    pin.classList.toggle('few', few); pin.classList.toggle('loose', loose); pin.classList.toggle('tight', p > .3);
    more(b, most - at);
  }
  // A jump, because chats went missing or a key was pressed, is not shown as one.
  function ease(pin) {
    clearTimeout(easing); pin.classList.add('ease');
    easing = setTimeout(function () { pin.classList.remove('ease'); }, 280);
  }
  // Near the end the next chats are asked for, once for each height of the list.
  function more(b, left) {
    var next = b.querySelector('.chats-more'); if (!next) { tall = 0; return; }
    if (left > 900 || tall === b.scrollHeight) return;
    tall = b.scrollHeight; next.click();
  }
  function ask() { if (!queued) { queued = true; requestAnimationFrame(draw); } }
  // The scrolling has ended by itself: nothing stays halfway.
  function settle() {
    var b = find(); if (!b || down || calm.matches) return;
    var pin = b.querySelector('.side-pin'), at = b.scrollTop, far = reach(b, b.scrollHeight - b.clientHeight);
    if (pin.classList.contains('few') || at < 1 || at >= far - 1) return;
    // While a chat is being renamed its row must stay in view.
    var typing = document.activeElement; if (typing && typing.tagName === 'INPUT' && b.contains(typing)) return;
    var up = rest ? far - at < FIRM : at >= FIRM;
    b.scrollTo({ top: up ? far : 0, behavior: 'smooth' });
  }
  function ours(e) { return e.target.classList && e.target.classList.contains('side-home'); }
  document.addEventListener('scroll', function (e) {
    if (!ours(e)) return;
    ask();
    if (!('onscrollend' in window)) { clearTimeout(quiet); quiet = setTimeout(settle, 160); }
  }, { capture: true, passive: true });
  document.addEventListener('scrollend', function (e) { if (ours(e)) settle(); }, true);
  document.addEventListener('touchstart', function () { down = true; }, { capture: true, passive: true });
  ['touchend', 'touchcancel'].forEach(function (n) {
    document.addEventListener(n, function (e) { down = e.touches.length > 0; }, { capture: true, passive: true });
  });
  window.addEventListener('resize', ask);
  window.aureoSide = {
    look: ask,
    top: function () { var b = find(); if (!b) return; tall = 0; b.scrollTo({ top: 0, behavior: 'instant' }); draw(); b.querySelector('.side-pin').classList.remove('ease'); }
  };
  ask();
})();
