# Posters, flyers, cards and pictures
For posters, flyers, social posts, banners, infographics, invitations and business cards. The result is a PNG and, for print, a PDF, made from an HTML page of a fixed size.

## Start here: which of the two ways
- **The poster says several things** (tips, rules, steps, health, sport, study, a programme): use the ready layout below, always. Write only the content, no `<style>` and no CSS of your own; a layout of your own takes longer and comes out worse. It puts one photo over the upper half, sets the title as large as it can be, and grows or shrinks everything until exactly one page is full.
- **An event, an advertisement, a party, a picture idea, a social post, a card**: go on with part 1.

## The ready layout
```html
<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Cricket batting tips</title></head>
<body data-accent="#1f7a45">
<section class="poster"><img class="photo" src="photos/drive.jpg" alt="Batter in a wide stance">
<header><p class="kicker">Cricket batting tips</p><h1>Watch it onto the bat</h1><p class="lead">Four habits that turn a mistimed swing into a clean drive.</p></header>
<ul class="tips"><li><b>Stance</b>Feet shoulder-width apart, knees soft, weight on the balls of your feet.</li>
<li><b>Grip</b>Top hand firm, bottom hand loose.</li> (four or six, one or two sentences each)</ul>
<div class="strip"><h2>The 15 minute drill</h2><ol><li><b>Shadow</b>50 slow drives in front of a mirror.</li> (three)</ol></div>
<p class="by">Photo: name of the photographer</p></section></body></html>
```
The photo: `python3 -c "from aureodeck_looks import photo; photo('cricket batsman', 'photos/drive.jpg', tall=True)"`, then look at the choices picture beside it and take the one with one clear subject in its upper half (pick=3). The photographer stands in credits.json beside the photo; never invent a name. The accent is a dark or strong colour of the subject. The title is two to five words that say something, not the name of the subject; that is the kicker. Without a photo: `class="poster plain"`.
Make it: `aureo add pdf`, `python3 -m aureodoc poster.html poster.pdf`, `pdftoppm -png -r 150 -singlefile poster.pdf poster`. `weasyprint` alone does not know this layout and prints the bare photo. Then look at poster.png, and go to part 7. To improve it, change the photo, the title, the words or the accent, never the layout.

## 1. The idea comes first
Write down before any code:
1. **What must be understood in two seconds?** One headline of one to five words. Everything else is small.
2. **Who sees it, where?** On a wall from five metres, on a phone in a feed, in the hand.
3. **The picture idea.** Find two things from the subject that can become one: piano keys are also a skyline, a croissant is also a moon, a coffee stain is also a planet. Write five ideas, throw the first two away (everybody has them), take the one that can be described in one sentence. If the words alone are strong, the type is the picture.
4. **Three to five colours** from the subject, with one that is used for a single thing. Real facts: use only dates, names and prices the person gave. Mark what is missing as [date], or invent it and say so. For an infographic, research the figures (skill:research) and name the sources at the end.

## 2. A direction, not a mixture
| direction | how it is made | fonts |
|---|---|---|
| cut paper, screen print | flat shapes in 4 or 5 colours, no outlines, one shape is two things | Anton + Barlow Condensed |
| photo over everything | one great photo to the edges, darkened behind words, few words | Gloock or DM Serif Display + Poppins |
| only type | huge letters that touch the edges or are cut by them, one colour ground | Archivo Black, Anton, Bowlby One |
| Swiss | strict grid, white, black, one red, large empty space, turned lines | Archivo Black + Poppins |
| warm retro | sand, orange, brown, sun rays, stripes, round letters | Shrikhand or Righteous + Poppins |
| art deco | black, gold, fans of thin lines, symmetry | Limelight or Poiret One + Italiana |
| elegant invitation | much empty paper, thin serif, one drawn branch or monogram | Great Vibes or Italiana + Playfair Display SC |
| technical | dark ground, thin lines, measures, small labels | Space Mono, IBM Plex Mono + Saira Condensed |

