// Goes through a page for the app's eye, and tells in words what is on it: its parts from top to
// bottom with sizes, colours and texts, how much there is, and what looks wrong.
(function () {
  if (window.aureoEye) return;
  var VH = innerHeight, VW = innerWidth;
  function scroller() {
    var root = document.scrollingElement || document.documentElement;
    if (root.scrollHeight > VH + 40) return root;
    var best = root, most = 0;
    document.querySelectorAll('body *').forEach(function (e) {
      if (e.scrollHeight <= e.clientHeight + 40 || e.clientWidth < VW * 0.45 || e.clientHeight < VH * 0.4) return;
      var flow = getComputedStyle(e).overflowY;
      if ((flow === 'auto' || flow === 'scroll') && e.scrollHeight > most) { best = e; most = e.scrollHeight; }
    });
    return best;
  }
  function screens() { var s = scroller(); return Math.max(1, Math.ceil((s.scrollHeight - 30) / s.clientHeight)); }
  function to(y) { var s = scroller(); s.style.scrollBehavior = 'auto'; document.documentElement.style.scrollBehavior = 'auto'; s.scrollTop = y; }
  function hex(c) {
    var m = String(c).match(/[\d.]+/g);
    if (!m || (m.length > 3 && +m[3] < 0.05)) return '';
    return '#' + m.slice(0, 3).map(function (n) { return ('0' + Math.round(+n).toString(16)).slice(-2); }).join('');
  }
  function light(c) {
    var v = [1, 3, 5].map(function (i) { var x = parseInt(c.substr(i, 2), 16) / 255; return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4); });
    return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
  }
  function ratio(a, b) { var x = light(a), y = light(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); }
  // The colour behind words; nothing when a picture or a gradient is there.
  function behind(e) {
    for (var n = e; n && n.nodeType === 1; n = n.parentElement) {
      var s = getComputedStyle(n), c = hex(s.backgroundColor), m = String(s.backgroundColor).match(/[\d.]+/g);
      if (s.backgroundImage !== 'none' || /absolute|fixed|sticky/.test(s.position) && !c) return '';
      if (c) return m.length > 3 && +m[3] < 0.95 ? '' : c;
    }
    return '#ffffff';
  }
  function words(e) { return (e.innerText || '').replace(/\s+/g, ' ').trim(); }
  function own(e) { return Array.prototype.some.call(e.childNodes, function (n) { return n.nodeType === 3 && n.data.trim().length > 1; }); }
  // Where the words themselves stand, not the wide box around them.
  function line(e, r) {
    var range = document.createRange();
    range.selectNodeContents(e);
    var own = range.getBoundingClientRect();
    return own.width > 0 && own.width < r.width ? own : r;
  }
  // What lies over the middle of a button on the first screen, so that a finger never reaches it.
  function covers(e, r) {
    var x = r.left + r.width / 2, y = r.top + r.height / 2;
    if (x < 1 || y < 1 || x > VW - 1 || y > VH - 1 || e.hasAttribute('data-menu-button')) return null;
    var hit = document.elementFromPoint(x, y);
    if (!hit || e.contains(hit) || hit.contains(e) || hit.closest('a,button,label') === e.closest('a,button,label') && e.closest('a,button,label')) return null;
    // Its own ornament beside it, as the line under a dot, is no fault.
    var h = hit.getBoundingClientRect();
    return h.width * h.height < 4 * Math.max(r.width * r.height, 1600) && (e.closest('li') || e.parentElement).contains(hit) ? null : hit;
  }
  // The box whose edge cuts through these words from above or below. Folded and sliding ones are meant so.
  function cut(e, r) {
    for (var p = e.parentElement; p && p !== document.body; p = p.parentElement) {
      var s = getComputedStyle(p);
      if (/auto|scroll/.test(s.overflowY)) return false;
      if (!/hidden|clip/.test(s.overflowY)) { if (s.position === 'fixed') return false; continue; }
      var b = p.getBoundingClientRect();
      if (b.height < 60 || r.right < b.left || r.left > b.right) return false;
      if (r.top < b.top - 5 && r.bottom > b.top - 60 || r.bottom > b.bottom + 5 && r.top < b.bottom - 5) return true;
    }
    return false;
  }
  // The largest empty place in a grid above its last row, as [width, height].
  function hole(e) {
    var g = e.getBoundingClientRect(), kids = Array.prototype.map.call(e.children, function (k) { return k.getBoundingClientRect(); }).filter(function (k) { return k.width > 8 && k.height > 8; });
    if (kids.length < 6 || g.width < 240) return null;
    var high = Math.max.apply(null, kids.map(function (k) { return k.top; })) - g.top, step = g.width / 24, best = null, runs = [];
    for (var i = 0; i < 24; i++) {
      var x = g.left + step * (i + 0.5), run = 0, most = 0;
      for (var y = g.top + 5; y < g.top + high; y += 10) {
        run = kids.some(function (k) { return x > k.left - 2 && x < k.right + 2 && y > k.top - 2 && y < k.bottom + 2; }) ? 0 : run + 10;
        most = Math.max(most, run);
      }
      runs.push(most);
    }
    runs.forEach(function (_, i) {
      for (var j = i, low = 1e9; j < 24 && runs[j] >= 180; j++) {
        low = Math.min(low, runs[j]);
        var wide = (j - i + 1) * step;
        if (wide >= 160 && (!best || wide * low > best[0] * best[1])) best = [Math.round(wide), low];
      }
    });
    return best;
  }
  function tell() {
    to(0);
    var out = [], bad = [], fonts = {}, colours = {}, seen = 0, pics = 0, dead = 0, links = 0, parts = 0, tiny = 0, pale = 0, off = 0, hidden = 0, gaps = 0, cuts = 0, over = [], places = [], photos = [], LINES = 170;
    function add(line) { if (out.length < LINES) out.push(line); }
    function wrong(line) { if (bad.length < 14 && bad.indexOf(line) < 0) bad.push(line); }
    var all = document.querySelectorAll('body *'), s0 = scroller().scrollTop;
    for (var i = 0; i < all.length && i < 6000; i++) {
      var e = all[i], r = e.getBoundingClientRect();
      if (r.width < 2 || r.height < 2 || e.closest('svg') !== null && e.tagName.toLowerCase() !== 'svg') continue;
      var s = getComputedStyle(e);
      if (s.visibility === 'hidden' || s.display === 'none' || +s.opacity < 0.05) continue;
      var y = Math.round(r.top + s0), tag = e.tagName.toLowerCase(), at = 'y' + y + ' ', box = Math.round(r.width) + 'x' + Math.round(r.height);
      if (r.width > VW * 0.85 && r.height > 90 && (/^(section|header|footer|main|article|nav)$/.test(tag) || hex(s.backgroundColor) || s.backgroundImage !== 'none')) {
        if (tag !== 'main') parts++;
        add(at + '<' + tag + (e.className && typeof e.className === 'string' ? ' ' + e.className.split(/\s+/).slice(0, 2).join('.') : '') + '> ' + box +
          (hex(s.backgroundColor) ? ' bg ' + hex(s.backgroundColor) : '') + (s.backgroundImage !== 'none' ? ' image ' + s.backgroundImage.slice(0, 140) : '') + (/sticky|fixed/.test(s.position) ? ' ' + s.position : ''));
      }
      if (tag === 'img' || tag === 'video' || tag === 'picture' && !e.querySelector('img')) {
        pics++;
        if (r.width > 120 && r.height > 80) photos.push([r.left, r.top, r.right, r.bottom, e]);
        var src = e.currentSrc || e.src || (e.querySelector && e.querySelector('source') || {}).src || '';
        add(at + tag + ' ' + box + ' ' + src.slice(0, src.indexOf('data:') === 0 ? 30 : 220) + (e.alt ? ' "' + e.alt.slice(0, 60) + '"' : ''));
        if (tag === 'img' && e.complete && !e.naturalWidth && !(window.__aureo && window.__aureo.big && window.__aureo.big(e.getAttribute('src') || ''))) wrong('a picture does not load: ' + src.slice(0, 90));
        if (tag === 'img' && e.naturalWidth && s.objectFit === 'fill' && Math.abs(e.naturalWidth / e.naturalHeight - r.width / r.height) > 0.12 * r.width / r.height) wrong('a picture is squeezed out of shape: ' + src.slice(-60));
      }
      if (/^(a|button)$/.test(tag) && !e.disabled && +s.opacity > 0.5 && r.width > 8 && r.height > 8) {
        var over1 = covers(e, r);
        if (over1 && hidden++ < 2) wrong('cannot be tapped, <' + over1.tagName.toLowerCase() + (typeof over1.className === 'string' && over1.className ? ' ' + over1.className.split(/\s+/)[0] : '') + '> lies over it: <' + tag + '> "' + (words(e) || e.getAttribute('aria-label') || e.className || '').slice(0, 40) + '"');
      }
      if (s.display === 'grid' && gaps < 2) {
        var empty = hole(e);
        if (empty) { gaps++; wrong('the grid at y' + y + ' has an empty place of ' + empty.join('x') + 'px: "' + words(e).slice(0, 40) + '". Fill its rows, or give large tiles and plain rows grids of their own'); }
      }
      if (tag === 'a') { links++; if (!e.getAttribute('href') || e.getAttribute('href') === '#') dead++; }
      if (r.right > VW + 3 && s.position !== 'fixed' && r.left < VW && !e.closest('[style*="overflow"]')) {
        var clipped = false;
        for (var p = e.parentElement; p && p !== document.body; p = p.parentElement) if (/hidden|auto|scroll|clip/.test(getComputedStyle(p).overflowX)) { clipped = true; break; }
        if (!clipped && off++ < 3) wrong('wider than the screen: <' + tag + '> "' + words(e).slice(0, 40) + '"');
      }
      if (!own(e)) continue;
      var t = words(e), size = Math.round(parseFloat(s.fontSize) * 10) / 10, c = hex(s.color), family = s.fontFamily.split(',')[0].replace(/["']/g, '');
      if (!t) continue;
      seen += t.split(' ').length; fonts[family] = (fonts[family] || 0) + t.length; colours[c] = (colours[c] || 0) + t.length;
      var back = c && behind(e);
      if (places.length < 220 && size >= 11 && r.left < VW && r.right > 0 && t.length < 160) places.push([t.slice(0, 80), Math.round(r.left + r.width / 2), y, size, c, back ? null : line(e, r), r]);
      if (size < 11 && t.length > 6 && tiny++ < 2) wrong('text of only ' + size + 'px: "' + t.slice(0, 40) + '"');
      if (back && ratio(c, back) < (size >= 24 ? 2.6 : 3.6) && pale++ < 4) wrong('hard to read, ' + c + ' on ' + back + ': "' + t.slice(0, 40) + '"');
      if (s.overflow === 'hidden' && s.textOverflow !== 'ellipsis' && e.scrollHeight > e.clientHeight + 6 && e.clientHeight > 0) wrong('text is cut off: "' + t.slice(0, 50) + '"');
      else if (cuts < 3 && r.left < VW && r.right > 0 && cut(e, r)) { cuts++; wrong('text runs out of its box and is cut off: "' + t.slice(0, 50) + '"'); }
      if (/^h[1-6]$/.test(tag) || size >= 20 || /^(a|button)$/.test(tag) || t.length > 30)
        add(at + tag + ' ' + size + 'px/' + s.fontWeight + ' ' + c + (tag === 'button' || tag === 'a' && hex(s.backgroundColor) ? ' ' + box + ' bg ' + (hex(s.backgroundColor) || 'none') + ' radius ' + s.borderTopLeftRadius : '') + ' "' + t.slice(0, 150) + '"');
    }
    // Words on a photo: whether they can be read there only the picture of the page can tell.
    var lie = [];
    places.forEach(function (p) {
      var r = p.pop(), at = p.pop(), x = r.left + r.width / 2, m = r.top + r.height / 2;
      var on = photos.some(function (f) { return x > f[0] && x < f[2] && m > f[1] && m < f[3]; });
      if (!on) return;
      if (over.length < 10) over.push(p[0].slice(0, 40));
      if (lie.length < 24 && p[4] && at) lie.push([p[0].slice(0, 40), Math.round(at.left), Math.round(at.top + s0), Math.round(at.width), Math.round(at.height), p[4], p[3]]);
    });
    function top(o, n) { return Object.keys(o).filter(Boolean).sort(function (a, b) { return o[b] - o[a]; }).slice(0, n).join(', '); }
    if (links && dead / links > 0.3 && dead > 3) wrong(dead + ' of ' + links + ' links lead nowhere');
    var body = getComputedStyle(document.body);
    return JSON.stringify({ title: document.title, wide: VW, high: scroller().scrollHeight, words: seen, pictures: pics + document.querySelectorAll('svg,canvas').length, photos: pics, parts: parts, links: links,
      fonts: top(fonts, 5), colours: top(colours, 6), back: hex(body.backgroundColor) || '#ffffff', wrong: bad, outline: out, over: over, lie: lie, places: places });
  }
  window.aureoEye = {
    wake: function (most) { var n = Math.min(screens(), most), i = 0; (function next() { if (i > n) return; to(i++ * VH * 0.9); setTimeout(next, 320); })(); return screens(); },
    top: function () { to(0); return screens(); },
    go: function (i) { to(i * scroller().clientHeight); return 1; },
    tell: tell,
  };
})();
