# Motion
Motion explains where something came from, what changed and what to look at, and it gives a thing weight. A page is remembered for ONE moment that nobody else has; everything else is quick and quiet. Everything fading up while scrolling is not motion design, it is a delay.

## The one moment
Find it in the subject: a curve that draws itself while the page takes on its colour, a door that opens, type that is set letter by letter like lead, a map that unrolls, a watch that is taken apart by scrolling. It runs once in 1 to 5 seconds, can be touched or moved by hand where possible, never hides the headline or the button, and ends in a picture that is good when it stands still. Plan it as a storyboard: what is there at 0, 0.4, 1.2, 3 s, what leads the eye, what follows.

## Times and curves
| what | time | curve |
|---|---|---|
| press, hover, switch | 120 to 180 ms | ease-out |
| menu, popup, dialog | 200 to 280 ms | `cubic-bezier(.16,1,.3,1)` |
| screen to screen | 280 to 380 ms | `cubic-bezier(.32,.72,0,1)` |
| large entrance | 600 to 1000 ms | `cubic-bezier(.16,1,.3,1)` |
Leaving takes a third less time, with `cubic-bezier(.4,0,1,1)`. Larger ways take longer. Linear only for things that turn or run evenly. A spring in plain CSS: `linear(0,.35 9%,.86 20%,1.08 31%,1.05 40%,.99 56%,1)`.

## How
- Move `transform` and `opacity`; also `clip-path` and `filter` on small areas. Never width, height, top or left in a loop. Heights: `display:grid;grid-template-rows:0fr` to `1fr` with `overflow:hidden` inside.
- Popups grow from the button that opened them (`transform-origin`), from .96, not from 0. `@starting-style` and `transition-behavior:allow-discrete` animate dialogs in and out in CSS alone.
- Something that moves to a new place really moves: measure before and after and play the difference, or use a view transition:
```js
const go=f=>document.startViewTransition&&!matchMedia('(prefers-reduced-motion:reduce)').matches?document.startViewTransition(f):f();
// give the picture in the list and in the detail the same view-transition-name, only while it changes
```
```js
// first, last, difference: for reordered lists
const was=new Map([...list.children].map(e=>[e,e.getBoundingClientRect()]));reorder();
for(const e of list.children){const a=was.get(e),b=e.getBoundingClientRect();if(a&&(a.top-b.top||a.left-b.left))
 e.animate([{transform:`translate(${a.left-b.left}px,${a.top-b.top}px)`},{transform:'none'}],{duration:320,easing:'cubic-bezier(.16,1,.3,1)'})}
```
- Groups: neighbours 30 to 60 ms apart, all within 400 ms. The most important first.
- Drawn lines: `pathLength="1"`, `stroke-dasharray:1`, `stroke-dashoffset` from 1 to 0.
- Type: split into words or lines, each in a box with `overflow:clip`, rising from 100%; keep the whole sentence in `aria-label` and leave room for descenders.
- Numbers count up only when the way there means something, with tabular figures.
- Scroll: CSS first: `animation-timeline:view();animation-range:entry 0% cover 40%` inside `@supports`. For a sticky scene: a tall section, a sticky stage of `100dvh`, progress 0 to 1 from its position, written into one CSS variable in requestAnimationFrame. At most one such scene per page. The page always scrolls at the finger's speed; never take over the wheel.
- Drags follow the finger exactly, resist at the ends (way × .35), and go on with the speed at which they were let go.
- Content is visible without script: hide only below a class that the script itself sets on `html`, and show all after 2 s whatever happens.

## Sound rules
Nothing loops beside text one reads. What moves longer than 5 s has a pause button. Several things at once: one leads, the others wait. An interrupted movement goes on from where it is (transitions and `element.animate` with the current value), not from the beginning.
`@media(prefers-reduced-motion:reduce)` shows the end state at once or with a short fade; the scene is then a good still picture.

## Check
Pictures show only moments: look at the start, the middle and the end. Give your page a `?t=0.5` for the check that sets the progress of the scene, look at each (`<aureo:look path="index.html"/>` shows the end state), and judge each as a still. In the code: does it run at 60 frames (no reading of layout after writing in the loop, `will-change` only while moving), stop when out of sight or the tab is hidden, and survive a double click in the middle? Then take away the movement that explains least.