Fetch fonts as files beside the page; these paths work. Take two at most:
```
mkdir -p fonts
curl -L -o fonts/Anton.ttf https://raw.githubusercontent.com/google/fonts/main/ofl/anton/Anton-Regular.ttf
curl -L -o fonts/BarlowCondensed.ttf https://raw.githubusercontent.com/google/fonts/main/ofl/barlowcondensed/BarlowCondensed-SemiBold.ttf
```
In the same way: archivoblack/ArchivoBlack-Regular, bebasneue/BebasNeue-Regular, bowlbyone/BowlbyOne-Regular, alfaslabone/AlfaSlabOne-Regular, barlowcondensed/BarlowCondensed-SemiBold, sairacondensed/SairaCondensed-Bold, poppins/Poppins-Medium, poppins/Poppins-Bold, dmserifdisplay/DMSerifDisplay-Regular, gloock/Gloock-Regular, youngserif/YoungSerif-Regular, abrilfatface/AbrilFatface-Regular, playfairdisplaysc/PlayfairDisplaySC-Regular, italiana/Italiana-Regular, greatvibes/GreatVibes-Regular, pacifico/Pacifico-Regular, shrikhand/Shrikhand-Regular, righteous/Righteous-Regular, limelight/Limelight-Regular, monoton/Monoton-Regular, poiretone/PoiretOne-Regular, staatliches/Staatliches-Regular, spacemono/SpaceMono-Regular, ibmplexmono/IBMPlexMono-Regular. For other scripts use a Noto font of that script.

## 3. Sizes in pixels at 96 per inch
Post 1080×1350, square 1080×1080, story 1080×1920 (keep 250 free at top and bottom), link card 1200×630, video thumbnail 1280×720, banner 1500×500, A5 559×794, A4 794×1123, A3 1123×1587, A2 1587×2245, US Letter 816×1056, business card 85×55 mm (321×208), folded card or invitation 148×105 mm (559×397), infographic 1080 wide and as long as its content.
For a printer add 3 mm on each side (11 px), let the ground run into it, and keep words 5 mm away from the cut.

## 4. Composition
- The headline takes a third to half of the surface. Then a clear step down: each level at least 1.8 times the next. Three sizes are enough.
- One large form that runs out of the frame is better than many small ones in the middle. Let headline and picture touch or overlap once, on purpose.
- Margins 6 to 8 percent of the width, the same on all sides. Everything stands on two or three common edges. Dates, place and price stand together in one block; the call to act last.
- Large letters: line-height 0.86 to 1, letter-spacing slightly below 0. Small capitals: letter-spacing 3 to 6 px. Never stretch letters.
- Text over a picture needs 4.5:1: lay a gradient of the picture's own dark colour under it.
- Leave out: glows, gradients from purple to blue, confetti, emoji, clip art, frames in frames, five icons in a row, words such as "Join us for an unforgettable experience".

## 5. Make it
Draw with a Python script that writes the page: loops give rich, exact drawings (windows, rays, waves, stars, keys) that nobody would write by hand. A complete example; learn the method, find your own idea:
```python
"""Blue Hour, five nights of jazz: the keys of a piano are the skyline, a record is the moon."""
import random
W, H, luck = 1587, 2245, random.Random(11)
NIGHT, BLUE, CREAM, GOLD, INK = "#0d1a3a", "#17306b", "#f6e9cf", "#f2b33d", "#070d20"
art = []
box = lambda x, y, w, h, c: art.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" fill="{c}"/>')
disc = lambda x, y, r, c, more="": art.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}" {more}/>')
for r, c in ((1010, "#10204a"), (800, "#132a5c"), (600, BLUE), (430, GOLD)): disc(1010, 800, r, c)
for r in range(200, 420, 15): disc(1010, 800, r, "none", 'stroke="#dc9a26" stroke-width="2"')
disc(1010, 800, 150, "#d8432b"); disc(1010, 800, 20, NIGHT)
tops, w, ground = [1300, 1180, 1390, 1160, 1240, 1420, 1330, 1450, 1270, 1385, 1150, 1310, 1210, 1400], W / 14, 1890
for n, top in enumerate(tops):                                   # white keys: houses
    box(n * w + 3, top, w - 6, ground - top, CREAM); box(n * w + 3, top, 14, ground - top, "#dccbaa")
for n in range(13):                                              # black keys: towers with lights
    if n % 7 in (2, 6): continue
    x, top = (n + 1) * w - w * 0.31, min(tops[n], tops[n + 1]) - 70 - luck.randrange(90)
    box(x, top, w * 0.62, 1640 - top, INK)
    for y in range(top + 34, 1600, 40):
        for c in range(3):
            if luck.random() < 0.42: box(x + 11 + c * 17, y, 9, 20, GOLD)
box(0, ground, W, H - ground, INK)
page = f'''<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Blue Hour</title><style>
@font-face {{ font-family: Anton; src: url(fonts/Anton.ttf); }} @font-face {{ font-family: Condensed; src: url(fonts/BarlowCondensed.ttf); }}
@page {{ size: {W}px {H}px; margin: 0; }}
* {{ box-sizing: border-box; margin: 0; }}
body {{ width: {W}px; height: {H}px; position: relative; overflow: hidden; background: {NIGHT}; color: {CREAM}; font: 44px/1.17 Condensed, sans-serif; }}
.at {{ position: absolute; }}
h1 {{ font: 400 432px/0.9 Anton, sans-serif; letter-spacing: -4px; text-transform: uppercase; }}
.date {{ font: 400 132px/1 Anton, sans-serif; color: {GOLD}; }}
</style></head><body><svg class="at" style="left:0;top:0" width="{W}" height="{H}" viewBox="0 0 {W} {H}">{"".join(art)}</svg>
<p class="at" style="left:100px;top:78px;letter-spacing:6px">THE CELLAR PRESENTS</p><h1 class="at" style="left:96px;top:154px">Blue<br>Hour</h1>
<p class="at" style="left:100px;top:1934px">Tue 4 &nbsp; Ines Marlo Trio<br>Wed 5 &nbsp; Low Tide Quartet<br>Thu 6 &nbsp; Odell Baker, solo piano</p>
<div class="at" style="right:100px;top:1930px;text-align:right"><p class="date">4–8 March</p><p style="margin-top:16px">Doors 20:00, 14 Harbour Lane</p></div></body></html>'''
open("poster.html", "w", encoding="utf8").write(page)
```
Turn it into files:
- On the phone: `aureo add pdf`, then `weasyprint poster.html poster.pdf` and `pdftoppm -png -r 96 -singlefile poster.pdf poster` (-r 192 for twice as sharp, -r 300 for print).
- On Windows: msedge.exe --headless --disable-gpu --hide-scrollbars --window-size=1587,2245 --force-device-scale-factor=1 --screenshot="FULL PATH\poster.png" "FULL PATH\poster.html" and the same with --no-pdf-header-footer --print-to-pdf="FULL PATH\poster.pdf". Width and height are those of the page.

