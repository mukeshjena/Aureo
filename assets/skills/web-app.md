# App or dashboard
Think of one person who does this every day, and build the tool they would pay for. The first screen answers their first question with their own data. Never a welcome text, never a wall of equal cards.

## Decide first
- **The question of the first screen**, answered in one large line, with the picture that proves it below or beside. Money: "You can spend $80 a day for the next 7 days", then the month as a line against the plan. Training: "Rest today, long run tomorrow". A shop: "6 orders wait, 2 are late". A number alone is not an answer: say what it means and what to do.
- **The things** (transaction, budget, bill), what each holds, and the 3 to 5 screens. What does one do ten times a day? That is one tap or one key away.
- **What is worked out and what is stored.** Store facts only; sums, streaks and what is left come from one function that every screen uses, so no two screens disagree.

## Look
Own CSS, 100 to 250 lines (or the kit with look "product", skill:design-kit, for a quick inside tool). A tool is quiet: one neutral family of greys with a slight tint, one accent for the main action or for "good", one red. Colour mainly means something: a category, a state. One sans with good figures (Geist, Instrument Sans, Hanken Grotesk, IBM Plex Sans), body 15 px, headings hardly larger, ONE number very large. Lines of 1 px and light areas instead of shadows. Dense but calm: rows 48 to 56 px, 16 to 20 px inside panels.
Light and dark from the start: `color-scheme:light dark;--card:light-dark(#fff,#171b19)`, and a choice "as the device, light, dark" that is remembered and set before the first paint.
Layout wide: navigation at the left (220 to 240 px, sticky, with accounts or lists beneath), content up to about 1300 px, a grid of 12 columns with panels of DIFFERENT size: one large answer, then 5 and 7, not four small tiles in a row. On phones: a bar at the bottom with 4 entries, the add button in its middle, panels one below the other, `env(safe-area-inset-bottom)`.

## Structure
`index.html`, `app.css`, `data.js` (names, sample data, store, sums), `charts.js`, `app.js` (screens, dialogs, actions).
```js
const store={key:'tally.v1',state:null,
 load(){try{this.state=JSON.parse(localStorage.getItem(this.key))}catch{} this.state??=sample()},
 save(){try{localStorage.setItem(this.key,JSON.stringify(this.state))}catch{toast('No room left on this device. Export your data.')}}};
// every change goes through one door: save, draw, and a way back
function change(words,fn){const was=structuredClone(store.state);fn(store.state);store.save();draw();
 toast(words,()=>{store.state=was;store.save();draw()})}
```
One draw function per screen, screens by the hash so that Back works, event delegation with `data-act`, ids from `crypto.randomUUID()`. Text of people always goes through an escape function before it becomes HTML. Money in whole cents, dates as local `YYYY-MM-DD` made from year, month and day, never `toISOString()`, which shifts the day.

## Everything works
- Add: a dialog with the most important field in focus, sensible defaults, names already used as suggestions that fill in the rest, Enter saves, Escape closes. The same dialog edits. Errors stand in words at the field.
- Delete at once with Undo, never "Are you sure?". Undo for every change costs nothing with the door above.
- Search, filters and sorting for each long list; grouped by day with the sum of the day; tapping a category, a bar or a month leads to the list behind it.
- Going back in time (month before, after) changes every number on the screen, and the text knows the difference between now and then.
- Empty: what will be here and the button that fills it. Nothing matches: a button that clears the filter. First start: 60 to 200 believable entries made by a seeded function relative to today, over several months, with patterns (rent on the 3rd, more eating out on Fridays), and "Clear the sample data" in the settings.
- Export and import as CSV or JSON, with a clear message on what could not be read. Say where the data lives.
- Keys for people at a desk: n for new, / for search, arrows for the month.
- Numbers: `toLocaleString`, tabular figures, a real minus sign, right edges aligned. Dates as people say them: Today, Yesterday, Fri 12 Sep.

## Charts
Each answers a question, named in the panel title. Draw them as SVG at the width they have, so that text keeps its size; redraw on resize.
- A line for a total over time, with a plan or last month as a thin dashed line and the way ahead dashed; bars for amounts per month; bars lying down for a ranking, with the name and the value as text; a donut only for 2 to 4 parts.
- Axis from zero for bars, 3 or 4 fine lines, round steps (1, 2, 2.5, 5), 11 to 12 px labels that never collide, fewer of them on phones. Label the end of a line instead of a legend when there is room.
- Pointer or finger shows the exact values in a small dark box and a thin upright line. Colours differ in light and dark and are told apart without colour: order, labels, dashes. `role="img"` with a sentence that says the result.

## Check
Look at each screen, wide and on the phone, light and dark (`<aureo:look path="index.html"/>`), as someone who uses it on Monday morning. Is the answer there in two seconds? Is anything decoration? Do the sums agree between screens? Is there an empty corner in a panel, a label cut off, a second line in the head of the phone? Then go through the code of each control: add, edit, delete, undo, a sum of 0, a very long name, 1,000 entries, a month without data, the 31st. Make it better and look again.
