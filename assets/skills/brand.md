# Logo, colours and type
A logo that somebody could explain in one sentence, built from exact shapes, with everything needed to use it: files, colours, type and a brand sheet.

## 1. Think
- Write three words for the character and one for what it must not be. Who are the neighbours, and how do they all look? Be different from them on purpose.
- Collect ten things from the name and the subject: objects, letters, movements, times of day. Join two of them: Halfmoon, a bakery that opens at midnight: the croissant is the moon. A letter that is also the thing, an empty space that is a second picture, one cut in a word are ideas too.
- Avoid what everybody has: globes, swooshes, light bulbs, handshakes, gears, hexagons with letters, a leaf for anything green, a rounded square with a gradient and a letter.
- For a request that is open, draw three different ideas, look at them side by side, and finish the strongest. Show the other two when the person may want to choose.

## 2. Draw it as SVG, calculated
Build the mark on a field of 100 × 100 from circles, straight lines and few angles, with one width for all gaps. Calculate the points, never guess curves. Flat colour, no gradients, shadows or thin lines. It must work in black alone. Turn words into paths, so that the file needs no font (a font file as in skill:poster; fontTools comes with aureo add pdf, elsewhere pip install fonttools):
```python
"""Halfmoon, a bakery that opens at midnight: the croissant is the moon."""
import math
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

def words(file, text, size, x=0, y=0, track=0):
    """Words as one path, and where they end. y is the line the letters stand on."""
    font = TTFont(file)
    names, glyphs = font.getBestCmap(), font.getGlyphSet()
    k, pen = size / font["head"].unitsPerEm, SVGPathPen(glyphs, ntos=lambda v: f"{v:.1f}")
    for letter in text:
        glyph = glyphs[names[ord(letter)]]
        glyph.draw(TransformPen(pen, (k, 0, 0, -k, x, y)))
        x += glyph.width * k + track
    return pen.getCommands(), x - track

OUT, IN, FROM = (47, 50, 42), (63, 43, 29.5), (72, 34)      # two circles make the moon, rays from one point cut it

def hit(circle, a):
    """Where the ray from FROM at angle a leaves the circle."""
    dx, dy, fx, fy = math.cos(math.radians(a)), math.sin(math.radians(a)), FROM[0] - circle[0], FROM[1] - circle[1]
    b = fx * dx + fy * dy
    t = -b + math.sqrt(b * b - fx * fx - fy * fy + circle[2] ** 2)
    return FROM[0] + t * dx, FROM[1] + t * dy

def tips():
    """Where the two circles meet, the lower point first."""
    (x0, y0, r0), (x1, y1, r1) = OUT, IN
    d = math.hypot(x1 - x0, y1 - y0)
    a = (r0 ** 2 - r1 ** 2 + d * d) / 2 / d
    h, mx, my = math.sqrt(r0 ** 2 - a * a), x0 + a * (x1 - x0) / d, y0 + a * (y1 - y0) / d
    return sorted([(mx - s * h * (y1 - y0) / d, my + s * h * (x1 - x0) / d) for s in (1, -1)], key=lambda p: -p[1])

def moon(cuts, gap):
    (low, high), p, out = tips(), lambda q: f"{q[0]:.2f} {q[1]:.2f}", ""
    for a, b in zip([None, *cuts], [*cuts, None]):
        first = (low, low) if a is None else (hit(OUT, a + gap), hit(IN, a + gap))
        last = (high, high) if b is None else (hit(OUT, b - gap), hit(IN, b - gap))
        out += f"M{p(first[0])}A{OUT[2]} {OUT[2]} 0 0 1 {p(last[0])}L{p(last[1])}A{IN[2]} {IN[2]} 0 0 0 {p(first[1])}Z"
    return out

FULL, SMALL = moon([118, 150, 182, 212], 3.1), moon([133, 192], 5.5)   # below 32 px: fewer, wider cuts
mark = lambda c, x=0, y=0, size=100, d=FULL: (f'<path transform="translate({x} {y}) scale({size / 100})" d="{d}" fill="{c}" stroke="{c}" stroke-width="2.6" stroke-linejoin="round"/>')
svg = lambda w, h, inside: f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:g} {h:g}">{inside}</svg>'
NIGHT, BUTTER, CRUST, FLOUR = "#1b1f3b", "#f4b860", "#b4541f", "#fbf3e4"
name, end = words("fonts/YoungSerif.ttf", "Halfmoon", 74, 112, 76, -1)
logo = lambda a, b: svg(round(end + 4), 100, mark(a) + f'<path d="{name}" fill="{b}"/>')
files = {"symbol": svg(100, 100, mark(CRUST)), "logo": logo(CRUST, NIGHT), "logo-night": logo(BUTTER, FLOUR), "logo-black": logo("#000", "#000"), "logo-white": logo("#fff", "#fff"),
         "icon": svg(100, 100, f'<rect width="100" height="100" rx="22" fill="{NIGHT}"/>' + mark(BUTTER, 12, 11, 78)),
         "favicon": svg(100, 100, f'<rect width="100" height="100" rx="20" fill="{NIGHT}"/>' + mark(BUTTER, 8, 6, 88, SMALL))}
for n, s in files.items():
    open(n + ".svg", "w", encoding="utf8").write(s)
```
Details that make it professional: the mark is as high as the capitals plus a little, or clearly larger, never almost equal; the gap between mark and name is about the width of one letter; the weight of the strokes in the mark matches that of the letters; round forms stand 1 to 2 percent over the line; centre by eye, not by the frame, as a moon weighs more at its left.

## 3. Colours and type
- One main colour with a reason in the subject, one light and one dark ground, one bright colour used for little. Neutrals lean slightly to the main colour. Name them after things of the subject (Night, Flour, Crust, Butter). Text needs 4.5:1, large marks and controls 3:1; calculate it.
- For a product add green, amber and red for states, and 50 to 900 steps in oklch with even lightness, for light and dark.
- The name in a typeface with the character, texts in a plain one. Pairs: Young Serif and Poppins, Gloock and Poppins, Archivo Black and IBM Plex Sans, DM Serif Display and Barlow, Fraunces and Inter, Space Grotesk and Inter. Change a letter or a joint in the name when that carries the idea.
- One family of corners, one line width for icons, one kind of picture.

## 4. The brand sheet
One HTML page of 1600×2000, made like a poster (skill:poster tells how it becomes PNG and PDF): fields of colour that touch without gaps, not cards on white. In it:
1. the logo large on the main ground, with the idea in one sentence;
2. how the mark is constructed, with its circles as dashed lines, and the free space around it;
3. the logo in one colour on two grounds;
4. the colours as large fields, each with name, hex and use, sizes in the proportion of their use;
5. the typefaces with a real sentence of the brand;
6. three things where it lives, drawn flat in SVG from the subject: a bag, a sign, a card, a van, an app icon, a cup. Put the finished SVG parts on them.

## 5. Look and improve
Put symbol, logo, icon and favicon on one page at 16, 32, 128 and 600 px, on light and dark, and look: <aureo:look path="test.png"/>. Then the sheet.
- Can one see the idea without an explanation? Does it look like something else by accident?
- At 16 px: is it still that shape, or a spot? Then draw a simpler small version.
- Are gaps, ends and weights even? Is something cut off at the frame? Is the mark centred by eye?
- Would it still be good in black on a receipt?
Improve and look again, at least twice.
Hand over: symbol, logo, one-colour, light and dark versions, icon and favicon as SVG, PNG of the icon in 512, the brand sheet as PNG and PDF, and for a website the colours and fonts as CSS variables. Say that a search in the trademark register is still needed before use.
