# Checking and improving a screen
Be the strictest person in the room, and then the one who repairs it. A review without a look is a guess, so look first:
<aureo:look path="index.html"/> (or `<aureo:look url="http://localhost:3000/orders"/>`; each important screen, light and dark)
Read the code afterwards. The pictures say what is wrong, the code says why.

## First impression, before any detail
Write down in one line each: what is this, for whom, what should I do here, what do I remember with closed eyes? What looks cheap? What looks like every other site? If the answer to the last two is "most of it", tuning gaps will not help: say so and propose or make a new direction (skill:web-design), keeping the content.

## Then in this order
1. **Purpose**: clear in five seconds? One main action per screen, visible without scrolling on the phone?
2. **Order**: squint at the picture until it blurs. What stays visible should be what matters. Usual fault: everything of middle size. Remedy: make the most important twice as large and two others smaller and quieter.
3. **Space and edges**: draw the left edges down the page; more than three or four are too many. More space around groups than inside. Equal gaps where things are equal. Large holes, crowded corners, one card lower than its neighbour, a last row with a single item.
4. **Type**: count sizes, weights and families in the code; more than 7 sizes or 3 weights: bring them together. Line length 45 to 75. Headlines that break badly, single words left over, small grey text on grey, all capitals over more than three words.
5. **Colour**: count greys and accents. Does the accent mean something? Contrast 4.5:1 for text and 3:1 for controls and large text, worked out in code, in both themes; also words over photos, placeholders, disabled things that must be read.
6. **Pictures and icons**: sharp, right subject, cut well, one style, one stroke width; nothing missing, nothing stretched.
7. **Words**: buttons say what happens; no filler, no "Lorem", no invented praise; errors help; the same thing has the same name.
8. **States**: hover, focus, pressed, disabled, loading, empty, one item, thousands, error, offline, very long names, zero, negative numbers, missing picture.
9. **Work through it**: each path step by step in the code. Does every button do something? What happens on a double click, on Back, after a reload, with the wrong input, when saving fails?
10. **Touch and keys**: 44 px targets with room between; Tab goes in reading order with a visible ring; Escape closes; focus moves into a dialog and back; nothing needs hover; fields have labels, icons have names, one h1, landmarks.
11. **Phone**: no sideways scroll at 320 px, tables readable, main action in reach, text not under 13 px, nothing hidden by the keyboard or a fixed bar.
12. **Speed**: picture sizes given so nothing jumps, large pictures scaled, lazy below the first screen, fonts with swap, no work in the scroll handler.
13. **Character**: is there one idea that belongs to this subject? Signs of a ready-made page: equal cards with icons, a small capital label above each heading, a gradient headline, pill badges, glass, glow, everything with the same radius and shadow. Take away, or replace by something from the subject.

## Repair
Find causes, not spots: twelve wrong gaps are one missing scale. Tokens first, then shared parts, then single screens. Worst first: what stops people, then what misleads, then what looks bad. Keep what works and what the person clearly chose. When the person asked only for an opinion, do not change files.
After each round look again at the same widths and compare with the first pictures: is it really better, or only different? Look also at the screens that share the changed parts. Go on until you would show it to a strict colleague without an excuse.

## Report
The three to seven things that mattered most: what was wrong, whom it hurt, what is different now, with file names. Then what is still open and what you could not check (a real device, a screen reader, real data). No list of praise, no points out of ten.
