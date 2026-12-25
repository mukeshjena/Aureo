# The design kit
Finished styles, light and dark, a phone menu, icons, forms and small scripts, supplied by the app. Good for quick plain pages, inside tools and simple apps. A page that should impress is designed by you (skill:web-design). Here too you bring what no kit has: the idea, the words, the facts, and one part of its own.

Link it in every page and never write or open these two files; the app adds them:
```html
<html lang="en" data-look="hearth">
<link rel="stylesheet" href="kit.css"> <!-- in head; your own site.css after it -->
<script src="kit.js"></script> <!-- end of body, before your own script -->
```
Choose the look that suits the subject, the same for all pages of a site:
{looks}

Your own site.css holds what makes this page different: a hero of its own, a shape or pattern from the subject, one odd section, changed tokens. Use the tokens for everything: --bg --surface --raised --text --muted --line --accent --on-accent --second --ink --r --s1 to --s8 --display --body. Set no widths on .wrap, and write no reset, theme button, menu button or icon SVG.

## Markup
Page: `<header class="site-head"><div class="wrap"><a class="brand" href="index.html"><i data-icon="wheat"></i>Name</a><nav class="site-nav"><a href="#menu">Menu</a><a class="btn small" href="#book">Book</a></nav></div></header>`, then `<main>` with sections, then `<footer class="site-foot"><div class="wrap"><div class="cols">…</div><div class="last">…</div></div></footer>`. Menu and theme buttons appear by themselves.
Section: `<section class="section" id="x"><div class="wrap"><div class="head"><h2>…</h2><p>…</p></div>…</div></section>`. Give one or two of them `tint` or `dark`. `head side` puts a link or chips at the right.
Heroes, one per page: `hero` with `wrap split` (words in `stack`, picture in `pic tall`); `hero cover` with an img first and then `wrap stack` (full photo behind words); `hero mid` (centred, then a `frame` with a drawn product screen); `hero type` (huge words, then `under`). Words in it: h1, `p.lead`, `div.row` with `btn large` and `btn large quiet`, `div.hero-facts` with spans that hold a b.
Content: `grid` of `card` (`lift` when it can be pressed; `pic` first, then h3, p, `div.foot` with `span.price` and a button) · `shot` (picture with words, no box) · `tiles` (uneven cards, one with `fill`) · `lines` or `lines two` (icon, h3, p each) · `ul.ticks` · `steps` (numbers come by themselves) · `ul.prices` or `prices two` (b, span.num, small) · `quote` (blockquote, div.who) · `facts` (b, span) · `plans` with `plan` and `plan best` (h3, p.cost, ul.ticks, btn) · `faq` (details, summary, p) · `gallery` · `rail` (swipe row) · `timeline` (time, h3, p) · `section.bleed` (a photo from edge to edge with a `note` on it) · `p.say-big` (one sentence in huge type) · `overlap` (a wide picture with a raised box of words over its edge) · `band` (last call: h2, p, div.row) · `prose` (articles) · `split`, `split flip`, `split text` · `div.disc` around an icon · `a.go` (link with an arrow) · `badge ok|warn|bad|on` · `avatar` · `note` on a pic.
Forms: `<form class="form two" data-check>` with `<label class="field"><span>Name</span><input name="name" required></label>` (`full` for the whole width), a `btn`, and `<div class="done" hidden>` for the thank you. Checking and messages are done; the form fires "sent" with event.detail. Choices: `div.pick` with labels, `label.check`, `input.switch`, `div.amount` with data-less, output, data-more.
Behaviour without script: chips `data-filter="bread"` with items `data-kind="bread"`; tabs `data-tab="id"`; `data-open="dialogId"` and `data-close`.
In script: `kit.store(key, start)` with get, set, on; `kit.toast(words)`, or `kit.toast("Deleted", () => putBack())` with an Undo button; `kit.icon(name)`; `kit.esc(text)`; `kit.chart(el, {type:"line|bar|donut", labels, values, before, unit, plan})`, where `plan` is a second list drawn as a dashed line.

Apps: `<div class="app"><nav class="app-nav"><a class="brand">…</a><a class="on" href="#today"><i data-icon="house"></i>Today</a>… <button class="last wide">Settings</button></nav><main class="app-main">`, look "product". On phones the nav becomes a bar at the bottom: 3 to 5 entries, those with `wide` only on computers. Each screen begins with `<div class="app-top"><h1>…</h1><button class="kit-btn" data-theme-button></button><button class="btn small">…</button></div>`. Parts: `kpis` with `kpi` (span, b, small.up or .down) · `panels` with `panel` (`two` and `all` are wider), each with `div.top` (h2 and an action) · `rows` (avatar or icon, `div.grow` with b and small, badge, button) · `scroll-x` with `table fold` (td data-label, num at the right) · `board` for columns · `talk` with `say` and `say me` · `progress` with a span · `empty` · `skeleton` · dialog with `div.top` and a `form`.

Pictures: `<img src="photos/dark-crusty-sourdough-loaf.jpg" alt="…" width="1200" height="900">`, named in 3 to 5 words. The app finds a real photo by that name, and the kit draws something when there is none. `<div class="art"></div>` is a drawing in the colours of the look.
Icons: `<i data-icon="name"></i>`, only these names:
{icons}

## Changing a page that uses it
- Another look altogether: change data-look in every page; the app replaces kit.css.
- Another colour, corner or font: set the token in :root of site.css: `--accent:light-dark(#0a5c84,#7cc4ec);--on-accent:light-dark(#fff,#06202f);--r:6px;--display:"Fraunces",serif`. Fonts come with @import of Google Fonts at the top of site.css. Words on --accent stay readable in both themes.
- Dark first: `data-theme="dark"` on html.
- It looks like others: give it one strong part of its own instead of ten small changes. Run the headline over two columns, draw a pattern from the subject, use `bleed`, `overlap` and `say-big`, change the order. If that is not enough, leave the kit and design it.
- Vary the sections: no two neighbours of the same kind, not three rows of cards. 6 to 9 sections for a main page, each with real names, prices, hours and places.

Look at it (`<aureo:look path="index.html"/>`), judge the weakest section, make it better, and look again.
