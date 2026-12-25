# Rebuilding a real website
For "clone apple.com", "make it look like stripe", "copy this page: URL". The result must stand beside the original and look the same: same sections in the same order, same words, sizes, colours, pictures and movement. Memory is always wrong here, because sites change every week: measure the live page. Use NO design kit (no kit.css, no data-look), and never shorten the page to a hero and three cards.

## 1. Look at the original
<aureo:look url="https://www.example.com"/>
It shows the page at phone and desktop width. Look long enough to say: how many sections, what each shows, the grid, how much empty space, which pictures, what the bar does. If the person named only a brand, take its main address. If they want inner pages, look at each of those too.

## 2. Let the module build the first version
With a terminal, the app's module reads the page, measures it and writes a complete first version (`command -v python3 || aureo add python` first; on Windows it is `py -m aureosite`):
<aureo:run about="Read, measure and rebuild the original site">
python3 -m aureosite https://www.example.com original && head -c 6000 original/spec.md
</aureo:run>
It writes `index.html`, `site.css` and `site.js` into the project: every part, word, link, picture and icon of the page in its order, with the styles worked out for each width at which the original changes, galleries that swipe, and the menu behind the button on phones (`[data-menu]`, a plain list of the links of the bar). **This is your page. Go on from it; never write it anew and never replace it with a shorter one.** Go to step 5 now, then to step 4 for what moves. The files are long: search them for a class name or a heading and read those lines, not all.

It also writes `original/spec.md`: every section in order with its real words, links, pictures, and the measured size, weight, line height, tracking and colour at 1280 and 390 px, the box of each part (height, padding, background, columns), colours by use, breakpoints, fonts with the closest free one, easing. `original/pictures/` holds the pictures and videos in both sizes, `original/drawn/` the logos and icons as SVG, `original/style.css` all styles. Behind each picture stands its size in pixels and in `{...}` where it sits: `img | its frame | the tile`, with position, height and fit. Take these over exactly; they say whether the picture fills the tile behind the words. The box of a tile's content says where the words stand (`justify-content flex-end` is the bottom). Look a part up there when it differs from the original.

If the module is missing, do the same by hand:
<aureo:run about="Read the original page and its styles">
mkdir -p original/pictures && cd original
A='Mozilla/5.0 (compatible; page-reader/1.0)'
curl -sL -A "$A" https://www.example.com -o page.html && wc -c page.html
grep -oE '<link[^>]+stylesheet[^>]*>' page.html
grep -oE '<h[1-3][^>]*>.{0,200}' page.html | sed 's/<[^>]*>//g' | head -60
grep -oE '[^" ,(]+\.(jpg|jpeg|png|webp|avif|svg|mp4)[^" ,)]*' page.html | sort -u | head -120
</aureo:run>
Then load the style sheets with curl and search them for the class names of each section: `font-size`, `padding`, `max-width`, `background`, `@media`. A picture with several sizes stands in `srcset`: take the one about 1600 to 2600 px wide for desktop and the phone one (`_small_2x`, `390w`, `750w`). Lazy pictures hide in `<noscript>`, `data-src` and `data-srcset`.

A page drawn by scripts has few words in its HTML. Then go by the pictures from step 1, by JSON in the page (`__NEXT_DATA__`, `application/json`) and by `<aureo:web url="..."/>`. If the site answers 401, 403 or 429, it does not want programs to read it: do not try other names or ways round it. Say so, and build from the look or from screenshots the person gives you.

## 3. Only without the module: write the spec down
If step 2 gave you a page, skip this. Else, before any code, fill this in for yourself from the measured facts, not from taste:
- Bar: height, background and blur, links in order, icons, what it does on scroll, on hover, on phones.
- For each section: name, layout and columns, height, background, heading (exact words, size/weight/tracking wide and phone), text, buttons, picture file wide and phone, where the picture sits (behind, below, beside, cut off at the edge).
- Whole page: gaps between sections, widest content, breakpoints, one or two easings, what moves and when.
- Footer: columns with all links, small print.

## 4. Finish it
With the page of step 2, this is what is left, all in small edits:
- What works only by script in the original: panels under the links of the bar, search, an accordion in the footer on phones, tabs, counters, a bar that changes on scroll, parts that rise into view. The module leaves out what is hidden at first; its words stand in `original/page.html`.
- Parts the original draws by script (canvas, moving illustrations, live numbers): empty boxes in your page. Build each with what fits: a still picture from the look, a CSS gradient, an SVG, or a small canvas that moves.
- Names: give the classes of the parts you touch clear names. Leave the rest.
- Another way of building (React, Vue, Tailwind), when the person asks for it: turn the finished page into components, part by part, with the same styles.

