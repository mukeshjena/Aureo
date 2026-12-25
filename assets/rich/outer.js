// Stands between the app and an example and passes on only what is allowed. When the example is
// led to another page, which the rules of this frame block, the app says that it stopped.
(function () {
  var inner = document.querySelector('iframe'), loads = 0;
  addEventListener('message', function (e) {
    var d = e.data; if (!d) return;
    if (e.source === parent) { if (d.aureoLook) inner.contentWindow.postMessage({ aureoLook: d.aureoLook }, '*'); return; }
    if (e.source !== inner.contentWindow) return;
    if (d.aureoHello) parent.postMessage({ aureoHello: 1 }, '*');
    else if (typeof d.aureoHeight === 'number') parent.postMessage({ aureoHeight: d.aureoHeight }, '*');
    else if (typeof d.aureoAsk === 'string') parent.postMessage({ aureoAsk: d.aureoAsk.slice(0, 400) }, '*');
    else if (d.aureoFail) parent.postMessage({ aureoFail: 1 }, '*');
  });
  inner.addEventListener('load', function () { if (++loads > 1) { inner.remove(); parent.postMessage({ aureoFail: 1 }, '*'); } });
})();