What works in both: absolute places, flexbox, SVG with paths, circles, gradients, clip-path and patterns, background gradients, transform, opacity, border-radius. Leave out CSS grid, JavaScript, filter, backdrop-filter, blend modes, text-stroke and box-shadow: on the phone they are missing. Draw a shadow as a shape, and make grain, blur and duotone in the picture itself:
```python
from PIL import Image, ImageOps
from aureodeck_looks import photo                     # supplied by the app: a free photo with its credit
photo("milky way", "photos/sky.jpg", tall=True)     # then look at photos/choices-milky-way-tall.png; pick=4 takes another
grey = ImageOps.autocontrast(ImageOps.fit(Image.open("photos/sky.jpg").convert("L"), (1080, 1350)))
two = ImageOps.colorize(grey, "#1b1f3b", "#f4b860", mid="#b4541f")                     # duotone
grain = Image.effect_noise(two.size, 46).convert("RGB")
Image.blend(two, grain, 0.09).save("photos/sky-duo.jpg", quality=90)                    # with paper grain
```
Name the photographer in small type at the edge, as credits.json beside the photo tells it.

## 6. Kinds
- **Infographic:** one question as the title, one picture idea that carries all the facts (the depth of the sea as one long scale, a day as a clock), true proportions, six to ten facts with a large figure and one sentence each, sources at the end. Leave no field empty for more than a third of a screen.
- **Social post:** readable at 400 px wide: headline at least 90 px, smallest text 28 px. A series shares its grid and colours, and changes the picture.
- **Business card:** both sides. Front: the mark or name, large, on colour. Back: name, role, two or three contacts at 7.5 to 9 pt, wide margins. PDF with two pages of 91×61 mm, cut included.
- **Invitation:** names or occasion large, date in words, place, answer until when. Paper colour #fbf7ef rather than white, one drawn motif, a thin script only for the names.
- **Flyer:** as a poster, and a second page with details in two columns.

## 7. Look and improve
Look at it: <aureo:look path="poster.png"/>. Then shrink it to 200 px wide and look again: is the headline still readable, the idea still clear? Judge severely:
- Would someone stop for it? Is there one idea, or only decoration?
- Is something cut off, touching by accident, or close to the edge? Are the distances equal? Do letters collide between lines?
- Is a third of it empty by accident, or crowded? Is the smallest text large enough where it will hang?
- Are all dates, weekdays and names right?
Improve at least two things, render, look again. Often: headline larger, fewer words, stronger cut, one colour less.
Hand over the PNG, the PDF for print, and the HTML.
