(function () {
  var N = window.__aureo, own = Object.prototype.hasOwnProperty;
  function tell(kind, data) { if (kind === 'error' && pressing) data += ' (after pressing "' + pressing + '")'; try { parent.postMessage({ aureoPage: kind, data: data }, '*'); } catch (e) {} }
  // Whether this picture is there and only too large for this view.
  N.big = function (link) { return (N.left || []).some(function (l) { return l === link || l.slice(-link.length - 1) === '/' + link || link.slice(-l.length - 1) === '/' + l; }); };
  // The app's own bridge is not for pages.
  try { Object.defineProperty(window, 'ipc', { value: undefined }); } catch (e) {}

  // A sandboxed page has no storage of its own; the app keeps it instead.
  function storage(data, changed) {
    var api = {
      getItem: function (k) { return own.call(data, k) ? data[k] : null; },
      setItem: function (k, v) { data[k] = String(v); changed(data); },
      removeItem: function (k) { delete data[k]; changed(data); },
      clear: function () { for (var k in data) delete data[k]; changed(data); },
      key: function (i) { var k = Object.keys(data)[i]; return k === undefined ? null : k; }
    };
    return new Proxy(api, {
      get: function (t, k) { return k === 'length' ? Object.keys(data).length : own.call(t, k) ? t[k] : own.call(data, k) ? data[k] : undefined; },
      set: function (t, k, v) { t.setItem(k, v); return true; },
      deleteProperty: function (t, k) { t.removeItem(k); return true; },
      has: function (t, k) { return own.call(data, k); },
      ownKeys: function () { return Object.keys(data); },
      getOwnPropertyDescriptor: function (t, k) { return own.call(data, k) ? { value: data[k], enumerable: true, configurable: true, writable: true } : undefined; }
    });
  }
  function put(name, value) { try { Object.defineProperty(window, name, { value: value, configurable: true }); } catch (e) {} }
  put('localStorage', storage(N.store || {}, function (d) { tell('store', JSON.stringify(d)); }));
  put('sessionStorage', storage({}, function () {}));

  // What the page prints and what goes wrong, for the app's console.
  function text(v) {
    if (v instanceof Error) return v.message;
    if (typeof v === 'object' && v) { try { return JSON.stringify(v); } catch (e) { return String(v); } }
    return String(v);
  }
  ['log', 'info', 'warn', 'error'].forEach(function (level) {
    var real = console[level];
    console[level] = function () {
      tell(level === 'info' ? 'log' : level, Array.prototype.map.call(arguments, text).join(' ').slice(0, 600));
      return real.apply(console, arguments);
    };
  });
  window.addEventListener('error', function (e) {
    var t = e.target;
    if (t && t.tagName === 'IMG' && document.documentElement.dataset.look && /(^|\/)photos\//.test(t.getAttribute('src') || '')) return; // the kit draws something there
    var from = t && t.getAttribute && (t.getAttribute('src') || '');
    if (from && N.big(from)) return; // it is there, only too large for this view
    if (t && t !== window && t.tagName) tell('error', 'Could not load ' + (t.getAttribute('src') || t.getAttribute('href') || t.tagName));
    else tell('error', (e.message || 'Script error') + (e.lineno && !/^aureo/.test(e.filename) ? ' (line ' + e.lineno + ')' : ''));
  }, true);
  window.addEventListener('unhandledrejection', function (e) { tell('error', 'Unhandled: ' + text(e.reason)); });

  // Links: anchors scroll, project pages open in the preview, the web opens outside.
  function local(href) {
    if (/^([a-z][a-z0-9+.-]*:|\/\/)/i.test(href)) return null;
    var at = href[0] === '/' ? [] : (N.page || '').split('/').slice(0, -1);
    href.split(/[?#]/)[0].split('/').forEach(function (p) { if (p === '..') at.pop(); else if (p && p !== '.') at.push(p); });
    return at.join('/');
  }
  function go(href) {
    if (href[0] === '#') {
      var id = decodeURIComponent(href.slice(1)), el = id ? document.getElementById(id) : document.documentElement;
      if (el) el.scrollIntoView({ behavior: 'smooth' });
      return;
    }
    var path = local(href);
    if (path === null) tell('open', href); else tell('go', path);
  }
  window.addEventListener('click', function (e) {
    var a = e.target.closest && e.target.closest('a[href], area[href]'), href = a && a.getAttribute('href');
    if (!a || e.defaultPrevented) return;
    e.preventDefault();
    if (/^javascript:/i.test(href)) return;
    go(href || '#');
  });
  window.addEventListener('submit', function (e) { if (!e.defaultPrevented) { e.preventDefault(); tell('log', 'The form was submitted; a preview has no server to send it to.'); } });
  window.open = function (url) { if (url) go(String(url)); return null; };

  // Project files can be read, though there is no server.
  var web = window.fetch;
  window.fetch = function (input, init) {
    var href = typeof input === 'string' ? input : input && input.url || String(input), path = local(href);
    if (path === null) return web.call(window, input, init);
    if (own.call(N.files, path)) {
      var type = /\.json$/i.test(path) ? 'application/json' : 'text/plain';
      return Promise.resolve(new Response(N.files[path], { status: 200, headers: { 'Content-Type': type } }));
    }
    tell('error', 'There is no file ' + path);
    return Promise.resolve(new Response('Not found', { status: 404 }));
  };

  // Every request with its answer, for the list in the app.
  function asked(method, href, started, status) { tell('net', JSON.stringify([String(method || 'GET').toUpperCase(), String(href).slice(0, 300), status, Math.round(performance.now() - started)])); }
  var answer = window.fetch;
  window.fetch = function (input, init) {
    var href = typeof input === 'string' ? input : input && input.url || String(input), method = init && init.method || input && input.method, t = performance.now();
    return answer(input, init).then(function (r) { asked(method, href, t, r.status); return r; }, function (e) { asked(method, href, t, 0); throw e; });
  };
  var xhr = XMLHttpRequest.prototype, open = xhr.open, send = xhr.send;
  xhr.open = function (method, href) { this.__aureo = [method, href]; return open.apply(this, arguments); };
  xhr.send = function () {
    var x = this, t = performance.now();
    x.addEventListener('loadend', function () { if (x.__aureo) asked(x.__aureo[0], x.__aureo[1], t, x.status); });
    return send.apply(x, arguments);
  };

  // Light or dark, as chosen in the app: the page's own rules for it are switched.
  var dark = typeof N.dark === 'boolean' ? N.dark : null, was = new Map(), asks = [], media = window.matchMedia.bind(window);
  function wants(q) { return /prefers-color-scheme\s*:\s*dark/i.test(q); }
  window.matchMedia = function (q) {
    var m = media(q);
    if (!/prefers-color-scheme/i.test(q)) return m;
    var o = { media: q, onchange: null, heard: [], get matches() { return dark === null ? m.matches : wants(q) === dark; } };
    o.addEventListener = function (_, f) { o.heard.push(f); };
    o.removeEventListener = function (_, f) { o.heard = o.heard.filter(function (g) { return g !== f; }); };
    o.addListener = function (f) { o.addEventListener('', f); }; o.removeListener = function (f) { o.removeEventListener('', f); };
    asks.push(o);
    return o;
  };
  function repaint(rules) {
    Array.prototype.forEach.call(rules || [], function (r) {
      if (r.media && (was.has(r) || /prefers-color-scheme/i.test(r.media.mediaText))) {
        if (!was.has(r)) was.set(r, r.media.mediaText);
        r.media.mediaText = dark === null ? was.get(r) : was.get(r).replace(/\(\s*prefers-color-scheme\s*:\s*(dark|light)\s*\)/gi, function (_, m) { return (m.toLowerCase() === 'dark') === dark ? '(min-width: 0px)' : '(max-width: 0px)'; });
      }
      try { if (r.cssRules) repaint(r.cssRules); } catch (e) {}
    });
  }
  function scheme() {
    Array.prototype.forEach.call(document.styleSheets, function (s) { try { repaint(s.cssRules); } catch (e) {} });
    var root = document.documentElement;
    // Pages with a switch of their own keep the choice on the root.
    if (dark !== null && /^(light|dark)$/.test(root.getAttribute('data-theme') || '')) root.setAttribute('data-theme', dark ? 'dark' : 'light');
    if (dark === null) root.style.removeProperty('color-scheme');
    else if (/dark/.test(getComputedStyle(root).colorScheme) || root.style.colorScheme) root.style.colorScheme = dark ? 'dark' : 'light';
  }

  // Pointing at a part of the page, to talk about it.
  var picking = false, mark = null;
  function outline(el) {
    if (!mark) { mark = document.createElement('div'); mark.style.cssText = 'position:fixed;z-index:2147483647;pointer-events:none;box-sizing:border-box;border:2px solid #3b82f6;background:rgba(59,130,246,.16);border-radius:4px;transition:all .08s'; }
    if (!el) { mark.remove(); return; }
    var r = el.getBoundingClientRect();
    mark.style.left = r.left - 2 + 'px'; mark.style.top = r.top - 2 + 'px'; mark.style.width = r.width + 4 + 'px'; mark.style.height = r.height + 4 + 'px';
    document.documentElement.appendChild(mark);
  }
  function step(el) {
    var name = el.tagName.toLowerCase();
    if (el.id) return name + '#' + el.id;
    var cls = typeof el.className === 'string' ? el.className.trim().split(/\s+/).filter(Boolean).slice(0, 2) : [];
    var twins = el.parentElement ? Array.prototype.filter.call(el.parentElement.children, function (c) { return c.tagName === el.tagName; }) : [];
    return name + cls.map(function (c) { return '.' + c; }).join('') + (twins.length > 1 ? ':nth-of-type(' + (twins.indexOf(el) + 1) + ')' : '');
  }
  function way(el) { var out = []; while (el && el !== document.body && el !== document.documentElement && out.length < 4) { out.unshift(step(el)); if (el.id) break; el = el.parentElement; } return out.join(' > ') || 'body'; }
  function pointed(e) {
    if (!picking) return;
    var el = document.elementFromPoint(e.clientX, e.clientY);
    if (el) outline(el);
    if (e.type !== 'click') return;
    e.preventDefault(); e.stopImmediatePropagation();
    picking = false; document.documentElement.style.cursor = '';
    if (el) tell('picked', JSON.stringify([way(el), (el.innerText || el.getAttribute('alt') || '').trim().replace(/\s+/g, ' ').slice(0, 80), el.outerHTML.slice(0, 500)]));
  }
  ['pointermove', 'pointerdown', 'pointerup', 'mousedown', 'mouseup', 'click'].forEach(function (n) { window.addEventListener(n, function (e) { if (picking && n !== 'click' && n !== 'pointermove' && n !== 'pointerdown') { e.stopImmediatePropagation(); return; } pointed(e); }, true); });

  function shown(v) { return v instanceof Element ? v.outerHTML.slice(0, 400) : v === undefined ? 'undefined' : typeof v === 'function' ? String(v).slice(0, 200) : text(v); }
  var orders = {
    // What was typed into the console.
    run: function (code) {
      try { Promise.resolve((0, eval)(code)).then(function (v) { tell('out', shown(v).slice(0, 2000)); }, function (e) { tell('out', 'Failed: ' + text(e)); }); } catch (e) { tell('out', e.name + ': ' + text(e)); }
    },
    scheme: function (v) {
      dark = v === 'dark' ? true : v === 'light' ? false : null;
      scheme();
      asks.forEach(function (o) { var e = { matches: o.matches, media: o.media }; o.heard.concat(o.onchange || []).forEach(function (f) { try { (f.handleEvent || f).call(o, e); } catch (x) { tell('error', text(x)); } }); });
    },
    pick: function (on) { picking = on === 'on'; document.documentElement.style.cursor = picking ? 'crosshair' : ''; outline(null); },
    forget: function (key) { window.localStorage.removeItem(key); }
  };
  window.addEventListener('message', function (e) {
    if (e.source !== parent || !e.data || !own.call(orders, e.data.aureoDo)) return;
    e.stopImmediatePropagation();
    orders[e.data.aureoDo](String(e.data.data || ''));
  });

  // Deferred scripts run once the page is read, in order.
  document.addEventListener('DOMContentLoaded', function () {
    document.querySelectorAll('script[data-aureo-defer]').forEach(function (s) {
      var n = document.createElement('script'); n.textContent = s.textContent; s.replaceWith(n);
    });
    if (dark !== null) scheme();
    tell('ready', document.title || '');
  }, true);
  // Trying the page: the app asks for it in a copy nobody sees, and nothing pressed there may
  // reach a real server.
  var pressing = '';
  function label(b) { return (b.getAttribute('aria-label') || b.innerText || b.value || b.id || b.tagName).trim().replace(/\s+/g, ' ').slice(0, 40); }
  function shows(e) { var r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; }
  function silence() {
    var ask = window.fetch;
    window.fetch = function (input, init) { var href = typeof input === 'string' ? input : input && input.url || String(input); return local(href) === null ? new Promise(function () {}) : ask(input, init); };
    XMLHttpRequest.prototype.send = function () {};
    try { navigator.sendBeacon = function () { return true; }; } catch (e) {}
  }
  // Empty fields get a fitting value, as a form with empty ones is never sent.
  function fill() {
    Array.prototype.forEach.call(document.querySelectorAll('input,textarea,select'), function (e) {
      if (!shows(e) || e.disabled || e.readOnly) return;
      if (e.type === 'checkbox') { if (e.required && !e.checked) e.click(); return; }
      if (e.value || /^(search|file|radio|range|color|hidden|button|submit|reset|image)$/.test(e.type)) return;
      var v = 'Test', low = parseFloat(e.min), high = parseFloat(e.max), day = new Date().toISOString();
      if (e.tagName === 'SELECT') { var o = Array.prototype.find.call(e.options, function (o) { return o.value && !o.disabled; }); if (!o) return; v = o.value; }
      else if (e.type === 'number') v = String(low > 5 ? low : high < 5 ? high : 5);
      else if (e.type === 'email') v = 'test@example.com';
      else if (e.type === 'tel') v = '5550100123';
      else if (e.type === 'url') v = 'https://example.com';
      else if (e.type === 'password') v = 'Test-1234-pass';
      else if (e.type === 'date') v = day.slice(0, 10);
      else if (e.type === 'month') v = day.slice(0, 7);
      else if (e.type === 'time') v = '10:00';
      else if (e.type === 'datetime-local') v = day.slice(0, 16);
      else if (e.minLength > 4) v = 'Test words for the page'.padEnd(e.minLength, '.');
      if (e.maxLength > 0) v = v.slice(0, e.maxLength);
      // Frameworks watch the property of the field, so it is set past them.
      var set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(e), 'value');
      set.set.call(e, v);
      ['input', 'change'].forEach(function (n) { e.dispatchEvent(new Event(n, { bubbles: true })); });
    });
  }
  function empty() {
    var b = document.body;
    return !b || !b.innerText.trim() && !Array.prototype.some.call(b.querySelectorAll('img,svg,canvas,video,input,button,iframe'), shows);
  }
  window.addEventListener('message', function (e) {
    if (e.source !== parent || !e.data || e.data.aureoTry !== 1) return;
    e.stopImmediatePropagation();
    if (empty()) tell('error', 'The page is empty: nothing can be seen on it');
    looks();
    silence();
    var list = Array.prototype.filter.call(document.querySelectorAll('button,[role=button],[onclick],input[type=button],summary'), function (b) { return shows(b) && !b.disabled && !(b.closest('a[href]')); }).slice(0, 24), n = 0;
    (function next() {
      var b = list.shift();
      if (!b) { pressing = ''; tell('tried', n); return; }
      fill();
      if (b.isConnected && !b.disabled) { pressing = label(b); n += 1; b.click(); }
      setTimeout(next, 70);
    })();
  });
  // Pictures a script puts on the page: they come from the project too.
  var pics = N.pics || {};
  function hang(i) { var s = i.getAttribute('src'), p = s && local(s); if (p && own.call(pics, p)) i.setAttribute('src', pics[p]); }
  if (Object.keys(pics).length) new MutationObserver(function (list) {
    list.forEach(function (m) {
      if (m.type === 'attributes') { if (m.target.tagName === 'IMG') hang(m.target); return; }
      Array.prototype.forEach.call(m.addedNodes, function (n) { if (n.tagName === 'IMG') hang(n); else if (n.querySelectorAll) n.querySelectorAll('img[src]').forEach(hang); });
    });
  }).observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ['src'] });
  function named(e) { var c = typeof e.className === 'string' && e.className.trim().split(/\s+/)[0]; return e.tagName.toLowerCase() + (e.id ? '#' + e.id : c ? '.' + c : ''); }
  // Two faults of the look that no script reports, and that are the same on every page.
  function looks() {
    var open = Array.prototype.filter.call(document.querySelectorAll('[hidden]'), shows);
    if (open.length) tell('error', named(open[0]) + ' has the hidden attribute but can be seen, because a display rule is stronger. Add [hidden]{display:none!important}');
    taste();
    if (window.innerWidth > 480) return;
    var near = Array.prototype.filter.call(document.querySelectorAll('h1,h2,h3,p,li,label'), function (e) {
      if (!shows(e) || !e.textContent.trim()) return false;
      var r = document.createRange(); r.selectNodeContents(e);
      var b = r.getClientRects()[0];
      return b && b.width > 0 && b.left > -1 && b.left < 6;
    });
    if (near.length > 2) tell('error', 'On a phone text touches the left edge of the screen (' + near.slice(0, 3).map(named).join(', ') + '). Give the containers 16 to 20 px of space at both sides');
  }
  // What makes a page look unfinished, measured rather than judged.
  function rgb(c) { var m = /rgba?\(([\d.]+)[, ]+([\d.]+)[, ]+([\d.]+)(?:[,/ ]+([\d.]+))?\)/.exec(c); return m && [+m[1], +m[2], +m[3], m[4] === undefined ? 1 : +m[4]]; }
  function bright(c) { var v = c.slice(0, 3).map(function (x) { x /= 255; return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4); }); return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]; }
  // The plain colour behind an element, or nothing when a picture or a gradient is there.
  function behind(e) {
    for (; e; e = e.parentElement) {
      var s = getComputedStyle(e), c = rgb(s.backgroundColor);
      if (s.backgroundImage !== 'none' || s.position === 'absolute' && e.previousElementSibling || s.backdropFilter && s.backdropFilter !== 'none') return null;
      if (c && c[3] === 1) return c;
      if (c && c[3] > 0) return null;
    }
    return [255, 255, 255, 1];
  }
  function own_text(e) { return Array.prototype.some.call(e.childNodes, function (n) { return n.nodeType === 3 && n.textContent.trim().length > 1; }); }
  function taste() {
    var all = Array.prototype.filter.call(document.querySelectorAll('body *'), shows).slice(0, 1500);
    var words = all.filter(own_text), dim = [], tiny = [], wild = [], plain = [];
    words.forEach(function (e) {
      var s = getComputedStyle(e), size = parseFloat(s.fontSize), c = rgb(s.color), b = c && c[3] === 1 && s.opacity === '1' && behind(e);
      if (size < 11.5 && !e.closest('svg,sup,sub')) tiny.push(e);
      if (b && !e.closest('[disabled],[aria-disabled=true],svg,.kit-hide')) {
        var x = bright(c), y = bright(b), k = (Math.max(x, y) + .05) / (Math.min(x, y) + .05), large = size >= 24 || size >= 18.5 && +s.fontWeight >= 700;
        if (k < (large ? 2.8 : 4)) dim.push(named(e) + ' ' + k.toFixed(1) + ':1');
      }
      if (e.tagName === 'A' && s.color === 'rgb(0, 0, 238)') plain.push(e);
      if (/^(BUTTON|A|H1|H2|H3|LI|SPAN|DIV|P)$/.test(e.tagName) && /[\u{1F300}-\u{1FAFF}\u{2600}-\u{27BF}]/u.test(e.textContent) && e.textContent.trim().length < 60) wild.push(e);
    });
    all.forEach(function (e) { if (e.tagName === 'BUTTON') { var s = getComputedStyle(e); if (s.borderTopStyle === 'outset') plain.push(e); } });
    function say(list, words) { if (list.length) tell('error', 'Design: ' + words.replace('#', list.slice(0, 3).map(function (e) { return typeof e === 'string' ? e : named(e); }).filter(function (v, i, a) { return a.indexOf(v) === i; }).join(', '))); }
    say(dim, 'words are hard to read against what is behind them (#); use the colours meant for it');
    say(tiny, 'text is smaller than 12 px (#)');
    say(plain, 'links or buttons have no style of the page (#)');
    if (wild.length > 1) say(wild, 'emoji stand where icons belong (#); use real icons');
    var h1 = document.querySelector('h1'), size = h1 && shows(h1) && h1.getBoundingClientRect();
    if (h1 && size && window.innerWidth <= 480 && size.height > window.innerHeight * .62) tell('error', 'Design: on a phone the headline alone fills most of the screen; make it shorter or smaller');
    // Buttons side by side share one height.
    var rows = new Map();
    all.forEach(function (e) { if (/^(BUTTON|A|INPUT|SELECT)$/.test(e.tagName) && e.parentElement && getComputedStyle(e).display !== 'inline' && !e.closest('svg')) { var l = rows.get(e.parentElement) || []; l.push(e); rows.set(e.parentElement, l); } });
    var odd = [];
    rows.forEach(function (l) {
      for (var i = 1; i < l.length; i++) {
        var a = l[i - 1].getBoundingClientRect(), b = l[i].getBoundingClientRect(), filled = function (e) { var s = getComputedStyle(e); return parseFloat(s.borderTopWidth) > 0 || (rgb(s.backgroundColor) || [0, 0, 0, 0])[3] > 0; };
        if (a.top < b.bottom && b.top < a.bottom && Math.abs(a.height - b.height) > 6 && a.height > 24 && b.height > 24 && a.height < 90 && b.height < 90 && filled(l[i - 1]) && filled(l[i])) odd.push(l[i]);
      }
    });
    say(odd, 'controls side by side have different heights (#)');
    if (document.styleSheets.length === 0 && all.length > 5) tell('error', 'Design: the page has no styles at all');
  }
  // A page that runs off the side of the screen is a fault people see at once.
  var said = 0;
  function fits() {
    var root = document.documentElement, wide = root.clientWidth, over = root.scrollWidth - wide;
    if (said === window.innerWidth || getComputedStyle(root).overflowX === 'hidden' || document.body && getComputedStyle(document.body).overflowX === 'hidden') return;
    // What stands in a strip that scrolls, or in a box that hides the rest, does not widen the page.
    var held = function (e) { for (var p = e.parentElement; p && p !== document.body; p = p.parentElement) { var o = getComputedStyle(p).overflowX; if (o !== 'visible' && (over > 2 || o !== 'clip')) return true; } return false; };
    var who = Array.prototype.filter.call(document.querySelectorAll('body *'), function (e) { var r = e.getBoundingClientRect(); return r.width && r.right + window.scrollX > wide + 2 && !held(e); });
    if (over < 3) {
      // Words that a section cuts off are a fault too; decoration and what moves are not.
      who = who.filter(function (e) {
        if (!Array.prototype.some.call(e.childNodes, function (n) { return n.nodeType === 3 && n.data.trim(); })) return false;
        for (var p = e; p && p !== document.body; p = p.parentElement) { var s = getComputedStyle(p); if (s.transform !== 'none' || s.position === 'absolute' || s.position === 'fixed' || s.visibility === 'hidden' || p.getAttribute('aria-hidden') === 'true') return false; }
        return true;
      });
      if (!who.length) return;
      over = Math.round(Math.max.apply(null, who.map(function (e) { return e.getBoundingClientRect().right + window.scrollX; })) - wide);
    }
    said = window.innerWidth;
    who = who.sort(function (a, b) { return b.getBoundingClientRect().right - a.getBoundingClientRect().right; })[0];
    // Or it is drawn by a style alone.
    var extra = !who && Array.prototype.find.call(document.querySelectorAll('body, body *'), function (e) { return !held(e) && ['::before', '::after'].some(function (k) { var s = getComputedStyle(e, k); return s.content !== 'none' && s.position === 'absolute' && (parseFloat(s.right) < -2 || parseFloat(s.left) + parseFloat(s.width) > wide + 2); }); });
    who = who || extra;
    var cls = who && typeof who.className === 'string' && who.className.trim().split(/\s+/)[0];
    tell('error', 'On a screen ' + wide + ' px wide the page runs ' + over + ' px off the side' + (who ? ' (' + who.tagName.toLowerCase() + (cls ? '.' + cls : '') + (extra ? ', its ::before or ::after decoration; give it overflow-x: clip' : '') + ')' : ''));
  }
  var later;
  function soon() { clearTimeout(later); later = setTimeout(fits, 500); }
  window.addEventListener('load', soon); window.addEventListener('resize', soon);
  // The keyboard took half of the height: what is typed into stays in sight.
  window.addEventListener('resize', function () {
    var on = document.activeElement;
    if (on && on.matches && on.matches('input,textarea,select,[contenteditable]')) on.scrollIntoView({ block: 'nearest' });
  });
  // Escape belongs to the app too, so a preview can always be left.
  window.addEventListener('keydown', function (e) { if (e.key === 'Escape' && !e.defaultPrevented) tell('escape', ''); });
})();
