// Shows a terminal in a box. The app owns the program; this draws it and passes on the typing.
(function () {
  if (window.aureoTerm) return;
  var touch = matchMedia('(pointer: coarse)').matches, open = null;
  var DARK = { black: '#3b4252', red: '#ff7b72', green: '#5fd38a', yellow: '#e8b84a', blue: '#6cb0ff', magenta: '#cf9bff', cyan: '#5ed0d6', white: '#d6dbe4',
    brightBlack: '#7d8590', brightRed: '#ffa198', brightGreen: '#83e5a6', brightYellow: '#f5d06f', brightBlue: '#9ccbff', brightMagenta: '#e0bdff', brightCyan: '#8fe6ea', brightWhite: '#ffffff' };
  var LIGHT = { black: '#24292f', red: '#c22a30', green: '#14743a', yellow: '#8a5a00', blue: '#0a5ac2', magenta: '#7a3fc4', cyan: '#0f6f7d', white: '#5f6872',
    brightBlack: '#6e7781', brightRed: '#a1121a', brightGreen: '#0d5c2c', brightYellow: '#6b4500', brightBlue: '#0845a0', brightMagenta: '#5f2ba3', brightCyan: '#0a5763', brightWhite: '#24292f' };
  function look() {
    var css = getComputedStyle(document.documentElement), v = function (n) { return css.getPropertyValue(n).trim(); };
    var t = document.documentElement.dataset.theme;
    var dark = t === 'dark' || (t !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches);
    var c = {}, from = dark ? DARK : LIGHT; for (var k in from) c[k] = from[k];
    c.background = v('--bg'); c.foreground = v('--fg'); c.cursor = v('--accent'); c.cursorAccent = v('--bg');
    c.selectionBackground = dark ? 'rgba(108,176,255,.34)' : 'rgba(10,90,194,.24)';
    return c;
  }
  function bytes(b64) { var s = atob(b64), n = s.length, a = new Uint8Array(n); for (var i = 0; i < n; i++) a[i] = s.charCodeAt(i); return a; }

  // Fingers: one scrolls, a long press selects, two change the size of the letters.
  var LEAST = 8, MOST = 26;
  function hands(me, box, term, tell, measure) {
    var sel = null, mode = '', timer = 0, x0 = 0, y0 = 0, x = 0, y = 0, first = null, base = 0, from = 0, roll = 0, v = 0, last = 0, rest = 0, fling = 0, taken = false;
    var ends = ['a', 'b'].map(function (n) { var g = document.createElement('i'); g.className = 'term-grip ' + n; g.hidden = true; g.dataset.end = n; box.appendChild(g); return g; });
    var bub = document.createElement('div'); bub.className = 'term-bub'; bub.hidden = true; bub.setAttribute('role', 'toolbar'); box.appendChild(bub);
    var part = function (q) { return term.element.querySelector(q); };
    var clamp = function (n, a, b) { return Math.max(a, Math.min(b, n)); };
    function grid() { var r = part('.xterm-screen').getBoundingClientRect(); return { l: r.left, t: r.top, w: r.width / term.cols, h: r.height / term.rows }; }
    // A place in the text is one number: line times columns plus column.
    function at(px, py) { var g = grid(); return (clamp(Math.floor((py - g.t) / g.h), 0, term.rows - 1) + term.buffer.active.viewportY) * term.cols + clamp(Math.floor((px - g.l) / g.w), 0, term.cols - 1); }
    function letter(i) { var l = i < 0 ? null : term.buffer.active.getLine(Math.floor(i / term.cols)), c = l && l.getCell(i % term.cols); return c ? (c.getWidth() ? c.getChars() : 'x') : ''; }
    function joins(i) { return i % term.cols || (term.buffer.active.getLine(i / term.cols) || {}).isWrapped; }
    function word(i) {
      var fits = function (n) { return /[^\s"'`()\[\]{}<>|,;]/.test(letter(n)); };
      if (!fits(i)) return null;
      var a = i, b = i;
      while (joins(a) && fits(a - 1)) a--;
      while (joins(b + 1) && fits(b + 1)) b++;
      return { a: a, b: b };
    }
    function button(label, on) { var b = document.createElement('button'); b.textContent = label; b.addEventListener('click', function (e) { e.stopPropagation(); on(); }); bub.appendChild(b); }
    function show(px, py) {
      var g = grid(), r = box.getBoundingClientRect(), top = term.buffer.active.viewportY;
      ends.forEach(function (e, n) {
        if (!sel) { e.hidden = true; return; }
        var i = n ? sel.b : sel.a, line = Math.floor(i / term.cols) - top;
        e.hidden = line < 0 || line >= term.rows;
        var gx = g.l - r.left + (i % term.cols + n) * g.w;
        e.style.transform = 'translate(' + (n ? Math.min(gx, r.width - 22) : Math.max(gx, 22)) + 'px,' + (g.t - r.top + (line + 1) * g.h) + 'px)';
      });
      bub.textContent = '';
      if (sel) button('Copy', function () { me.copy(); tell(['copied', '']); drop(); });
      button('Paste', function () { drop(); window.aureoTerm.paste().then(function (ok) { if (!ok) tell(['say', 'Nothing to paste']); }); });
      button('All', function () { sel = { a: 0, b: end() }; mark(); show(); });
      bub.hidden = false;
      var a = sel ? (Math.floor(sel.a / term.cols) - top) * g.h + g.t - r.top : py - r.top, b = sel ? (Math.floor(sel.b / term.cols) - top + 1) * g.h + g.t - r.top : a;
      var mid = sel ? (Math.floor(sel.a / term.cols) === Math.floor(sel.b / term.cols) ? ((sel.a + sel.b + 1) / 2 % term.cols) * g.w : r.width / 2) : px - r.left;
      var h = bub.offsetHeight, w = bub.offsetWidth, up = a - h - 10;
      bub.style.transform = 'translate(' + clamp(mid - w / 2, 4, r.width - w - 4) + 'px,' + (up >= 2 ? up : clamp(b + 26, 2, r.height - h - 4)) + 'px)';
    }
    function end() { var b = term.buffer.active, n = b.length - 1; while (n > 0 && !(b.getLine(n) || { translateToString: function () { return ''; } }).translateToString(true)) n--; return (n + 1) * term.cols - 1; }
    function mark() { term.select(sel.a % term.cols, Math.floor(sel.a / term.cols), sel.b - sel.a + 1); }
    function drop() { sel = null; term.clearSelection(); bub.hidden = true; ends.forEach(function (e) { e.hidden = true; }); }
    function pull() {
      if (!sel) return;
      var i = at(x, mode === 'word' ? y : y - 28);
      if (mode === 'word') sel = first ? { a: Math.min(first.a, i), b: Math.max(first.b, i) } : { a: i, b: i };
      else { sel[mode] = i; if (sel.a > sel.b) { sel = { a: sel.b, b: sel.a }; mode = mode === 'a' ? 'b' : 'a'; } }
      mark(); show(); bub.hidden = true;
      var r = box.getBoundingClientRect(), way = y < r.top + 26 ? -1 : y > r.bottom - 10 ? 1 : 0;
      if (way && !roll) roll = setInterval(function () { term.scrollLines(way); pull(); }, 70);
      if (!way && roll) { clearInterval(roll); roll = 0; }
    }
    function scroll(dy) {
      if (term.buffer.active.type === 'normal' && term.modes.mouseTrackingMode === 'none') { part('.xterm-viewport').scrollTop += dy; return; }
      // Full-screen programs scroll by themselves; they are told line by line.
      var h = grid().h; rest += dy;
      while (Math.abs(rest) >= h) { var s = rest > 0 ? h : -h; rest -= s; term.element.dispatchEvent(new WheelEvent('wheel', { deltaY: s, clientX: x, clientY: y, bubbles: true, cancelable: true })); }
    }
    function gap(t) { return Math.hypot(t[0].clientX - t[1].clientX, t[0].clientY - t[1].clientY); }
    function grow(n) { n = clamp(Math.round(n), LEAST, MOST); if (n !== term.options.fontSize) { me.size(n); if (sel) show(); return true; } }
    var own = function (e) { return e.target.closest && e.target.closest('.term-bub'); };
    var on = function (what, f) { box.addEventListener(what, f, { capture: true, passive: false }); };
    // The row under a finger is drawn anew when something is selected, and a finger keeps
    // reporting to the piece it first touched, so that piece is listened to itself.
    var go = { capture: true, passive: false };
    function follow(t) {
      if (t.aureoOn) return; t.aureoOn = true;
      var stop = function (e) { over(e); if (e.touches.length) return; t.aureoOn = false; t.removeEventListener('touchmove', move, go); t.removeEventListener('touchend', stop, go); t.removeEventListener('touchcancel', stop, go); };
      t.addEventListener('touchmove', move, go); t.addEventListener('touchend', stop, go); t.addEventListener('touchcancel', stop, go);
    }
    on('touchstart', function (e) {
      if (own(e)) return;
      follow(e.target);
      e.stopPropagation(); clearTimeout(timer); cancelAnimationFrame(fling);
      taken = Math.abs(v) > .3; v = 0;
      if (e.touches.length === 2) { mode = 'pinch'; base = term.options.fontSize; from = gap(e.touches); e.preventDefault(); return; }
      x = x0 = e.touches[0].clientX; y = y0 = e.touches[0].clientY; last = e.timeStamp;
      var g = e.target.closest('.term-grip');
      if (g) { mode = g.dataset.end; e.preventDefault(); return; }
      mode = '';
      timer = setTimeout(function () {
        mode = 'word'; first = word(at(x, y)); sel = first; if (navigator.vibrate) navigator.vibrate(12);
        if (sel) { mark(); show(); } else { term.clearSelection(); show(x, y); }
      }, 420);
    });
    function move(e) {
      e.stopPropagation(); e.preventDefault();
      if (mode === 'pinch') { if (e.touches.length === 2) grow(base * gap(e.touches) / from); return; }
      var t = e.touches[0], dy = y - t.clientY, dt = Math.max(1, e.timeStamp - last);
      if (!mode) { if (Math.hypot(t.clientX - x0, t.clientY - y0) < 8) return; clearTimeout(timer); mode = 'scroll'; if (!sel) bub.hidden = true; }
      x = t.clientX; y = t.clientY; last = e.timeStamp;
      if (mode === 'scroll') { v = v * .4 + dy / dt * .6; scroll(dy); if (sel) show(); } else if (mode !== 'done' && sel) pull();
    }
    function over(e) {
      e.stopPropagation(); clearTimeout(timer); clearInterval(roll); roll = 0;
      if (mode === 'pinch') { e.preventDefault(); if (!e.touches.length) mode = ''; else mode = 'done'; tell(['letters', String(term.options.fontSize)]); return; }
      if (mode === 'scroll') {
        if (e.timeStamp - last > 60) v = 0;
        var t0 = performance.now(), step = function (t) { var d = Math.min(40, t - t0); t0 = t; v *= Math.pow(.9965, d); if (Math.abs(v) < .03) return; scroll(v * d); if (sel) show(); fling = requestAnimationFrame(step); };
        fling = requestAnimationFrame(step);
      } else if (mode) { e.preventDefault(); if (sel) show(); }
      else if (sel || !bub.hidden || taken) { e.preventDefault(); if (!taken) drop(); }
      mode = '';
    }
    on('contextmenu', function (e) { e.preventDefault(); e.stopPropagation(); if (touch) return; var p = term.getSelectionPosition(); sel = p ? { a: p.start.y * term.cols + p.start.x, b: p.end.y * term.cols + p.end.x - 1 } : null; show(e.clientX, e.clientY); ends.forEach(function (g) { g.hidden = true; }); });
    on('wheel', function (e) { if (!e.ctrlKey) return; e.preventDefault(); e.stopPropagation(); if (grow(term.options.fontSize + (e.deltaY < 0 ? 1 : -1))) tell(['letters', String(term.options.fontSize)]); });
    box.addEventListener('mousedown', function (e) { if (!own(e) && !bub.hidden && e.button === 0) { sel = null; bub.hidden = true; } });
    box.addEventListener('click', function (e) { if (!own(e)) term.focus(); });
    var kept = 0, wide = term.cols;
    term.onSelectionChange(function () { if (sel && !kept && !term.hasSelection()) drop(); });
    // More or fewer lines, as when the keyboard moves, leave the chosen words where they are.
    term.onResize(function (n) {
      var same = n.cols === wide; wide = n.cols;
      if (!sel) return;
      if (!same) return drop();
      cancelAnimationFrame(kept); kept = requestAnimationFrame(function () { kept = 0; if (sel) { mark(); show(); } });
    });
    bub.addEventListener('mousedown', function (e) { e.preventDefault(); });
    this.grow = grow; this.drop = drop;
    this.close = function () { clearTimeout(timer); clearInterval(roll); cancelAnimationFrame(fling); };
  }

  var typing = 0;
  function T(box, tell, size) {
    var me = this, held = { ctrl: false, alt: false }, mute = false;
    var term = this.term = new Terminal({
      fontFamily: getComputedStyle(document.documentElement).getPropertyValue('--mono'), fontSize: size, lineHeight: 1.18,
      theme: look(), cursorBlink: true, scrollback: 8000, allowProposedApi: true, macOptionIsMeta: true, minimumContrastRatio: 4.5, drawBoldTextInBrightColors: false });
    var fit = new FitAddon.FitAddon();
    term.loadAddon(fit);
    term.loadAddon(new WebLinksAddon.WebLinksAddon(function (e, url) { tell(['link', url]); }));
    term.open(box);
    var area = term.textarea;
    ['autocapitalize', 'autocorrect', 'autocomplete'].forEach(function (a) { area.setAttribute(a, 'off'); });
    area.setAttribute('spellcheck', 'false'); area.setAttribute('enterkeyhint', 'previous'); area.setAttribute('aria-label', 'Terminal');
    function mods(on) { held = on; tell(['held', (on.ctrl ? 'c' : '') + (on.alt ? 'a' : '')]); }
    // A key held on the key row counts for the next letter typed on the keyboard.
    term.onData(function (d) {
      if (mute) return;
      if (d.length === 1 && held.ctrl) { var c = d.toLowerCase().charCodeAt(0); if (c >= 64 && c < 128) d = String.fromCharCode(c & 31); else if (d === ' ') d = '\x00'; }
      if (held.alt) d = '\x1b' + d;
      if (held.ctrl || held.alt) mods({ ctrl: false, alt: false });
      tell(['in', d]);
    });
    term.attachCustomKeyEventHandler(function (e) {
      if (e.type !== 'keydown') return true;
      if (e.ctrlKey && !e.altKey && '=+-0'.indexOf(e.key) >= 0) { e.preventDefault(); hand.grow(e.key === '0' ? 13 : term.options.fontSize + (e.key === '-' ? -1 : 1)); tell(['letters', String(term.options.fontSize)]); return false; }
      // Copy and paste as people know them; plain Ctrl+C still stops a program.
      if (e.ctrlKey && !e.altKey && (e.key === 'c' || e.key === 'C') && term.hasSelection()) { me.copy(); term.clearSelection(); return false; }
      if (e.ctrlKey && !e.altKey && (e.key === 'v' || e.key === 'V')) return false;
      return true;
    });
    var told = '';
    function measure() {
      if (!box.isConnected || !box.offsetWidth || !box.offsetHeight) return;
      var end = term.buffer.active.viewportY >= term.buffer.active.baseY;
      fit.fit();
      if (end) term.scrollToBottom();
      var now = term.cols + 'x' + term.rows;
      if (now !== told) { told = now; tell(['size', now]); }
    }
    var wait = 0;
    var seen = new ResizeObserver(function () { clearTimeout(wait); wait = setTimeout(measure, 40); }); seen.observe(box);
    var theme = new MutationObserver(function () { setTimeout(function () { term.options.theme = look(); }, 30); });
    theme.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'style'] });
    // Programs may ask to open a page, which a person confirms, and put text on the clipboard.
    term.parser.registerOscHandler(777, function (d) { var m = /^open;(https?:\/\/\S+)$/.exec(d); if (m && !mute) tell(['ask', m[1]]); return true; });
    term.parser.registerOscHandler(52, function (d) { var b = d.split(';')[1]; if (b && b !== '?' && !mute) { try { navigator.clipboard.writeText(new TextDecoder().decode(bytes(b))); } catch (e) { } } return true; });
    var hand = new hands(me, box, term, tell, measure);
    // Output drawn before is drawn again when the page is opened; its questions have been answered.
    this.write = function (b64, again) { return new Promise(function (r) { mute = again; term.write(bytes(b64), function () { mute = false; r(); }); }); };
    this.key = function (name) {
      if (name === 'ctrl' || name === 'alt') { var on = { ctrl: held.ctrl, alt: held.alt }; on[name] = !on[name]; mods(on); if (on[name]) term.focus(); return; }
      var app = term.modes.applicationCursorKeysMode, a = { up: 'A', down: 'B', right: 'C', left: 'D', home: 'H', end: 'F' }[name];
      if (a) term.input(held.ctrl ? '\x1b[1;5' + a : (app ? '\x1bO' : '\x1b[') + a);
      else if (name === 'pgup') term.scrollPages(-1); else if (name === 'pgdn') term.scrollPages(1);
      else term.input({ esc: '\x1b', tab: '\t', enter: '\r', stop: '\x03' }[name] || name);
      if (held.ctrl || held.alt) mods({ ctrl: false, alt: false });
    };
    this.copy = function () { var t = term.getSelection(); if (t) navigator.clipboard.writeText(t); return !!t; };
    this.text = function () {
      var b = term.buffer.active, out = [];
      for (var i = 0; i < b.length; i++) { var l = b.getLine(i); if (!l) continue; var s = l.translateToString(true); if (l.isWrapped && out.length) out[out.length - 1] += s; else out.push(s); }
      return out.join('\n').trimEnd();
    };
    this.size = function (n) { term.options.fontSize = n; measure(); };
    this.focus = function () { term.focus(); };
    this.close = function () { hand.close(); seen.disconnect(); theme.disconnect(); clearTimeout(wait); if (open === me) open = null; term.dispose(); };
    document.fonts.ready.then(measure); measure();
    // The cursor shows from the start, not only after the first touch.
    try { term._core._showCursor(); } catch (e) { }
    if (!touch || Date.now() - typing < 2000) term.focus();
  }
  window.aureoTerm = {
    open: function (box, tell, size) { if (open) open.close(); box.textContent = ''; open = new T(box, tell, size); return open; },
    now: function () { return open; },
    key: function (k) { if (open) open.key(k); },
    paste: async function () { try { var t = await navigator.clipboard.readText(); if (open && t) open.term.paste(t); } catch (e) { return false; } return true; }
  };
  // An arrow held down repeats.
  var held = 0;
  document.addEventListener('pointerdown', function (e) {
    var k = e.target.closest && e.target.closest('[data-hold]'); if (!k) return;
    var go = function (wait) { held = setTimeout(function () { if (!k.isConnected) return; window.aureoTerm.key(k.dataset.hold); go(55); }, wait); };
    clearTimeout(held); go(420);
  }, true);
  ['pointerup', 'pointercancel', 'pointerleave'].forEach(function (n) { document.addEventListener(n, function () { clearTimeout(held); }, true); });
  // A new or other session keeps the keyboard that was open.
  document.addEventListener('pointerdown', function () { typing = open && document.activeElement === open.term.textarea ? Date.now() : 0; }, true);
  // Keys of the row must not take the keyboard away from the terminal.
  document.addEventListener('mousedown', function (e) { if (e.target.closest && e.target.closest('.term-keys')) e.preventDefault(); }, true);
})();
