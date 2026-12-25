(function () {
  'use strict';
  // Without it a phone shows the page as wide as a desktop.
  if (!document.querySelector('meta[name=viewport]')) { var view = document.createElement('meta'); view.name = 'viewport'; view.content = 'width=device-width,initial-scale=1'; document.head.appendChild(view); }
  var ICONS = /*ICONS*/{}, NAMES = { cart: 'shopping-cart', bag: 'shopping-bag', basket: 'shopping-basket', close: 'x', delete: 'trash-2', trash: 'trash-2', bin: 'trash-2', edit: 'pencil', add: 'plus', email: 'mail', location: 'map-pin', pin: 'map-pin', dashboard: 'layout-dashboard', chart: 'chart-line', graph: 'chart-line', analytics: 'chart-bar', help: 'circle-help', warning: 'triangle-alert', error: 'circle-alert', success: 'circle-check', user2: 'user', profile: 'circle-user', team: 'users', gear: 'settings', refresh: 'refresh-cw', share: 'share-2', time: 'clock', date: 'calendar', chat: 'message-circle', message: 'message-square', menu2: 'menu', arrow: 'arrow-right', coffee2: 'coffee', bread: 'croissant', food: 'utensils', restaurant: 'utensils', rupee: 'indian-rupee', money: 'banknote', card: 'credit-card', secure: 'shield-check', fast: 'zap', bolt: 'zap', lightning: 'zap', world: 'globe', picture: 'image', photo: 'image', idea: 'lightbulb', like: 'thumbs-up', shop: 'store', shipping: 'truck', delivery: 'truck', github: 'git-branch', instagram: 'camera', facebook: 'users', youtube: 'play', linkedin: 'briefcase' };
  var doc = document, root = doc.documentElement, kit = window.kit = {};
  function svg(name) {
    var n = ICONS[name] ? name : NAMES[name], body = ICONS[n];
    return body ? '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + body + '</svg>' : '';
  }
  kit.icon = svg;
  function icons(where) {
    (where || doc).querySelectorAll('i[data-icon]').forEach(function (i) {
      var n = i.dataset.icon; if (i.dataset.done === n) return;
      i.innerHTML = svg(n); i.dataset.done = n; i.setAttribute('aria-hidden', 'true');
      if (!i.innerHTML) console.error('The kit has no icon "' + n + '"; choose another name from its list');
    });
  }
  /* theme: the look's first theme, then the device, then the person's choice */
  var KEY = 'theme';
  function read(k) { try { return localStorage.getItem(k); } catch (e) { return null; } }
  function write(k, v) { try { localStorage.setItem(k, v); } catch (e) { } }
  function first() { return getComputedStyle(root).getPropertyValue('--first').trim(); }
  kit.theme = function (to) {
    var now = root.dataset.theme || (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
    if (to) { root.dataset.theme = to; write(KEY, to); now = to; paint(); }
    return now;
  };
  function paint() { doc.querySelectorAll('[data-theme-button]').forEach(function (b) { var dark = kit.theme() === 'dark'; b.innerHTML = svg(dark ? 'sun' : 'moon'); b.setAttribute('aria-label', dark ? 'Light theme' : 'Dark theme'); }); }
  var kept = read(KEY); if (kept === 'light' || kept === 'dark') root.dataset.theme = kept;
  /* values that stay: var cart = kit.store('cart', []); cart.get(); cart.set(v); cart.on(fn) */
  kit.store = function (key, start) {
    var v = start, fns = [], raw = read(key); if (raw !== null) try { v = JSON.parse(raw); } catch (e) { }
    return { get: function () { return v; }, set: function (n) { v = typeof n === 'function' ? n(v) : n; write(key, JSON.stringify(v)); fns.forEach(function (f) { f(v); }); return v; }, on: function (f) { fns.push(f); f(v); } };
  };
  kit.esc = function (s) { return String(s == null ? '' : s).replace(/[&<>"']/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]; }); };
  /* kit.toast('Saved'); kit.toast('Deleted', function () { putBack(); }) has a button Undo */
  kit.toast = function (words, undo) {
    var back = undo && (undo.undo || undo), box = doc.querySelector('.kit-toasts'); if (!box) { box = doc.createElement('div'); box.className = 'kit-toasts'; box.setAttribute('role', 'status'); (doc.querySelector('.app') || doc.body).appendChild(box); }
    while (box.children.length > 2) box.firstChild.remove();
    var t = doc.createElement('div'), s = doc.createElement('span'); s.textContent = words; t.appendChild(s);
    if (typeof back === 'function') { var b = doc.createElement('button'); b.type = 'button'; b.textContent = undo.label || 'Undo'; b.addEventListener('click', function () { t.remove(); back(); }); t.appendChild(b); }
    box.appendChild(t); setTimeout(function () { t.remove(); }, typeof back === 'function' ? 7000 : 3200);
  };
  /* art: a calm drawing in the look's colours where there is no photo; each one differs */
  var made = 0;
  function art(el, n) {
    var C = ['var(--accent)', 'var(--second)', 'color-mix(in oklab,var(--accent) 34%,var(--raised))', 'color-mix(in oklab,var(--second) 46%,var(--raised))', 'var(--ink)', 'color-mix(in oklab,var(--accent) 16%,var(--raised))'], seed = n * 7919 + 17, r = function (k) { seed = (seed * 48271) % 2147483647; return seed % k; };
    var wide = el.clientWidth > el.clientHeight * 1.7, cols = wide ? 8 : 4, rows = wide ? 4 : el.clientHeight > el.clientWidth * 1.1 ? 5 : 3, out = '', last = -1;
    for (var y = 0; y < rows; y++) for (var x = 0; x < cols; x++) {
      var back = [5, 2, 5, 3, 0, 5][r(6)], fore = [0, 1, 4, 0, 1, 3][r(6)], k = r(7); if (fore === back) fore = back === 0 ? 1 : 0; if (k === last) k = (k + 2) % 7; last = k;
      var X = x * 100, Y = y * 100, turn = 'transform="rotate(' + r(4) * 90 + ' ' + (X + 50) + ' ' + (Y + 50) + ')"', P = 'fill="' + C[fore] + '" ';
      out += '<rect x="' + X + '" y="' + Y + '" width="100.6" height="100.6" fill="' + C[back] + '"/>' + (k === 0 ? '<path ' + P + turn + ' d="M' + X + ' ' + Y + 'h100a100 100 0 0 1-100 100z"/>' : k === 1 ? '<path ' + P + turn + ' d="M' + X + ' ' + (Y + 50) + 'a50 50 0 0 1 100 0z"/><path ' + P + turn + ' d="M' + X + ' ' + (Y + 100) + 'a50 50 0 0 1 100 0z"/>' : k === 2 ? '<circle ' + P + 'cx="' + (X + 50) + '" cy="' + (Y + 50) + '" r="' + (r(2) ? 34 : 50) + '"/>' : k === 3 ? '<path ' + P + turn + ' d="M' + X + ' ' + Y + 'a100 100 0 0 1 100 100a100 100 0 0 1-100-100z"/>' : k === 4 ? '<path ' + P + turn + ' d="M' + X + ' ' + Y + 'h100a50 50 0 0 1-100 0z"/>' : k === 5 ? '<path ' + P + turn + ' d="M' + X + ' ' + (Y + 100) + 'v-50a50 50 0 0 1 100 0v50z"/>' : '');
    }
    el.innerHTML = '<svg viewBox="0 0 ' + cols * 100 + ' ' + rows * 100 + '" preserveAspectRatio="xMidYMid slice" aria-hidden="true">' + out + '</svg>';
  }
  function arts() { doc.querySelectorAll('.art').forEach(function (el) { if (!el.firstElementChild) art(el, ++made); }); }
  /* a picture that is missing becomes art, so a page never shows a broken image */
  function missing(img) { if (img.dataset.gone) return; img.dataset.gone = 1; var src = img.getAttribute('src') || ''; if (!/(^|\/)photos\//.test(src)) console.error('Picture not found: ' + src); var d = doc.createElement('div'); d.className = 'art ' + img.className; d.setAttribute('role', 'img'); d.setAttribute('aria-label', img.alt || ''); if (!img.closest('.pic,.hero.cover,.gallery')) d.style.aspectRatio = '4/3'; img.replaceWith(d); arts(); }
  doc.addEventListener('error', function (e) { if (e.target.tagName === 'IMG') missing(e.target); }, true);
  /* charts: kit.chart(element, {type:'bar'|'line'|'donut', labels:[], values:[], before:'$', unit:'', plan:[]}); plan is a dashed line */
  kit.chart = function (el, o) {
    if (typeof el === 'string') el = doc.querySelector(el); if (!el) return;
    var v = o.values.map(Number), W = Math.max(280, el.clientWidth || 560), H = o.height || (o.type === 'donut' ? 200 : 240), out = '', say = function (n) { return (n < 0 ? '\u2212' : '') + (o.before || '') + Math.abs(Number(n)).toLocaleString() + (o.unit || ''); };
    var hues = ['var(--accent)', 'var(--second)', 'color-mix(in oklab,var(--accent) 50%,var(--second))', 'color-mix(in oklab,var(--accent) 45%,var(--surface))', 'color-mix(in oklab,var(--second) 45%,var(--surface))', 'var(--muted)'];
    if (o.type === 'donut') {
      var sum = v.reduce(function (a, b) { return a + b; }, 0) || 1, at = 0, C = 2 * Math.PI * 70;
      out = '<g transform="translate(100 100) rotate(-90)">' + v.map(function (n, i) { var part = n / sum * C, s = '<circle r="70" fill="none" stroke="' + hues[i % 6] + '" stroke-width="24" stroke-dasharray="' + Math.max(0, part - 2) + ' ' + (C - part + 2) + '" stroke-dashoffset="' + -at + '"><title>' + kit.esc(o.labels[i]) + ': ' + say(n) + '</title></circle>'; at += part; return s; }).join('') + '</g><text x="100" y="106" text-anchor="middle" style="font-size:22px;font-weight:650;fill:var(--text)">' + kit.esc(o.middle || say(sum)) + '</text>';
      el.innerHTML = '<div style="display:flex;flex-wrap:wrap;gap:20px;align-items:center"><svg viewBox="0 0 200 200" style="width:170px;flex:none">' + out + '</svg><ul style="display:grid;gap:8px;flex:1;min-width:130px">' + v.map(function (n, i) { return '<li style="display:flex;gap:10px;align-items:center"><span style="width:10px;height:10px;border-radius:3px;background:' + hues[i % 6] + '"></span><span style="flex:1">' + kit.esc(o.labels[i]) + '</span><b class="num">' + say(n) + '</b></li>'; }).join('') + '</ul></div>';
    } else {
      var plan = (o.plan || []).map(Number), every = v.concat(plan), nice = function (x) { if (x <= 0) return 0; var p = Math.pow(10, Math.floor(Math.log10(x))); return [1, 1.5, 2, 3, 4, 5, 6, 8, 10].find(function (k) { return k * p >= x * .999; }) * p; };
      var max = nice(Math.max.apply(null, every.concat(0))), low = -nice(-Math.min.apply(null, every.concat(0))); if (max === low) max = 1;
      var marks = low < 0 ? [low, 0, max] : [0, max / 2, max], L = 12 + 7.2 * Math.max.apply(null, marks.map(function (m) { return say(m).length; })), B = 28, T = 12, w = W - L, h = H - B - T, n = v.length;
      var y = function (x) { return T + h - (x - low) / (max - low) * h; }, word = 18 + 6.6 * Math.max.apply(null, o.labels.map(function (l) { return String(l).length; }).concat(1)), each = Math.ceil(n / Math.max(1, Math.floor(w / word))), line = o.type === 'line', s = w / Math.max(1, n);
      var px = function (i) { return line ? L + 8 + i * (w - 16) / Math.max(1, n - 1) : L + s * i + s / 2; }, way = function (list) { return list.map(function (q, i) { return (i ? 'L' : 'M') + px(i).toFixed(1) + ' ' + y(q).toFixed(1); }).join(''); };
      marks.forEach(function (m) { out += '<line x1="' + L + '" x2="' + W + '" y1="' + y(m) + '" y2="' + y(m) + '" stroke="var(--line)"' + (m === 0 && low < 0 ? ' stroke-width="2"' : '') + '/><text x="' + (L - 10) + '" y="' + (y(m) + 4) + '" text-anchor="end">' + say(m) + '</text>'; });
      if (line) {
        if (n > 1) out += '<path d="' + way(v) + 'L' + px(n - 1) + ' ' + y(0) + 'L' + px(0) + ' ' + y(0) + 'Z" fill="var(--accent)" opacity=".09"/>';
        out += '<path d="' + way(v) + '" fill="none" stroke="var(--accent)" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>';
        if (n) out += '<circle cx="' + px(n - 1) + '" cy="' + y(v[n - 1]) + '" r="5.5" fill="var(--accent)" stroke="var(--raised)" stroke-width="2.5"/>';
      } else {
        var b = Math.min(46, s * .64), big = v.indexOf(Math.max.apply(null, v));
        v.forEach(function (q, i) { var t = Math.min(y(q), y(0)), tall = Math.abs(y(q) - y(0)), r = Math.min(5, b / 2, tall), x = px(i) - b / 2; out += '<path d="M' + x + ' ' + (t + tall) + 'V' + (t + r) + 'Q' + x + ' ' + t + ' ' + (x + r) + ' ' + t + 'H' + (x + b - r) + 'Q' + (x + b) + ' ' + t + ' ' + (x + b) + ' ' + (t + r) + 'V' + (t + tall) + 'Z" fill="var(--accent)" opacity="' + (i === big ? 1 : .5) + '"/>'; });
      }
      if (plan.length > 1) out += '<path d="' + way(plan) + '" fill="none" stroke="var(--text)" stroke-width="1.6" stroke-dasharray="3 5" stroke-linecap="round" opacity=".7"/>';
      v.forEach(function (q, i) { if ((n - 1 - i) % each) return; var end = line && i === n - 1 && n > 1, begin = line && !i; out += '<text x="' + (end ? W : begin ? L : px(i)) + '" y="' + (H - 5) + '" text-anchor="' + (end ? 'end' : begin ? 'start' : 'middle') + '">' + kit.esc(o.labels[i]) + '</text>'; });
      out += '<g class="kit-at" style="display:none"><line y1="' + T + '" y2="' + (T + h) + '" stroke="var(--text)" opacity=".35"/><circle r="5" fill="var(--accent)" stroke="var(--raised)" stroke-width="2"/></g>';
      el.innerHTML = '<svg viewBox="0 0 ' + W + ' ' + H + '" role="img" aria-label="' + kit.esc((o.title || 'Chart') + ': ' + v.map(function (q, i) { return o.labels[i] + ' ' + say(q); }).join(', ')) + '">' + out + '</svg><div class="kit-tip" hidden></div>';
      /* the exact values under the pointer or finger */
      var tip = el.querySelector('.kit-tip'), at2 = el.querySelector('.kit-at');
      el.onpointermove = el.onpointerdown = function (e) {
        if (!n) return; var box = el.getBoundingClientRect(), k = W / box.width, X = (e.clientX - box.left) * k, i = line ? Math.round((X - L - 8) / ((w - 16) / Math.max(1, n - 1))) : Math.floor((X - L) / s); i = Math.max(0, Math.min(n - 1, i));
        at2.style.display = ''; at2.firstChild.setAttribute('x1', px(i)); at2.firstChild.setAttribute('x2', px(i)); at2.lastChild.setAttribute('cx', px(i)); at2.lastChild.setAttribute('cy', y(v[i]));
        tip.hidden = false; tip.innerHTML = kit.esc(o.labels[i]) + '<b>' + kit.esc(say(v[i])) + '</b>' + (plan[i] !== undefined ? kit.esc(o.planName || 'Plan') + ' ' + kit.esc(say(plan[i])) : '');
        tip.style.left = Math.max(0, Math.min(box.width - tip.offsetWidth, px(i) / k + (px(i) / k > box.width / 2 ? -tip.offsetWidth - 12 : 12))) + 'px';
      };
      el.onpointerleave = function () { tip.hidden = true; at2.style.display = 'none'; };
    }
    el.classList.add('chart'); if (!el.dataset.sized && window.ResizeObserver) { el.dataset.sized = 1; var last = el.clientWidth; new ResizeObserver(function () { if (Math.abs(el.clientWidth - last) > 8) { last = el.clientWidth; kit.chart(el, el.kitChart); } }).observe(el); } el.kitChart = o;
  };
  function button(cls, name, does) { var b = doc.createElement('button'); b.type = 'button'; b.className = 'kit-btn ' + cls; b.innerHTML = svg(name); b.addEventListener('click', does); return b; }
  /* the script alone, on a page with a design of its own: only what its own parts need */
  function alone() {
    if (getComputedStyle(root).getPropertyValue('--h-case').trim()) return false;
    var s = doc.createElement('style'), soft = 'color-mix(in srgb,currentColor '; s.textContent = ':where(i[data-icon]){display:inline-grid;place-items:center;flex:none;width:1.3em;height:1.3em;vertical-align:-.28em}:where(i[data-icon] svg){width:100%;height:100%}' +
      ':where(.art){display:block;overflow:hidden}:where(.art svg){display:block;width:100%;height:100%}:where(.art,.chart,.kit-toasts){--raised:Canvas;--text:currentColor;--bg:Canvas;--ink:#1c1c1c;--muted:' + soft + '64%,transparent);--line:' + soft + '16%,transparent);--surface:' + soft + '8%,transparent)}:where(html){--accent:#2f5d50;--second:#c98a3c}' +
      ':where(.chart){position:relative;width:100%}:where(.chart svg){display:block;width:100%;height:auto;overflow:visible}.chart text{fill:var(--muted);font:500 12px system-ui,sans-serif}.kit-tip{position:absolute;top:0;z-index:2;padding:7px 11px;border-radius:6px;background:CanvasText;color:Canvas;font-size:13px;line-height:1.35;white-space:nowrap;pointer-events:none}.kit-tip b{display:block}' +
      ':where(.kit-toasts){position:fixed;left:50%;bottom:calc(24px + env(safe-area-inset-bottom));transform:translateX(-50%);z-index:90;display:grid;gap:8px;justify-items:center;width:max-content;max-width:calc(100vw - 32px);pointer-events:none}:where(.kit-toasts>*){display:flex;gap:18px;align-items:center;padding:13px 20px;border-radius:6px;background:CanvasText;color:Canvas}:where(.kit-toasts button){pointer-events:auto;background:none;border:0;padding:4px;color:inherit;font:inherit;font-weight:700;text-decoration:underline;cursor:pointer}' +
      ':where(.wrong-note){display:block;color:light-dark(#b3231b,#ff9a90);font-size:.92em}:where([hidden]){display:none!important}.kit-hide{opacity:0;transform:translateY(18px)}.kit-show{transition:opacity .7s,transform .8s cubic-bezier(.16,1,.3,1)}';
    doc.head.insertBefore(s, doc.head.firstChild); return true;
  }
  function start() {
    var own = alone();
    if (!root.dataset.theme && first() === 'dark') root.dataset.theme = 'dark';
    var head = doc.querySelector('.site-head'), nav = head && head.querySelector('.site-nav'), bar = head && (head.querySelector('.wrap') || head);
    if (bar && !doc.querySelector('[data-theme-button]')) { var t = button('', 'moon', function () { }); t.dataset.themeButton = ''; bar.appendChild(t); }
    if (nav) {
      var m = button('kit-menu', 'menu', function () { show(!nav.classList.contains('open')); }); bar.appendChild(m);
      var show = function (on) { nav.classList.toggle('open', on); head.classList.toggle('opened', on); m.innerHTML = svg(on ? 'x' : 'menu'); m.setAttribute('aria-expanded', on); m.setAttribute('aria-label', on ? 'Close menu' : 'Menu'); }; show(false);
      nav.addEventListener('click', function (e) { if (e.target.closest('a')) show(false); });
      doc.addEventListener('keydown', function (e) { if (e.key === 'Escape') show(false); });
      doc.addEventListener('click', function (e) { if (e.composedPath().indexOf(head) < 0) show(false); });
      var here = location.pathname.split('/').pop() || 'index.html';
      nav.querySelectorAll('a[href]').forEach(function (a) { var h = a.getAttribute('href'); if (!h.includes('#') && (h.split('/').pop() || 'index.html') === here && !a.classList.contains('btn')) a.setAttribute('aria-current', 'page'); });
    }
    if (head) { var moved = function () { head.classList.toggle('moved', scrollY > 12); }; moved(); addEventListener('scroll', moved, { passive: true }); }
    doc.querySelectorAll('img').forEach(function (i) { if (i.complete && !i.naturalWidth && i.getAttribute('src')) missing(i); });
    icons(); arts(); paint();
    new MutationObserver(function (list) { if (list.some(function (r) { return r.addedNodes.length || r.type === 'attributes'; })) { icons(); arts(); } }).observe(doc.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['data-icon'] });
    /* what is further down comes in softly, once */
    if (window.IntersectionObserver && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
      var see = new IntersectionObserver(function (es) { es.forEach(function (e) { if (e.isIntersecting) { e.target.classList.add('kit-show'); e.target.classList.remove('kit-hide'); see.unobserve(e.target); } }); }, { rootMargin: '0px 0px -8% 0px' });
      doc.querySelectorAll(own ? '[data-reveal]' : 'main .section .wrap>*,[data-reveal]').forEach(function (el) { if (el.getBoundingClientRect().top > innerHeight * 1.05) { el.classList.add('kit-hide'); see.observe(el); } });
      /* a print or a picture of the whole page shows everything */
      var all = function () { doc.querySelectorAll('.kit-hide').forEach(function (el) { el.classList.remove('kit-hide'); }); };
      addEventListener('beforeprint', all); addEventListener('resize', function () { if (innerHeight > 1900) all(); });
      setTimeout(function () { doc.querySelectorAll('.kit-hide').forEach(function (el) { if (el.getBoundingClientRect().top < innerHeight) el.classList.remove('kit-hide'); }); }, 1500);
    }
  }
  doc.addEventListener('click', function (e) {
    var t = e.target.closest('[data-theme-button],[data-open],[data-close],[data-filter],[data-tab],[data-more],[data-less]'); 
    if (e.target.tagName === 'DIALOG') { var r = e.target.getBoundingClientRect(); if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) e.target.close(); }
    if (!t) return;
    if (t.hasAttribute('data-theme-button')) return void kit.theme(kit.theme() === 'dark' ? 'light' : 'dark');
    if (t.dataset.open) { var d = doc.getElementById(t.dataset.open); if (d && d.showModal && !d.open) d.showModal(); return; }
    if (t.hasAttribute('data-close')) { var c = t.closest('dialog'); if (c) c.close(); return; }
    /* chips: button data-filter="bread" shows only [data-kind~="bread"]; "all" shows everything */
    if (t.dataset.filter !== undefined) {
      var want = t.dataset.filter, group = t.closest('.chips') || t.parentElement; group.querySelectorAll('[data-filter]').forEach(function (b) { b.setAttribute('aria-pressed', b === t); });
      var scope = (group.dataset.for && doc.getElementById(group.dataset.for)) || doc; scope.querySelectorAll('[data-kind]').forEach(function (el) { el.hidden = !(want === 'all' || want === '' || el.dataset.kind.split(/\s+/).includes(want)); }); return;
    }
    /* tabs: button data-tab="id" shows the element with that id */
    if (t.dataset.tab) { var tabs = t.closest('.tabs') || t.parentElement; tabs.querySelectorAll('[data-tab]').forEach(function (b) { var on = b === t; b.setAttribute('aria-selected', on); var p = doc.getElementById(b.dataset.tab); if (p) p.hidden = !on; }); return; }
    var a = t.closest('.amount'), o = a && a.querySelector('output,input'); if (o) { var now = Number(o.value || o.textContent) || 0, n = Math.max(Number(a.dataset.min || 0), Math.min(Number(a.dataset.max || 99), now + (t.hasAttribute('data-more') ? 1 : -1))); o.value = n; a.dispatchEvent(new CustomEvent('amount', { bubbles: true, detail: n })); }
  });
  /* form[data-check]: says under each field what is wrong; a right one fires "sent" with the values and shows .done */
  function check(f) {
    var own = f.closest('.field') || f.closest('.check'), box = own || f.parentElement, ok = f.checkValidity(); if (own) own.classList.toggle('wrong', !ok);
    var note = Array.prototype.find.call(box.querySelectorAll('.wrong-note'), function (n) { return own || n.of === f; }); f.setAttribute('aria-invalid', !ok);
    if (ok) { if (note) note.remove(); return true; } if (!note) { note = doc.createElement('span'); note.className = 'wrong-note'; note.of = f; if (own) own.appendChild(note); else f.after(note); }
    var v = f.validity; note.textContent = f.dataset.wrong || (v.valueMissing ? 'Please fill this in.' : v.typeMismatch && f.type === 'email' ? 'This is not a complete email address.' : v.patternMismatch ? f.title || 'Please check this.' : f.validationMessage); return false;
  }
  doc.querySelectorAll('form[data-check]').forEach(function (f) { f.noValidate = true; });
  /* first the check, then the page's own script, and what the kit does only where that did nothing */
  var watch = null, moved = [], stood = 0;
  /* an answer that appears below or above what is in view is brought there; one in view is left alone */
  function reveal(list) {
    var seen = list.map(function (r) { return r.type === 'characterData' ? r.target.parentElement : r.target; }).filter(function (el, i) {
      return el && el !== doc.body && el.isConnected && !el.closest('.toast,.field,.check,button,script') && el.getClientRects().length && (list[i].type !== 'attributes' || /^(hidden|open|class|style)$/.test(list[i].attributeName));
    }).map(function (el) { return { el: el, box: el.getBoundingClientRect() }; }).filter(function (x) { return x.box.height > 0; });
    var tall = innerHeight; if (!seen.length || scrollY !== stood || seen.some(function (x) { return x.box.top >= 0 && x.box.top < tall * .8 && Math.min(x.box.bottom, x.box.top + 80) <= tall; })) return;
    var first = seen.sort(function (a, b) { return a.box.top - b.box.top; })[0];
    scrollBy({ top: first.box.top - tall * .3, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }
  doc.addEventListener('submit', function (e) {
    var f = e.target; if (!f.matches('form[data-check]')) return;
    var bad = Array.prototype.filter.call(f.elements, function (x) { return x.willValidate && x.tagName !== 'BUTTON' && !check(x); });
    if (bad.length) { e.preventDefault(); e.stopImmediatePropagation(); bad[0].focus(); return; }
    if (watch) watch.disconnect();
    moved = []; stood = scrollY; watch = new MutationObserver(function (l) { moved = moved.concat(l); });
    watch.observe(doc.body, { subtree: true, childList: true, characterData: true, attributes: true });
  }, true);
  window.addEventListener('submit', function (e) {
    var f = e.target; if (!watch || !f.matches('form[data-check]')) return;
    var own = e.defaultPrevented; e.preventDefault();
    var go = f.dispatchEvent(new CustomEvent('sent', { bubbles: true, cancelable: true, detail: Object.fromEntries(new FormData(f)) }));
    var all = moved.concat(watch.takeRecords()), answered = all.length > 0; watch.disconnect(); watch = null;
    if (!go) return; if (answered) setTimeout(function () { reveal(all); }, 40);
    var d = f.querySelector('.done') || (f.nextElementSibling && f.nextElementSibling.matches('.done') ? f.nextElementSibling : null);
    if (!d) { if (!own && !answered) { f.reset(); kit.toast('Sent'); } return; }
    if (!d.hidden || (own && answered)) return;
    if (f.contains(d)) Array.prototype.forEach.call(f.children, function (c) { if (c !== d) c.hidden = true; }); else f.hidden = true;
    d.hidden = false; d.scrollIntoView({ block: 'nearest' });
  });
  doc.addEventListener('input', function (e) { if (e.target.getAttribute && e.target.getAttribute('aria-invalid') === 'true') check(e.target); });
  if (doc.readyState === 'loading') doc.addEventListener('DOMContentLoaded', start); else start();
})();