Without the module, write it yourself. Plain `index.html`, `site.css`, `site.js`, and `data.js` for lists. Your own complete CSS, usually 150 to 500 lines. Do not paste the original's script or its huge style sheet: write clean code that gives the same picture.
- The real words of the page, all of them: every heading, sentence, price, footer link and footnote. No "Lorem", no "Feature 1", nothing left out because it is long.
- The real pictures from `original/pictures/`, each with `<picture>`: the phone file for `(max-width:734px)`, the wide one else. Give them the same place as in the original. Pictures there often hold their own empty space for the words, so set them to fill the tile (`position:absolute; bottom:0; left:50%; height:100%; transform:translateX(-50%)`), and put the words above.
- Fonts: when the original uses the system font of a maker, name that first and a free one after it: `-apple-system,"SF Pro Text","Inter",...`. Else the closest from Google Fonts: SF Pro and Helvetica Now: Inter. Helvetica: Inter Tight. Söhne: Hanken Grotesk. Circular, Cereal, Spotify Mix, Proxima: Figtree. Gotham: Montserrat. Avenir: Nunito Sans. Futura: Jost. Graphik, Netflix Sans: Inter Tight. Tiempos: Source Serif 4. Canela: Cormorant. Google Sans: Outfit. Free fonts run wider or narrower: compare where the lines break in the original and set the tracking (often -0.02em) until they break at the same word.
- Sizes in px as measured, one block of CSS per section, the breakpoints of the original.

How the usual parts are made:
```css
/* bar that lets the page shine through */
.nav{position:sticky;top:0;z-index:50;height:44px;background:rgba(255,255,255,.8);backdrop-filter:saturate(180%) blur(20px);-webkit-backdrop-filter:saturate(180%) blur(20px)}
/* row of tiles with 12px between */
.tiles{display:grid;grid-template-columns:1fr 1fr;gap:12px;padding:12px}@media(max-width:734px){.tiles{grid-template-columns:1fr;padding:12px 0}}
/* a gallery whose middle picture stays centred, neighbours cut at both edges */
.gallery{overflow:hidden}.belt{--w:min(930px,72vw);display:flex;gap:12px;transition:transform 1s cubic-bezier(.65,0,.35,1);transform:translateX(calc(50vw - var(--w)/2 - var(--i)*(var(--w) + 12px)))}
```
- Endless gallery: draw the list three times, start in the middle round, and after `transitionend` jump by one round without transition. Dots, play and pause, swipe by pointer events, arrow keys.
- Pinned scroll scenes: a tall section (`height:300vh`) with a `position:sticky;top:0;height:100vh` child, and one number from 0 to 1 worked out from the scroll place, which sets transform and opacity. A film that follows the scroll sets `video.currentTime`.
- Films that play once: `muted playsinline preload="none"`, start with IntersectionObserver, keep the still picture underneath.
- Fade and rise on entry only where the original has it. Everything holds still with prefers-reduced-motion.
- Menus really open: hover panels on wide screens, a full page menu behind the button on phones, search with results from the page's own links, an empty bag, the footer as an accordion on phones when the original does that.
- Links to pages you did not build lead to the matching section or do nothing visible; tell the person which. Never leave a link that ends in "file not found".

Inner pages, when asked for: run aureosite for each address with its own folder and a name (`python3 -m aureosite https://www.example.com/pricing original-pricing pricing` writes `pricing.html`, `pricing.css`, `pricing.js`), and point the links of the bar and footer to each other.

"Make it LIKE x, for my own thing" is another job: run aureosite to learn the measures, but write your own page (delete the three files it made); take the grid, scale, spacing and movement from the original, and bring the person's own name, words, colours and pictures. No marks or pictures of the other.

## 5. Compare, then repair
Send both looks in one message, and go through them from top to bottom:
<aureo:look url="https://www.example.com"/>
<aureo:look path="index.html"/>
Write down each difference with its number: a section missing or in another order, the page 900 px shorter, a heading that breaks at another word, a picture cropped or too small, words over a picture where the original has them above it, wrong grey, buttons too round, too little space. Fix all of them in one round, then look again. At least two rounds; stop when you would have to flick between both pictures to see a difference. Then check what a still picture does not show: the open menu on a phone, one hover panel, the gallery after a few steps, 320 and 1600 px width.
Common faults: a kit look instead of the original's, invented slogans, three cards where the original has full tiles, drawings or emoji in place of the pictures, only the first screen done with care, phone pictures missing, a footer with four links instead of forty.

## Limits
- This is a private rebuild for learning, practice or a draft. Say in the last message, in one sentence, that names, marks, texts and pictures belong to their owner and must be replaced before it goes online.
- Do not rebuild sign-in, account, payment or card forms so that they take or send anything: show the button, and let it open a small note that this copy has no accounts. Never collect passwords or card numbers, and never make a page that is meant to be taken for the real one. If the request is for that, say no.
- Load only what is public, once, a few files at a time. Do not try to get past a block, a sign-in or a paywall.
