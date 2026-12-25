# Phone screens
A phone screen is held in one hand, in bright sun, for twenty seconds, with a thumb that covers what it touches. Design it for that, first, not as a narrow web page. The aim: nobody can tell it from a well-made installed app.

## One screen, one job
- Say what the screen is for in one sentence. The thing people came for is large and stands at the top; what they do about it lies at the bottom, in reach of the thumb. Rare things go into a menu at the top.
- Structure: a bar of 44 to 56 px with the title (large title at the top of the page that shrinks into the bar while scrolling), content, bottom bar with 3 to 5 places with icon AND word, the current one filled. A main button either fixed above that bar or in it, never both, on its own background so that nothing shines through.
- Side margins 16 to 20 px, one column, 8 px steps. Groups by space and fine lines; not a card in a card in a card.
- Lists: rows of 56 to 72 px, one strong line, one quiet line, at most one thing at the right. The whole row can be tapped. Headings of groups stick.
- Short choices in a popup in the middle or a menu at the button, long ones on a screen of their own. Every overlay closes with Back, Escape and a tap outside, and the page behind does not scroll.

## Hands and fingers
- Targets 48 px with 8 px between. A pressed state within 100 ms on everything that can be tapped (`:active`, `-webkit-tap-highlight-color:transparent`, `touch-action:manipulation`).
- Swipes are shortcuts, never the only way. A row that swipes sideways lets the next item peek in, snaps, and does not catch the page's own scroll. Leave the outer 20 px to the system's back gesture.
- Hover does not exist: put hover styles in `@media(hover:hover)`.
- A light `navigator.vibrate(8)` for a switch or a finished drag, not for each tap.

## Screen edges and keyboard
```css
/* <meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover,interactive-widget=resizes-content"> */
.app{min-height:100dvh;display:grid;grid-template-rows:auto 1fr auto}
.bar{position:sticky;top:0;padding:env(safe-area-inset-top) max(16px,env(safe-area-inset-left)) 0}
.tabs{position:sticky;bottom:0;padding-bottom:max(8px,env(safe-area-inset-bottom))}
.row{overflow-x:auto;scroll-snap-type:x mandatory;scrollbar-width:none;overscroll-behavior-x:contain;margin-inline:-16px;padding-inline:16px;scroll-padding-inline:16px}
.row>*{scroll-snap-align:start;flex:0 0 82%}
input,select,textarea{font-size:max(16px,1rem)} /* below 16px iPhones zoom in */
```
Fields: `type`, `inputmode`, `autocomplete`, `enterkeyhint`, `autocapitalize` set for each. One field per line, the label above it. The field in use and the button stay visible above the keyboard; "Next" jumps on. Codes of 6 digits are one field with `autocomplete="one-time-code"`.

## Speed that can be felt
Answer first, work afterwards: the screen changes at once and is corrected when it fails. Skeletons in the shape of what comes, only after 300 ms. Going back shows the list where one left it. Without a connection the last content stays with a small line that says so. New screens come from the right in 250 to 300 ms and leave the same way; tabs change without sliding.

## Size and light
Body 16 to 17 px, small text 13 at least, titles 28 to 34. All in rem; rows grow with large type and no text has a fixed height. Names are long, numbers have seven digits, German words do not fit: test with them. Dark theme with real dark surfaces (raised ones lighter, not shadowed) and softened white (#ececec). Contrast 4.5:1, better 7:1 for what is read outside.

## Installable
`manifest.webmanifest` with name, colours, icons 192 and 512 and a maskable one, `display:standalone`, `theme-color` for light and dark, a service worker that keeps the shell when offline use makes sense. In standalone mode there is no Back button of the browser: each screen has its own.

## Check
Look at each screen (`<aureo:look path="index.html"/>`, the 390 picture), then judge at 320, 360 and 430 px, sideways, with 200% text, with the keyboard open. Put a finger on the picture: can the thumb reach the main action? Is anything smaller than the fingertip? Is the first screen useful without scrolling, or is it title, picture and greeting? Which of the lines could go? Improve and look again.
