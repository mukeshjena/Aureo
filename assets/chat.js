(function () {
  if (window.aureoPut) return;
  var box = function () { return document.querySelector('.composer textarea, .code-composer textarea'); };
  // Puts words into the message box the way typing does, so the app sees them.
  window.aureoPut = function (words, before) {
    var t = box(); if (!t) return;
    var old = t.value, all = before ? words + old : (old && !/\s$/.test(old) ? old + ' ' : old) + words;
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set.call(t, all);
    t.dispatchEvent(new Event('input', { bubbles: true }));
    t.focus();
    setTimeout(function () { t.selectionStart = t.selectionEnd = t.value.length; t.scrollTop = t.scrollHeight; }, 40);
  };

  // Marked words can be quoted into the next message.
  var pill = null, words = '', near = 0;
  function hide() { clearInterval(near); if (pill) pill.hidden = true; }
  function look() {
    var s = document.getSelection(), t = box();
    var at = s && s.rangeCount && !s.isCollapsed && s.anchorNode;
    var el = at && (at.nodeType === 1 ? at : at.parentElement);
    words = el && t && el.closest('.messages .column') && !el.closest('textarea, input, button') ? s.toString().trim() : '';
    if (!words) return hide();
    if (!pill) {
      pill = document.createElement('button');
      pill.className = 'quote-pill'; pill.type = 'button'; pill.textContent = '\u201c Quote';
      // Pressing it must not take the marking away.
      pill.addEventListener('pointerdown', function (e) { e.preventDefault(); });
      pill.addEventListener('click', function () {
        var q = words.split('\n').map(function (l) { return '> ' + l; }).join('\n');
        document.getSelection().removeAllRanges(); hide();
        window.aureoPut(q + '\n\n', true);
      });
      document.body.appendChild(pill);
    }
    pill.hidden = false;
    // Another page takes the words away without a sign of it.
    clearInterval(near); near = setInterval(function () { if (!el.isConnected || !t.isConnected) hide(); }, 250);
    var r = t.closest('.composer, .code-composer').getBoundingClientRect();
    pill.style.left = (r.left + r.width / 2) + 'px';
    pill.style.top = (r.top - 46) + 'px';
  }
  var due = 0;
  document.addEventListener('selectionchange', function () { clearTimeout(due); due = setTimeout(look, 180); });

  // Finding words in the open conversation. The page itself is not changed.
  var hits = [], now = -1;
  function paint() {
    if (!window.CSS || !CSS.highlights || !window.Highlight) return;
    CSS.highlights.delete('aureo-find'); CSS.highlights.delete('aureo-here');
    if (!hits.length) return;
    CSS.highlights.set('aureo-find', new (Function.prototype.bind.apply(Highlight, [null].concat(hits)))());
    var here = new Highlight(hits[now]); here.priority = 1;
    CSS.highlights.set('aureo-here', here);
  }
  function show() {
    var m = document.querySelector('.messages'), r = hits[now];
    if (m && r) {
      var a = r.getBoundingClientRect(), b = m.getBoundingClientRect();
      m.scrollTo({ top: m.scrollTop + a.top - b.top - b.height / 3 });
    }
    paint();
    return [hits.length ? now + 1 : 0, hits.length];
  }
  window.aureoFind = function (what) {
    hits = []; now = -1;
    var q = what.toLowerCase(), c = document.querySelector('.messages .column');
    if (q && c) for (var i = 0; i < c.children.length && hits.length < 2000; i++) {
      var w = document.createTreeWalker(c.children[i], NodeFilter.SHOW_TEXT), n, all = '', parts = [];
      while ((n = w.nextNode())) { if (n.parentElement.closest('button, svg, style')) continue; parts.push([all.length, n]); all += n.data; }
      var low = all.toLowerCase(), k = 0;
      if (low.length !== all.length) continue;
      var spot = function (p, end) {
        for (var j = parts.length - 1; j >= 0; j--) if (parts[j][0] < p || (!end && parts[j][0] === p)) return [parts[j][1], p - parts[j][0]];
        return [parts[0][1], 0];
      };
      while ((k = low.indexOf(q, k)) >= 0 && hits.length < 2000) {
        var r = document.createRange(), s = spot(k, false), e = spot(k + q.length, true);
        r.setStart(s[0], s[1]); r.setEnd(e[0], e[1]); k += q.length;
        // Words nobody can see, such as folded thoughts, do not count.
        if (r.getBoundingClientRect().width > 1) hits.push(r);
      }
    }
    // The newest hit is the most likely one.
    now = hits.length - 1;
    return show();
  };
  window.aureoStep = function (d) { if (hits.length) now = (now + d + hits.length) % hits.length; return show(); };
  window.aureoFound = function () { hits = []; now = -1; paint(); };
})();
