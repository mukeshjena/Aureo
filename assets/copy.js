// On a computer the page has no secure address, and the web view then leaves the clipboard out.
// Copying works the older way there; reading stays closed, pasting by keyboard is not touched.
(function () {
  if (navigator.clipboard) return;
  function writeText(text) {
    var was = document.activeElement, box = document.createElement('textarea');
    box.value = String(text);
    box.setAttribute('readonly', '');
    box.style.cssText = 'position:fixed;top:0;left:0;opacity:0;pointer-events:none';
    document.body.appendChild(box);
    box.select();
    var done = false;
    try { done = document.execCommand('copy'); } catch (e) { }
    box.remove();
    if (was && was.focus) was.focus({ preventScroll: true });
    return done ? Promise.resolve() : Promise.reject(new Error('copy'));
  }
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: writeText, readText: function () { return Promise.reject(new Error('read')); } } });
})();
