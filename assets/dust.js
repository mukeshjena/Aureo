// A row that is deleted falls to dust: it is painted once, cut into grains, and the wind takes
// them from left to right while the row closes. `await aureoDust(selector)` ends when it is gone.
(function () {
  if (window.aureoDust) return;
  var MOST = 9000, WAVE = 420, LIFE = 720, SHUT = 220;
  function clear(c) { return !c || c === 'transparent' || /, 0\)$/.test(c) || /\/ 0\)$/.test(c); }
  function behind(el) { for (; el; el = el.parentElement) { var c = getComputedStyle(el).backgroundColor; if (!clear(c)) return c; } return '#888'; }
  // Backgrounds, words and icons are all a row has.
  function paint(el, box) {
    var c = document.createElement('canvas'); c.width = Math.ceil(box.width); c.height = Math.ceil(box.height);
    var g = c.getContext('2d', { willReadFrequently: true }); g.translate(-box.left, -box.top);
    g.fillStyle = behind(el); g.fillRect(box.left, box.top, box.width, box.height);
    el.querySelectorAll('*').forEach(function (n) {
      var r = n.getBoundingClientRect(); if (!r.width || r.bottom < box.top || r.top > box.bottom) return;
      var s = getComputedStyle(n);
      if (n.tagName === 'path') {
        var svg = n.ownerSVGElement.getBoundingClientRect(), k = svg.width / 60, p = new Path2D(n.getAttribute('d'));
        g.save(); g.translate(svg.left, svg.top); g.scale(k, k); g.translate(2, 2);
        if (n.classList.contains('line')) { g.strokeStyle = s.stroke; g.lineWidth = 3.75; g.lineCap = g.lineJoin = 'round'; g.stroke(p); } else { g.fillStyle = s.color; g.fill(p); }
        g.restore(); return;
      }
      if (n instanceof HTMLElement && !clear(s.backgroundColor)) { g.fillStyle = s.backgroundColor; g.beginPath(); g.roundRect(r.left, r.top, r.width, r.height, Math.min(parseFloat(s.borderRadius) || 0, r.height / 2)); g.fill(); }
      n.childNodes.forEach(function (t) {
        if (t.nodeType !== 3) return;
        g.font = s.fontWeight + ' ' + s.fontSize + ' ' + s.fontFamily; g.fillStyle = s.color; g.textBaseline = 'middle';
        var word = /\S+/g, m, span = document.createRange();
        while ((m = word.exec(t.data))) {
          span.setStart(t, m.index); span.setEnd(t, m.index + m[0].length);
          var w = span.getBoundingClientRect(); if (w.bottom <= r.bottom + 1 && w.width) g.fillText(m[0], w.left, (w.top + w.bottom) / 2);
        }
      });
    });
    return g.getImageData(0, 0, c.width, c.height);
  }
  function grains(el, box, most) {
    var img; try { img = paint(el, box); } catch (e) { return []; }
    var size = Math.max(2, Math.ceil(Math.sqrt(box.width * box.height / most))), out = [];
    for (var y = 0; y < img.height; y += size) for (var x = 0; x < img.width; x += size) {
      var i = (y * img.width + x) * 4; if (img.data[i + 3] < 20) continue;
      out.push({ x: box.left + x, y: box.top + y, s: size, c: 'rgb(' + img.data[i] + ',' + img.data[i + 1] + ',' + img.data[i + 2] + ')',
        at: x / img.width * WAVE + Math.random() * 90, vx: 14 + Math.random() * 74, vy: -12 - Math.random() * 62, w: Math.random() * 6.3 });
    }
    return out;
  }
  function shut(el) {
    el.style.height = el.offsetHeight + 'px'; el.style.overflow = 'hidden'; el.offsetHeight;
    el.style.transition = 'height ' + SHUT + 'ms cubic-bezier(.3,0,.2,1), min-height ' + SHUT + 'ms, padding ' + SHUT + 'ms, margin ' + SHUT + 'ms';
    ['height', 'minHeight', 'paddingTop', 'paddingBottom', 'marginTop', 'marginBottom'].forEach(function (k) { el.style[k] = '0'; });
    el.style.border = '0';
    return new Promise(function (r) { setTimeout(r, SHUT + 20); });
  }
  window.aureoDust = async function (which) {
    var rows = Array.prototype.slice.call(document.querySelectorAll(which)); if (!rows.length) return;
    var seen = rows.map(function (el) { return [el, el.getBoundingClientRect()]; }).filter(function (p) { return p[1].height && p[1].bottom > 0 && p[1].top < innerHeight; });
    if (matchMedia('(prefers-reduced-motion: reduce)').matches || !seen.length) { await Promise.all(rows.map(shut)); return; }
    var all = [];
    seen.forEach(function (p, i) { grains(p[0], p[1], MOST / seen.length).forEach(function (q) { q.at += i * 70; all.push(q); }); });
    var c = document.createElement('canvas'), d = Math.min(2, devicePixelRatio || 1); c.className = 'dust'; c.width = innerWidth * d; c.height = innerHeight * d;
    c.style.cssText = 'position:fixed;inset:0;width:100vw;height:100vh;pointer-events:none;z-index:9999';
    document.body.appendChild(c); var g = c.getContext('2d'); g.scale(d, d);
    var t0 = performance.now(), end = WAVE + 90 + LIFE + (seen.length - 1) * 70, closing = null;
    if (navigator.vibrate) try { navigator.vibrate(8); } catch (e) {}
    await new Promise(function (over) {
      (function frame() {
        var t = performance.now() - t0; g.clearRect(0, 0, innerWidth, innerHeight);
        seen.forEach(function (p, i) { var k = Math.min(1, Math.max(0, (t - i * 70) / WAVE)); p[0].style.clipPath = 'inset(0 0 0 ' + k * 100 + '%)'; });
        for (var i = 0; i < all.length; i++) {
          var q = all[i], a = t - q.at; if (a < 0 || a > LIFE) continue;
          var k = a / LIFE, e = k * (2 - k);
          g.globalAlpha = 1 - k * k; g.fillStyle = q.c;
          var s = q.s * (1 - k * .55); g.fillRect(q.x + q.vx * e + Math.sin(q.w + k * 5) * 5 * k, q.y + q.vy * e, s, s);
        }
        if (!closing && t > WAVE + (seen.length - 1) * 70 + 60) closing = Promise.all(rows.map(shut));
        if (t < end) requestAnimationFrame(frame); else over();
      })();
    });
    c.remove(); await closing;
  };
})();
