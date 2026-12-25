// The app's side of frames in answers, and the full screen for pictures.
(function () {
  if (window.aureoRich) return;
  var root = document.documentElement, media = matchMedia('(prefers-color-scheme: dark)'), told = '', MOST = 2400;
  function look() {
    var t = root.dataset.theme, dark = t === 'dark' || (t !== 'light' && media.matches);
    return { dark: dark, accent: getComputedStyle(root).getPropertyValue('--accent').trim() || '#3b82f6' };
  }
  function frames() { return Array.prototype.slice.call(document.querySelectorAll('iframe.rich-frame')); }
  function tell(f, l) { if (f.contentWindow) f.contentWindow.postMessage({ aureoLook: l }, '*'); }
  function changed() {
    var l = look(), key = l.dark + l.accent; if (key === told) return;
    told = key; frames().forEach(function (f) { tell(f, l); });
  }
  new MutationObserver(changed).observe(root, { attributes: true, attributeFilter: ['data-theme', 'style'] });
  media.addEventListener('change', changed);

  // A proposal is taken only after a real tap in that example, not too often, and only into the
  // message box: sending stays with the person.
  var asked = 0, put = '';
  function ask(f, text) {
    var now = Date.now(), act = navigator.userActivation;
    text = String(text).replace(/[\u0000-\u001f\u007f\u27e6\u27e7]+/g, ' ').trim().slice(0, 400);
    if (!text || now - asked < 1200 || document.activeElement !== f || (act && !act.isActive)) return;
    asked = now;
    var t = document.querySelector('.composer textarea, .code-composer textarea'); if (!t || !window.aureoPut) return;
    // A second proposal takes the place of the first; words of the person stay.
    if (put && t.value === put) t.value = '';
    window.aureoPut(text); put = t.value;
  }
  // The drawing libraries are files of the app. Each is read once, when an answer first needs it.
  var libs = {};
  function lib(name) {
    var at = (window.aureoLibs || {})[name];
    return libs[name] = libs[name] || (at ? fetch(at).then(function (r) { if (!r.ok) throw 0; return r.text(); }) : Promise.reject()).catch(function () { libs[name] = null; return ''; });
  }
  window.addEventListener('message', function (e) {
    var d = e.data; if (!d || typeof d !== 'object') return;
    var f = frames().find(function (x) { return x.contentWindow === e.source; }); if (!f) return;
    if (d.aureoHello) tell(f, look());
    else if (typeof d.aureoNeed === 'string') lib(d.aureoNeed).then(function (t) { if (f.contentWindow) f.contentWindow.postMessage({ aureoLib: t }, '*'); });
    else if (typeof d.aureoHeight === 'number' && d.aureoHeight >= 0) {
      f.style.height = Math.min(Math.ceil(d.aureoHeight), MOST) + 'px'; f.parentElement.classList.add('ready');
      if (d.aureoHeight > 11) f.parentElement.classList.remove('failed');
      // A conversation that is read at its end stays there.
      window.dispatchEvent(new Event('resize'));
    } else if (typeof d.aureoAsk === 'string') ask(f, d.aureoAsk);
    else if (typeof d.aureoSvg === 'string' && d.aureoSvg.length < 3e6) f.aureoShot = 'data:image/svg+xml;base64,' + btoa(unescape(encodeURIComponent(d.aureoSvg)));
    else if (typeof d.aureoPng === 'string' && d.aureoPng.indexOf('data:image/png;base64,') === 0) f.aureoShot = d.aureoPng;
    else if (d.aureoFail) {
      var note = f.parentElement.querySelector('.rich-fail'), why = String(d.why || '').replace(/\s+/g, ' ').trim().slice(0, 140);
      if (note) { if (why) note.dataset.why = why; else delete note.dataset.why; }
      f.parentElement.classList.add('failed');
    }
  });

  // Two fingers zoom, one moves, a double tap goes in and out again.
  function stage() {
    var box = document.querySelector('.gaze-stage'), pan = box && box.querySelector('.gaze-pan'); if (!pan || box.aureoOn) return;
    box.aureoOn = 1;
    var s = 1, x = 0, y = 0, on = new Map(), far = 0, tap = 0, moved = 0;
    function set(soft) {
      var r = box.getBoundingClientRect(), w = pan.offsetWidth * s, h = pan.offsetHeight * s;
      var mx = Math.max(0, (w - r.width) / 2), my = Math.max(0, (h - r.height) / 2);
      x = Math.max(-mx, Math.min(mx, x)); y = Math.max(-my, Math.min(my, y));
      pan.style.transition = soft && !matchMedia('(prefers-reduced-motion: reduce)').matches ? 'transform .2s ease-out' : 'none';
      pan.style.transform = 'translate(' + x + 'px,' + y + 'px) scale(' + s + ')';
    }
    function zoom(to, cx, cy, soft) {
      var r = box.getBoundingClientRect(), px = cx - r.left - r.width / 2, py = cy - r.top - r.height / 2;
      to = Math.max(1, Math.min(8, to)); x = px - (px - x) * to / s; y = py - (py - y) * to / s; s = to; set(soft);
    }
    function two() { var p = Array.from(on.values()); return { d: Math.hypot(p[0].x - p[1].x, p[0].y - p[1].y), x: (p[0].x + p[1].x) / 2, y: (p[0].y + p[1].y) / 2 }; }
    box.addEventListener('pointerdown', function (e) {
      on.set(e.pointerId, { x: e.clientX, y: e.clientY }); try { box.setPointerCapture(e.pointerId); } catch (_) {}
      if (on.size === 1) moved = 0; if (on.size === 2) { far = two(); moved = 99; }
    });
    box.addEventListener('pointermove', function (e) {
      var p = on.get(e.pointerId); if (!p) return;
      var dx = e.clientX - p.x, dy = e.clientY - p.y; on.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (on.size === 1) { moved += Math.abs(dx) + Math.abs(dy); x += dx; y += dy; set(); }
      else if (on.size === 2) { var n = two(); x += n.x - far.x; y += n.y - far.y; zoom(s * n.d / (far.d || 1), n.x, n.y); far = n; }
    });
    function up(e) {
      if (!on.delete(e.pointerId) || on.size) { if (on.size === 2) far = two(); return; }
      if (e.type !== 'pointerup' || moved > 12) return;
      var now = Date.now(); if (now - tap < 320) { zoom(s > 1.2 ? 1 : 2.5, e.clientX, e.clientY, true); tap = 0; } else tap = now;
    }
    box.addEventListener('pointerup', up); box.addEventListener('pointercancel', up);
    box.addEventListener('wheel', function (e) { e.preventDefault(); zoom(s * Math.exp(-e.deltaY / 400), e.clientX, e.clientY); }, { passive: false });
  }

  // The shown picture as PNG on the colour of the page, sharp enough to be read in other apps.
  async function png() {
    var img = Array.from(document.querySelectorAll('.gaze-pan img')).find(function (i) { return i.offsetWidth; });
    if (!img || !img.naturalWidth) return '';
    try {
      var k = Math.min(4, 2400 / Math.max(img.naturalWidth, img.naturalHeight)), gap = 24;
      var c = document.createElement('canvas'), w = img.naturalWidth * k, h = img.naturalHeight * k;
      c.width = Math.round(w + gap * 2); c.height = Math.round(h + gap * 2);
      var g = c.getContext('2d'); g.fillStyle = getComputedStyle(root).getPropertyValue('--bg').trim() || '#fff';
      g.fillRect(0, 0, c.width, c.height); g.drawImage(img, gap, gap, w, h);
      return c.toDataURL('image/png');
    } catch (e) { return ''; }
  }
  window.aureoRich = { stage: stage, png: png, shot: function (id) { var f = document.getElementById(id); return (f && f.aureoShot) || ''; } };
})();
