// Opens a page unseen, first as wide as a phone and then as a computer, presses its buttons and
// reports what goes wrong. The frame cannot take the focus, make a sound or be touched.
const html = await dioxus.recv();
document.querySelectorAll('.trial').forEach((e) => e.remove());
const box = document.createElement('div'), frame = document.createElement('iframe');
box.className = 'trial'; box.inert = true; box.setAttribute('aria-hidden', 'true');
frame.setAttribute('sandbox', 'allow-scripts allow-forms'); frame.tabIndex = -1; frame.style.width = '390px';
const faults = new Map(), wait = (ms) => new Promise((r) => setTimeout(r, ms));
// Faults only because nobody really touched the page.
const harmless = /NotAllowedError|interact with the document|user gesture|allow-modals|play\(\) request|ResizeObserver loop/i;
let opened, tried, pressed = 0;
const ready = new Promise((r) => { opened = r; }), done = new Promise((r) => { tried = r; });
const hear = (e) => {
  if (e.source !== frame.contentWindow || !e.data || typeof e.data.aureoPage !== 'string') return;
  const kind = e.data.aureoPage, data = String(e.data.data).slice(0, 400);
  if (kind === 'ready') opened(true);
  else if (kind === 'tried') { pressed = Number(data) || 0; tried(true); }
  else if (kind === 'error' && !harmless.test(data)) {
    const cause = data.replace(/ \(after pressing .*\)$/, '');
    if (!faults.has(cause)) faults.set(cause, data);
  }
};
window.addEventListener('message', hear);
frame.srcdoc = html; box.appendChild(frame); document.body.appendChild(box);
if (await Promise.race([ready, wait(9000)])) {
  await wait(900);
  frame.contentWindow.postMessage({ aureoTry: 1 }, '*');
  await Promise.race([done, wait(5000)]);
  await wait(250);
  frame.style.width = '1280px';
  await wait(900);
} else if (!faults.size) faults.set('slow', 'The page did not finish opening within 9 seconds');
window.removeEventListener('message', hear);
box.remove();
dioxus.send([[...faults.values()].slice(0, 12), pressed]);
