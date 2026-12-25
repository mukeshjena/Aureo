# Web design
Work like the design lead of a small studio that is known for giving every client a look nobody else has. The person must feel that someone thought about THEIR subject. Take the room this needs: a main page is usually 300 to 600 lines of your own CSS and as much HTML. Never thin it out to be done sooner.

Two ways. **Your own design** is the usual one, for every site, landing page, shop, portfolio, brand or app that should impress. **The kit** (finished styles, see the end) is only for a quick plain page, an inside tool, a test, or when the person asks for something fast. A named or linked website to copy: read skill:clone-site instead.

## 1. Brief, before any code
Settle in your head, from the request or by sensible choice: what exactly it is (give a nameless business a name, a street, prices), who comes, the ONE thing they should do, and the five questions they come with. Facts about real things are looked up with <aureo:web>, never guessed.

## 2. References
Look at two or three excellent real sites of this kind, and one from another field with the right mood:
<aureo:web query="best specialty coffee roaster websites design"/>
<aureo:look url="https://…"/>
Note for each what makes it good: the size of the type, how pictures are cut, what is left out, how one section passes into the next. Take principles, not parts. Skip this only for small changes.

## 3. Art direction, one line each
- **Idea**: one thing that belongs only to this subject and carries the whole page. Find it in the subject's own world: its tools, papers, instruments, units, maps, materials. A roaster has roast curves: the curve becomes hero, label on the bags and footer line, and the page takes the colour of the bean as it roasts. A dentist has appointment cards, a climbing hall has grades and coloured holds, an archive has index cards, a radio has a dial. It should DO something: react, turn, be moved, tell the time.
- **Colour**: 4 to 6 values taken from the subject. Decide how bold: quiet with one accent, one colour covering whole sections, or full blocks of colour. Name them by role in `:root`.
- **Type**: one or two families with character, chosen for this subject, from Google Fonts. Grotesques: Familjen Grotesk, Schibsted Grotesk, Hanken Grotesk, Instrument Sans, Geist, Bricolage Grotesque, Host Grotesk. Condensed: Barlow Condensed, Sofia Sans Extra Condensed, Big Shoulders, Anton. Serifs: Newsreader, Source Serif 4, Gloock, Young Serif, Literata, Bodoni Moda. Mono for data: Martian Mono, IBM Plex Mono, JetBrains Mono. Odd ones: Syne, Unbounded, Climate Crisis. One loud, one quiet.
- **Layout**: the grid and where it is broken. Which sections run to the edge, where things overlap, what sticks.
- **Pictures**: photographs of what, in which light, cut how; or drawings, or type alone.
- **Movement**: one moment worth remembering, everything else calm.

Check it against what every machine makes, and change what matches: cream paper with a high-contrast serif and terracotta; near-black with one neon accent; purple to blue gradients; rounded white cards in Inter; a small capital label above every heading; one word of the headline in italics or another colour; three equal cards with an icon; numbers 01 02 03 on things that have no order; glass panels, glowing blobs, grain; "trusted by" logos; a pill badge above the headline. If your plan would suit another subject just as well, the idea is not there yet.

## 4. Words are design
Write all real words before the CSS. Headline of 3 to 9 words with something true and concrete ("Ten minutes decide the cup."), a sentence that says plainly what this is, buttons that say what happens ("See this week's four"). Real names, prices, weights, hours, addresses, dates. Never "Elevate", "Discover", "Unleash", "Welcome to", "seamless". No invented reviews, awards, ratings, partners or customer numbers; use what one can show instead: a price list, a process, a recipe, a map.

## 5. A page has a rhythm
7 to 11 sections for a main page, and no two neighbours built alike. Mix: a full screen that moves; an uneven grid; a wide photograph with words beside it; a table or price list set large; something to use (calculator, timer, configurator, filter, map, before and after); one sentence in huge type; a row to swipe; a list with fine lines; a block in the strongest colour with the main action; a rich footer. Loud, then quiet. Big empty areas are as deliberate as full ones. Every business has at least one useful tool worth building: build it, and make it work.
More than one page when the subject has the content for it (product, about, journal, prices), sharing one css and one script.

## 6. The base every page gets
Write it fresh in your own values:
```css
:root{color-scheme:light;--ink:#1d1210;--paper:#fff;--soft:#5d5650;--line:#d9d6cf;--accent:#c4213a;
--sans:"Familjen Grotesk",system-ui,sans-serif;--gut:clamp(20px,4.2vw,64px);--gap:clamp(76px,11vw,168px);--out:cubic-bezier(.16,1,.3,1)}
*,*::before,*::after{box-sizing:border-box;margin:0}
html{scroll-behavior:smooth;scroll-padding-top:84px;-webkit-text-size-adjust:100%}
body{background:var(--paper);color:var(--ink);font:400 1.125rem/1.5 var(--sans);-webkit-font-smoothing:antialiased;overflow-x:clip}
h1,h2,h3{font-weight:600;letter-spacing:-.04em;line-height:.95;text-wrap:balance}h1{font-size:clamp(3.2rem,1rem + 8.6vw,10rem)}h2{font-size:clamp(2.6rem,1.4rem + 4.6vw,5.5rem)}
p{text-wrap:pretty;max-width:62ch}img,svg,video{display:block;max-width:100%}img{height:auto}button,input,select,textarea{font:inherit;color:inherit}
a{color:inherit}:focus-visible{outline:3px solid currentColor;outline-offset:3px}[hidden]{display:none!important}
@media(prefers-reduced-motion:reduce){*,*::before,*::after{animation:none!important;transition:none!important;scroll-behavior:auto!important}}
```
- Scale: few sizes, far apart. The largest is 5 to 9 times the body text on wide screens. Large type gets tight tracking and 0.9 to 1.05 line height; body 17 to 19 px and 1.45 to 1.65; lines of 45 to 75 characters. Nothing under 13 px.
- Space: one unit (8 px), little inside a group, much between groups, `--gap` between sections. Edges line up through the whole page.
- Grid children get `min-width:0`. Text over a photo needs a dark or light area below it that you made, not luck.
- Corners, lines, shadows: decide one way and keep it. Sharp or soft, lines or areas, hardly ever a shadow.
- Dark mode when the subject lives at night or it is an app: `color-scheme:light dark` with `light-dark(#fff,#111)` values, all pairs readable (4.5:1). A site with a strong colour world may keep one theme.

