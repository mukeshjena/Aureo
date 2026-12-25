// Runs first in every frame of an answer: takes the theme from the app, tells it how high the
// content is, ends loops that never stop, and offers a next message after a tap.
(function () {
  var root = document.documentElement, last = 0, since = 0, calls = 0;
  function send(m) { parent.postMessage(m, '*'); }
  window.__aureoOk = function () {
    if (++calls & 127) return true;
    var now = performance.now();
    if (!since) { since = now; setTimeout(function () { since = 0; }, 0); }
    if (now - since > 1200) { since = 0; throw new Error('This loop ran too long and was stopped.'); }
    return true;
  };
  function size() {
    // A diagram that is still loading keeps the place it was given.
    var b = document.body; if (!b || window.aureoWait) return;
    var h = Math.ceil(b.getBoundingClientRect().height);
    if (h !== last) { last = h; send({ aureoHeight: h }); }
  }
  function show() { root.classList.add('ready'); size(); }
  addEventListener('message', function (e) {
    var lib = e.source === parent && e.data && e.data.aureoLib;
    if (typeof lib === 'string') {
      if (!lib) return window.aureoFail('The drawing library is missing.');
      var tag = document.createElement('script'); tag.textContent = lib; document.head.appendChild(tag);
      window.aureoHas = 1; if (root.dataset.theme) window.aureoDraw();
      return;
    }
    var l = e.source === parent && e.data && e.data.aureoLook; if (!l) return;
    root.dataset.theme = l.dark ? 'dark' : 'light';
    root.style.setProperty('--accent', String(l.accent));
    show(); if (window.aureoDraw && window.aureoHas) window.aureoDraw();
  });
  window.aureo = { ask: function (text) { send({ aureoAsk: String(text).slice(0, 400) }); } };
  window.aureoSend = send; window.aureoSize = size;
  window.aureoFail = function (why) { send({ aureoFail: 1, why: String((why && why.message) || why || '') }); };
  document.addEventListener('click', function (e) {
    var el = e.target.closest && e.target.closest('[data-ask]'); if (el) window.aureo.ask(el.dataset.ask || el.textContent);
    // Links lead nowhere from here.
    var a = e.target.closest && e.target.closest('a[href]'); if (a && a.getAttribute('href').charAt(0) !== '#') e.preventDefault();
  });
  document.addEventListener('submit', function (e) { e.preventDefault(); });
  // A script that breaks before anything is seen leaves an empty place; the app says so.
  var broke = false; addEventListener('error', function () { broke = true; });
  document.addEventListener('DOMContentLoaded', function () {
    new ResizeObserver(size).observe(document.body); size();
    setTimeout(function () { show(); if (broke && last < 12 && !window.aureoWait) window.aureoFail(); }, 700);
    if (window.aureoWait) setTimeout(function () { if (window.aureoWait) window.aureoFail('It took too long.'); }, 20000);
  });
  send({ aureoHello: 1 });
})();
