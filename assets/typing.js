// Fast typing: the app writes the text of a field back after every letter. When a letter was
// typed meanwhile, that text is an older one and would wipe the letter out, so it is left alone.
(function () {
  if (window.__aureoTyping) return; window.__aureoTyping = 1;
  var KEEP = 1500, typed = new WeakMap();
  document.addEventListener('input', function (e) {
    var f = e.target; if (!f || !/^(INPUT|TEXTAREA)$/.test(f.tagName)) return;
    var now = Date.now(), list = (typed.get(f) || []).filter(function (t) { return now - t[1] < KEEP; });
    list.push([f.value, now]); typed.set(f, list);
  }, true);
  [HTMLInputElement, HTMLTextAreaElement].forEach(function (kind) {
    var own = Object.getOwnPropertyDescriptor(kind.prototype, 'value');
    Object.defineProperty(kind.prototype, 'value', {
      configurable: true, enumerable: own.enumerable, get: own.get,
      set: function (text) {
        var list = typed.get(this), now = Date.now();
        // An empty text is a wish of its own: the message was sent.
        if (list && text !== '' && document.activeElement === this && own.get.call(this) !== ''
          && list[list.length - 1][0] !== text
          && list.some(function (t) { return t[0] === text && now - t[1] < KEEP; })) return;
        own.set.call(this, text);
      }
    });
  });
})();
