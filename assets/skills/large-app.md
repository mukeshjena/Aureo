# Large site or app
Big work fails from no plan and from half-finished corners, not from hard code. Aim for a product that someone could start using tomorrow: fewer features, each one complete.

## 1. Plan
Answer in writing, and send it as <aureo:plan>:
- **Who** uses it, two or three kinds of people, and the one job each comes for. Follow each job from the first tap to the result, as a list of steps. These paths are what you build and what you test.
- **Things** and how they belong together: fields, kinds, which states each can have and what moves it from one to the next (order: cart, paid, packed, sent, back). Most bugs live in forgotten states.
- **Screens**: address, what it answers, what one can do, where it leads. Draw the navigation: at most 5 main places.
- **Rules**: who may see and change what, limits, sums, times.
- **Look**: the design direction as in skill:web-design, with tokens, type, parts, and the ONE thing this product does visibly better.
- **Not in the first version**, with the reason.
Look at two real products of the kind first (<aureo:look url="…"/>, <aureo:web query="…"/>) and note what people complain about in them.

A known product as a model ("like Netflix", "a Trello clone"): list its main paths from what you see and know, rebuild those faithfully in behaviour and quality, with an own name and sign when it is to be published. For a copy of a page's look read skill:clone-site.

## 2. Ground
Folders, tokens, the shared shell (bar, navigation, footer, dialogs, toasts, empty and error views), the data model with believable sample data (enough to scroll: 40 to 200 entries with odd ones among them), and ONE finished screen that is the pattern for all others. Look at this screen and improve it until it is really good; every later screen inherits its quality or its faults.

Without a build step: `index.html`, `css/` (tokens, parts, screens), `js/` as plain scripts, not modules (a browser loads no `type="module"` from a file, so the page stays blank when someone opens it by a tap or double-click; `<script defer>` in the right order works everywhere, one shared name such as `App` keeps the parts together): `data.js`, `store.js` (state, save, subscribe), `ui.js` (element builder, escape, dialog, toast), `router.js`, and one file per screen. With a build step: what the project uses, else Vite with React (skill:react). With a server: skill:full-stack. One purpose per file, under about 400 lines.
```js
// router: addresses are the truth, Back always works
const routes=[[/^#\/?$/,home],[/^#\/orders$/,orders],[/^#\/orders\/(\w+)$/,order]];
function go(){const h=location.hash||'#/';for(const [r,f] of routes){const m=h.match(r);if(m){show(f(...m.slice(1)));return}}show(missing(h))}
addEventListener('hashchange',go);go();
```
Pages of one kind come from data and one template (`product.html?id=…`), never copied. Bar and footer are drawn by one script.

## 3. Slices
One path at a time from data to screen: list, detail, create, change, delete with undo, search and filter, then empty, loading, error, no permission. After each slice the whole still runs, and you have looked at it. No "coming soon", no dead link, no button without a function: what is not built is not shown.

Pieces that do not depend on each other can go to helpers once the ground stands, in one message, one <aureo:agent> each. Give each: the files it alone may write, the pattern screen to follow, the shape of the data, the names of parts and tokens, the states it must handle, and how it proves that it works. No two write the same file. Afterwards read the edges yourself, bring words and gaps into line, and walk the whole.

## 4. Whole
- Walk each path of the plan as each kind of person, on the phone and wide, with an empty account, with a full one, and with wrong input. Reload in the middle. Use Back everywhere.
- The same thing has the same word, icon, colour and place everywhere.
- Then what makes it a product: a first start that helps, search over everything, keys for frequent acts, settings, export of one's data, light and dark, a real 404.
- Look at every screen once more (`<aureo:look path="index.html"/>` and the others), find the three weakest and make them as good as the best one.

README: what it is, how to start, folders, how to add a screen, what is missing. In the last message: what works, what is sample data, what a public launch still needs (accounts, payments, law, backups).