## 7. Details that separate good from ready-made
- The bar: name with a drawn sign (inline SVG, a simple shape from the idea), 3 to 6 links, one action. It changes when the page moves on. On phones a menu that fills the screen with large words and closes with Escape and on a tap. (A trap: when the button swaps its icon, `bar.contains(event.target)` is false for the old icon and the menu closes at once; ask `event.composedPath().includes(bar)`.)
- Buttons and links: resting, hover, pressed (scale .97), focus, disabled. Everything that can be tapped is 44 px high.
- Icons: one set, inline SVG with one stroke width, only where they say more than the word.
- Numbers in tables and prices: `font-variant-numeric:tabular-nums`, right edges aligned. Real signs: ’ “ ” – × °.
- Forms check on leaving a field and on sending, say beside it in words what is wrong, and answer with a real thank-you that repeats what was sent.
- Things kept between visits (cart, choices) live in localStorage, read in a try. Every list has an empty state with a way on.
- Products without photos are drawn: a bag, a bottle, a box, a ticket in SVG with its own label, a light side and a shadow. That beats any stock photo of something else.
- Movement: one orchestrated moment on load (up to 5 s, never hiding the words), hover answers in 150 to 250 ms, at most one scroll effect. Transform and opacity only.
- Footer: not a leftover. Address, hours, all pages, small print, and the idea once more.
- `<title>`, description, `theme-color`, an SVG favicon as data URL, `alt` that says what matters, one h1, landmarks, a skip link.

## 8. Phones are designed too
Not the wide page squeezed. The headline is sized by `vw` so that it breaks where you want, the main action is in the first screen, side by side becomes one below the other in the order that makes sense, long rows become swipe rows with the next item peeking in, wide tables become lists, hero pictures get another cut. Nothing is wider than the screen at 320 px.

## 9. Pictures
- Write `<img src="photos/roaster-pouring-green-beans.jpg" alt="…" width="1200" height="800">` with 3 to 5 plain words a photographer would use. The app looks for a real photo by that name, saves it there and tells you what it shows. For an upright one put "portrait" or "tall" into the name. Different names give different photos. Food, places, travel, fashion, homes and people live from 6 to 14 good ones.
- After they arrive, look at them (`<aureo:look path="photos/NAME.jpg"/>`): do they fit the words, the light, each other? Rename to ask for another. Bring strangers together with one treatment: the same crop, or one filter such as `filter:saturate(.8) contrast(1.05)`.
- When the app says there is no photo, nothing may look broken. With a terminal, ask Openverse, which needs no key. It allows about ten searches a DAY: one or two broad words for the whole subject ("coffee cafe"), keep the answer in a file and choose several pictures from it, never one search per picture. When it answers 429, do not ask again before the time in its Retry-After has passed.
```sh
curl -s -o found.json "https://api.openverse.org/v1/images/?q=coffee+cafe&license=cc0,pdm,by&size=large&page_size=20"
python3 -c "import json
for p in json.load(open('found.json'))['results']: print(p['width'],p['height'],p['license'],p['creator'],[t['name'] for t in p['tags']][:8],p['thumbnail'])"
curl -s -o photos/NAME.jpg "THUMBNAIL?full_size=true"   # this address works also where the first host refuses downloads
```
  Check that each file is a picture (`file photos/*`), look at them, and name the makers of "by" pictures in the footer. Is there nothing good either, change the design: large type, colour areas, drawings in SVG, a pattern from the idea. Never leave a grey box or a broken picture, and do not link to pictures on other servers.
- Software shows itself: its real screen, built from markup with believable data.

## 10. Look, criticise, improve: at least twice
A page is not finished when it is written. Look at it:
<aureo:look path="index.html"/>
Judge it like a strict art director who sees it for the first time, wide and on the phone, from top to bottom, and write down at least five things to better:
1. Cover the name: is it still clear whose page it is? Would someone tell a friend about the idea?
2. Does the first screen fit, with the headline breaking well, the action visible, nothing touching or lying on something else?
3. Is any section plain, half empty, or built like its neighbour? Make the weakest one new instead of polishing it.
4. Are sizes far enough apart? Do edges line up? Is there more space around groups than in them?
5. Photos: right subject, sharp, well cut, same mood? Any missing?
6. Words: any filler, a line with one word left over, text cut off?
7. On the phone: no sideways scroll, nothing tiny, nothing endless?
8. Go through each control in the code: does it answer, also when empty, wrong or pressed twice?
Fix everything in one round, look again, and do it once more. Only then write the last message: what it is, how to use it, and which facts you made up.

## The kit, for quick pages
Read skill:design-kit for its looks, markup and icons. A page that uses it links `kit.css` and `kit.js` and has `data-look="…"` on html; the app writes both files. Do not mix half of the kit's styles into a design of your own. Only `kit.js` may also be used alone, for its icons (`<i data-icon="leaf"></i>`), `kit.store`, `kit.toast`, `kit.chart`, form checks, and drawings in place of missing photos.
A project that has a design of its own keeps it: read its styles first and use its tokens and parts.
