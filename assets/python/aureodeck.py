"""PowerPoint files with the look of a design studio, from titles, texts, numbers and pictures.

    from aureodeck import Deck, photo
    photo("electric bus city", "photos/bus.jpg")              # a free photo with its credit
    d = Deck("buses.pptx", look="editorial")                  # accent="#1f6f54" changes the main colour
    d.cover("The quiet bus", "Why the city should switch", picture="photos/bus.jpg", footer="City council")
    d.kpis("Diesel is a small fleet with a large footprint", [("0.5%", "of vehicles"), ("20%", "of emissions")])
    d.save()

Looks: studio, editorial, bold, tech, organic, swiss, playful, luxe.
Slides: cover, agenda, section, statement, number, kpis, points, cards, steps, timeline, roadmap, matrix,
compare, chart, table, quote, team, photo, split, gallery, picture, sources, closing. blank(title) gives an
empty slide in the look; text, box, icon, line, place and art draw on it. Everything stays editable.
save() checks every slide; check("any.pptx") does the same for a file made without this module.
"""

import io
import re
import sys
from collections import namedtuple
from pathlib import Path

try:
    from lxml import etree
    from PIL import Image, ImageOps
    from pptx import Presentation
    from pptx.chart.data import CategoryChartData
    from pptx.dml.color import RGBColor
    from pptx.enum.chart import XL_CHART_TYPE, XL_LABEL_POSITION, XL_LEGEND_POSITION, XL_MARKER_STYLE
    from pptx.enum.shapes import MSO_SHAPE
    from pptx.enum.text import MSO_ANCHOR, PP_ALIGN
    from pptx.oxml import parse_xml
    from pptx.util import Emu, Inches, Pt
except ImportError as missing:
    sys.exit(f"aureodeck needs python-pptx ({missing}). In the app: aureo add office. Elsewhere: pip install python-pptx")

import aureodeck_looks as looks
from aureoease import easy
from aureodeck_looks import HIGH, LOOKS, SAME, TALL, WIDE, apart, credit, mix, photo, rgb, until

EDGE, GAP, FOOT = 0.75, 0.3, 6.78  # The margin, the room between boxes, and where content ends.
ROOM = WIDE - 2 * EDGE
WHITE, BLACK = (255, 255, 255), (17, 20, 24)
A = "http://schemas.openxmlformats.org/drawingml/2006/main"
P = "http://schemas.openxmlformats.org/presentationml/2006/main"
KINDS = {"bar": "BAR_CLUSTERED", "column": "COLUMN_CLUSTERED", "line": "LINE", "pie": "PIE", "doughnut": "DOUGHNUT",
         "stacked": "COLUMN_STACKED", "stackedbar": "BAR_STACKED", "area": "AREA"}
ALIGN = {"left": PP_ALIGN.LEFT, "center": PP_ALIGN.CENTER, "right": PP_ALIGN.RIGHT}
ANCHOR = {"top": MSO_ANCHOR.TOP, "middle": MSO_ANCHOR.MIDDLE, "bottom": MSO_ANCHOR.BOTTOM}


def bare(words):
    """Words without the marks of a search, "[3]": a slide names its source in its own line."""
    return re.sub(r"\s*\[\d{1,3}(?:\s*[,\u2013-]\s*\d{1,3})*\](?!\()", "", words) if isinstance(words, str) else words


class Row(namedtuple("Row", "words size colour kind bold after italic", defaults=(None, "body", None, 0, False))):
    """A paragraph: kind is head, body or label; after is the room below in points."""

    __slots__ = ()

    def __new__(cls, words, *rest, **more):
        return super().__new__(cls, bare(words), *rest, **more)


def hexed(colour):
    return "%02X%02X%02X" % tuple(colour)


def _parts(item):
    """A point as heading, text and icon or picture; a plain one is only a heading."""
    if isinstance(item, (list, tuple)):
        return (*[bare(str(x)) for x in item], "", "", "")[:3]
    return bare(str(item)), "", ""


@easy
class Deck:
    def __init__(self, file, accent=None, look="studio", font=None, name=""):
        look = SAME.get(look, look)
        if look not in LOOKS:
            sys.exit(f"aureodeck: there is no look {look}; there are {', '.join(LOOKS)}")
        self.file, self.look, self.l, self.name = Path(file), look, dict(LOOKS[look]), name
        if font:
            self.l.update(head=font, body=font)
        tone = {k: rgb(self.l[k]) for k in ("paper", "card", "text", "soft", "accent", "second", "third", "deep")}
        if accent:
            main = rgb(accent)
            near = lambda c: sum(abs(a - b) for a, b in zip(c, main)) < 130
            tone["second"] = looks.turned(main, 0.45) if near(tone["second"]) else tone["second"]
            tone["third"] = looks.turned(main, 0.14, 1.2) if near(tone["third"]) else tone["third"]
            if look in ("studio", "organic"):
                tone["deep"] = until(mix(main, (8, 12, 18), 0.62), WHITE, 9)
            tone.update({"accent": main, **({"deep": main} if look == "swiss" else {})})
        tone["fill"] = tone["accent"]
        self.tone = tone
        self.paper, self.card, self.text_, self.soft, self.deep = (tone[k] for k in ("paper", "card", "text", "soft", "deep"))
        self.fill, self.second, self.third = tone["fill"], tone["second"], tone["third"]
        self.ink = until(self.fill, self.paper, 4.6)  # The main colour for words.
        self.rule = mix(self.paper, self.text_, 0.17)
        steps = [self.fill, self.second, self.third, mix(self.fill, self.text_, 0.45), mix(self.second, self.paper, 0.45), self.soft]
        self.shades = [until(c, self.paper, 1.6) for c in steps]
        self.wanted, self.used, self.forms, self.faults, self.part, self.parts = [], [], [], [], "", 0
        self.show, self.area = Presentation(), (EDGE, 1.9, ROOM, FOOT - 1.9)
        self._ready()

    # The file

    def _ready(self):
        """Wide slides, and a theme with these colours and fonts, so that new slides match."""
        show = self.show
        by = Inches(WIDE) / show.slide_width
        show.slide_width, show.slide_height = Inches(WIDE), Inches(HIGH)
        master = show.slide_master
        for layout in [master, *show.slide_layouts]:
            for shape in layout.placeholders:
                if shape._element.spPr.find(".//{*}xfrm") is not None:
                    left, wide = shape.left, shape.width
                    shape.left, shape.width = round(left * by), round(wide * by)
        part = next(r.target_part for r in master.part.rels.values() if r.reltype.endswith("/theme"))
        tree = etree.fromstring(part.blob)
        colours = {"dk1": self.text_, "lt1": self.paper, "dk2": self.deep, "lt2": self.card,
                   **{f"accent{n + 1}": c for n, c in enumerate(self.shades)}, "hlink": self.ink, "folHlink": self.soft}
        for key, colour in colours.items():
            place = tree.find(f".//{{{A}}}clrScheme/{{{A}}}{key}")
            for kid in list(place):
                place.remove(kid)
            etree.SubElement(place, f"{{{A}}}srgbClr").set("val", hexed(colour))
        for kind, font in (("majorFont", self.l["head"]), ("minorFont", self.l["body"])):
            tree.find(f".//{{{A}}}{kind}/{{{A}}}latin").set("typeface", font)
        part._blob = etree.tostring(tree, xml_declaration=True, encoding="UTF-8", standalone=True)

    def _slide(self, form, title, notes, ground=None):
        slide = self.show.slides.add_slide(self.show.slide_layouts[5])
        slide.background.fill.solid()
        slide.background.fill.fore_color.rgb = RGBColor(*(ground or self.paper))
        if notes:
            slide.notes_slide.notes_text_frame.text = str(notes)
        slide._element.append(parse_xml(f'<p:transition xmlns:p="{P}" spd="med"><p:fade/></p:transition>'))
        self.ground, self.now = ground or self.paper, str(title)[:44]
        self.forms.append(form)
        return slide

    def _fault(self, words):
        self.faults.append(f"slide {len(self.show.slides)} \"{self.now}\": {words}")

    def on(self, ground, strong=4.1):
        """The colour for words on this ground."""
        best = max((WHITE, self.text_, self.paper, BLACK), key=lambda c: apart(c, ground))
        return next((c for c in (WHITE, self.text_, self.paper) if apart(c, ground) >= strong), best)

    def pale(self, colour, ground, part):
        """The colour, quieter on its ground, as far as it can still be read."""
        while part > 0.02 and apart(mix(colour, ground, part), ground) < 4.6:
            part *= 0.7
        return mix(colour, ground, part) if part > 0.02 else colour

    # Words

    def _type(self, row):
        """Font, bold, distance of letters and of lines of a paragraph."""
        font = self.l[row.kind if row.kind in ("head", "label") else "body"]
        bold = row.bold if row.bold is not None else (self.l["heavy"] if row.kind == "head" else row.kind == "label" and font not in ("Arial Black", "Georgia"))
        track = self.l["track"] * row.size / 34 if row.kind == "head" else 1.1 if row.kind == "label" and self.look != "editorial" else 0
        high = TALL.get(font, 1.17)
        return font, bold, track, (1.24 if row.kind != "head" else 1.2 if high > 1.3 else 1.1) / high

    def tall(self, rows, wide):
        """Inches that paragraphs take in that width."""
        out = 0
        for row in rows:
            font, bold, track, line = self._type(row)
            words = str(row.words).replace("**", "")
            words = words.upper() if row.kind == "label" and self.look != "editorial" else words
            strong = "".join(str(row.words).split("**")[1::2])  # Strong words are wider, and the last two stay together.
            more = looks.runs(strong, row.size, font, True) - looks.runs(strong, row.size, font) + wide * 0.02 if strong else 0
            out += looks.lines(words, row.size, wide - more, font, bold, track) * row.size * max(1.17, TALL.get(font, 1.17)) * line / 72 + row.after / 72
        return out

    def fit(self, make, wide, high, sizes, what="too many words, shorten or split them", most=9):
        """The largest size at which the paragraphs of make(size) fit, a title in no more than so many lines."""
        for size in sizes:
            rows = make(size)
            if most < 9 and size > 36 and any(looks.lines(r.words, r.size, wide, *self._type(r)[:3]) > most for r in rows if r.kind == "head"):
                continue
            whole = all(looks.runs(w, r.size, self._type(r)[0], self._type(r)[1], self._type(r)[2]) <= wide for r in rows for w in str(r.words).split())
            if whole and self.tall(rows, wide) <= high:
                return size
        self._fault(what)
        return sizes[-1]

    def _fill(self, frame, rows, align="left", anchor="top"):
        frame.word_wrap, frame.vertical_anchor = True, ANCHOR[anchor]
        frame.margin_left = frame.margin_right = frame.margin_top = frame.margin_bottom = 0
        for n, row in enumerate(rows):
            p = frame.paragraphs[0] if n == 0 else frame.add_paragraph()
            font, bold, track, line = self._type(row)
            p.alignment, p.space_after, p.space_before, p.line_spacing = ALIGN[align], Pt(row.after), Pt(0), round(line, 3)
            for k, one in enumerate(str(row.words).split("\n")):
                if k:
                    p.add_line_break()
                if row.kind != "label" and row.size < 30 and len(one.split()) > 4:  # The last word of a paragraph never stands alone on its line.
                    one = re.sub(r"(?<=\S\s)(\S{1,6}) (\S{1,9})$", "\\1\u00a0\\2", one)
                for m, piece in enumerate(one.split("**")):  # **strong** words
                    if not piece:
                        continue
                    run = p.add_run()
                    run.text = piece.upper() if row.kind == "label" and self.look != "editorial" else piece
                    run.font.size, run.font.bold, run.font.name = Pt(row.size), bool(bold or m % 2), font
                    run.font.italic = True if row.italic or row.kind == "label" and self.look == "editorial" else None
                    run.font.color.rgb = RGBColor(*(row.colour or self.on(self.ground)))
                    if track:
                        run._r.get_or_add_rPr().set("spc", str(round(track * 100)))

    def text(self, slide, words, x, y, w, h=None, size=18, colour=None, kind="body", bold=None, align="left", anchor="top", italic=False):
        """Words at a place in inches: a string, or a list of Row."""
        rows = [Row(words, size, colour, kind, bold, 0, italic)] if isinstance(words, (str, int, float)) else list(words)
        h = self.tall(rows, w) if h is None else h
        box = slide.shapes.add_textbox(Inches(x), Inches(y), Inches(w), Inches(h))
        self._fill(box.text_frame, rows, align, anchor)
        return box

    def _even(self, row, w):
        """The smallest width with as many lines, so that no last word stands alone."""
        count = lambda v: looks.lines(row.words, row.size, v, *self._type(row)[:3])
        most, now = count(w), w
        word = max((looks.runs(t, row.size, *self._type(row)[:3]) for t in str(row.words).split()), default=0) * 1.02
        while most > 1 and now * 0.97 > max(word, w * 0.5) and count(now * 0.97) == most:
            now *= 0.97
        return min(w, now * 1.035) if most > 1 else w

    def _head(self, slide, rows, x, y, w, h, align="left", anchor="top"):
        """The words of the title, in the place that PowerPoint knows as the title."""
        first, rows = rows[0], list(rows)
        parts = str(first.words).split(": ")
        if len(parts) == 2 and looks.lines(first.words, first.size, w, *self._type(first)[:3]) == 2 and all(looks.runs(t + ":", first.size, *self._type(first)[:3]) <= w * 0.97 for t in parts):
            rows[0] = first = first._replace(words=":\n".join(parts))  # A title of two halves breaks between them.
        even = self._even(first, w)
        x, w = x + (w - even) / 2 if align == "center" else x, even
        shape = slide.shapes.title
        shape.left, shape.top, shape.width, shape.height = Inches(x), Inches(y), Inches(w), Inches(h)
        self._fill(shape.text_frame, rows, align, anchor)
        slide.shapes._spTree.append(shape._element)  # Above what was drawn before it.

    # Figures

    def box(self, slide, x, y, w, h, colour=None, round=0, edge=None, thick=1.0, kind=None, clear=None):
        """A filled or framed box; round in inches; clear from 0 to 1 lets what is below shine through."""
        kind = kind or (MSO_SHAPE.ROUNDED_RECTANGLE if round else MSO_SHAPE.RECTANGLE)
        shape = slide.shapes.add_shape(kind, Inches(x), Inches(y), Inches(w), Inches(h))
        if kind == MSO_SHAPE.ROUNDED_RECTANGLE:
            shape.adjustments[0] = min(0.5, round / min(w, h))
        style = shape._element.find("{*}style")  # Nothing of the shadows and shine the old theme brings.
        if style is not None:
            shape._element.remove(style)
        if colour is None:
            shape.fill.background()
        else:
            shape.fill.solid()
            shape.fill.fore_color.rgb = RGBColor(*colour)
            if clear:
                shape._element.spPr.find(f".//{{{A}}}solidFill/{{{A}}}srgbClr").append(parse_xml(f'<a:alpha xmlns:a="{A}" val="{int((1 - clear) * 100000)}"/>'))
        if edge:
            shape.line.color.rgb, shape.line.width = RGBColor(*edge), Pt(thick)
        else:
            shape.line.fill.background()
        return shape

    def oval(self, slide, x, y, w, h=None, colour=None, **more):
        return self.box(slide, x, y, w, h or w, colour, kind=MSO_SHAPE.OVAL, **more)

    def line(self, slide, x, y, w, h=0, colour=None, thick=1.0, dash=False, arrow=False):
        line = slide.shapes.add_connector(1, Inches(x), Inches(y), Inches(x + w), Inches(y + h))
        line.line.color.rgb, line.line.width = RGBColor(*(colour or self.rule)), Pt(thick)
        own, style = line.line._get_or_add_ln(), line._element.find("{*}style")
        if style is not None:
            line._element.remove(style)
        if dash:
            own.append(parse_xml(f'<a:prstDash xmlns:a="{A}" val="dash"/>'))
        if arrow:
            own.append(parse_xml(f'<a:tailEnd xmlns:a="{A}" type="triangle"/>'))
        return line

    def shade(self, slide, x, y, w, h, colour, start, end, angle=0):
        """A colour that goes from one strength to another, for words over a picture. 0: left to right, 90: down."""
        shape = self.box(slide, x, y, w, h, colour)
        stop = lambda at, a: f'<a:gs pos="{at}"><a:srgbClr val="{hexed(colour)}"><a:alpha val="{int(a * 100000)}"/></a:srgbClr></a:gs>'
        own = parse_xml(f'<a:gradFill xmlns:a="{A}" rotWithShape="1"><a:gsLst>{stop(0, start)}{stop(100000, end)}</a:gsLst><a:lin ang="{angle * 60000}" scaled="0"/></a:gradFill>')
        old = shape._element.spPr.find(f"{{{A}}}solidFill")
        old.getparent().replace(old, own)
        shape.name = "Shade"
        return shape

    def _drawn(self, slide, steps, x, y, w, h, wide, high, colour=None, stroke=None, thick=1.5, name="Drawing"):
        """A figure of its own shape from moves on a field of wide by high."""
        grain = 1000
        spot = lambda p: f'<a:pt x="{round(p[0] * grain)}" y="{round(p[1] * grain)}"/>'
        tags = {"M": "moveTo", "L": "lnTo", "C": "cubicBezTo"}
        inside = "".join("<a:close/>" if k == "Z" else f"<a:{tags[k]}>{''.join(map(spot, pts))}</a:{tags[k]}>" for k, pts in steps)
        paint = f'<a:solidFill><a:srgbClr val="{hexed(colour)}"/></a:solidFill>' if colour else "<a:noFill/>"
        frame = f'<a:ln w="{int(thick * 12700)}" cap="rnd"><a:solidFill><a:srgbClr val="{hexed(stroke)}"/></a:solidFill><a:round/></a:ln>' if stroke else "<a:ln><a:noFill/></a:ln>"
        n = slide.shapes._next_shape_id
        e = lambda v: int(v * 914400)
        slide.shapes._spTree.append(parse_xml(
            f'<p:sp xmlns:p="{P}" xmlns:a="{A}"><p:nvSpPr><p:cNvPr id="{n}" name="{name} {n}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>'
            f'<a:xfrm><a:off x="{e(x)}" y="{e(y)}"/><a:ext cx="{e(w)}" cy="{e(h)}"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/>'
            f'<a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="{round(wide * grain)}" h="{round(high * grain)}">{inside}</a:path></a:pathLst></a:custGeom>'
            f'{paint}{frame}</p:spPr></p:sp>'))

    def icon(self, slide, name, x, y, size=0.6, colour=None, thick=None):
        """An icon as lines that can be recoloured; its name is one of the app's icons, such as bus, leaf, zap."""
        steps = looks.icon(name)
        if steps is None:
            return self._fault(f"there is no icon {name}")
        self._drawn(slide, steps, x, y, size, size, 24, 24, None, colour or self.ink, thick or max(1.25, size * 3.1), "Icon")

    def art(self, slide, x=0, y=0, w=WIDE, h=HIGH, seed=None):
        """A drawing of the look that fills a field; another seed gives another one."""
        for colour, figures in looks.art(self.look, x, y, w, h, self.tone, len(self.forms) if seed is None else seed):
            left, top = min(p[0] for f in figures for p in f), min(p[1] for f in figures for p in f)
            wide, high = max(p[0] for f in figures for p in f) - left, max(p[1] for f in figures for p in f) - top
            steps = [s for f in figures for s in [("M", [(f[0][0] - left, f[0][1] - top)]), *(("L", [(a - left, b - top)]) for a, b in f[1:]), ("Z", [])]]
            self._drawn(slide, steps, left, top, max(wide, 0.01), max(high, 0.01), max(wide, 0.01), max(high, 0.01), colour, name="Art")

    def place(self, slide, file, x, y, w, h, shape="rect", whole=False, about=""):
        """A picture that fills its place, cut around its middle, or shown whole. Without a file: a drawing."""
        file, side = file if isinstance(file, tuple) else (file, "")  # ("photo.jpg", "right") keeps its right side.
        if not file or not Path(file).is_file():
            if file and str(file) not in self.wanted:
                self.wanted.append(str(file))
            self.art(slide, x, y, w, h)
            return None
        self.used.append(str(file))
        with Image.open(file) as opened:
            picture = ImageOps.exif_transpose(opened)
            ratio = picture.width / picture.height
            if whole:
                small = min(w / ratio, h)
                x, y, w, h = x + (w - small * ratio) / 2, y + (h - small) / 2, small * ratio, small
            photo_like = str(file).lower().endswith((".jpg", ".jpeg", ".webp"))
            if whole and not photo_like:
                source = str(file)
            else:
                size = (min(2000, int(w * 170)), int(min(2000, int(w * 170)) * h / w))
                source = io.BytesIO()
                fitted = ImageOps.fit(picture.convert("RGBA" if not photo_like else "RGB"), size, Image.LANCZOS, centering=({"left": 0.0, "right": 1.0}.get(side, 0.5), {"top": 0.0, "bottom": 1.0}.get(side, 0.5)))
                fitted.save(source, "JPEG" if photo_like else "PNG", quality=88)
        if self.look in ("bold", "swiss", "editorial", "luxe") and shape == "round":
            shape = "rect"
        added = slide.shapes.add_picture(source, Inches(x), Inches(y), Inches(w), Inches(h))
        added._element.nvPicPr.cNvPr.set("descr", about or re.sub(r"[-_\d]+", " ", Path(file).stem).strip())
        if shape != "rect":
            added.auto_shape_type = MSO_SHAPE.OVAL if shape == "oval" else MSO_SHAPE.ROUNDED_RECTANGLE
            if shape == "round":
                added._element.spPr.find(f".//{{{A}}}avLst").append(parse_xml(f'<a:gd xmlns:a="{A}" name="adj" fmla="val {int(min(0.2, 0.22 / min(w, h)) * 100000)}"/>'))
        return added

    def chip(self, slide, name, x, y, size=0.62, colour=None):
        """An icon, or up to three letters, on a small figure of the main colour."""
        colour = colour or self.fill
        if self.look in ("editorial", "luxe", "swiss"):
            drawn = looks.icon(name) is not None
            return self.icon(slide, name, x, y, size * 0.8, self.ink) if drawn else self.text(slide, name, x, y, size * 1.6, size, 26, self.ink, "head")
        shape = self.box(slide, x, y, size, size, colour, round=0 if self.look == "bold" else size * (0.5 if self.look in ("playful", "organic") else 0.24))
        over = self.on(colour, 3.2)
        if looks.icon(name) is not None:
            self.icon(slide, name, x + size * 0.23, y + size * 0.23, size * 0.54, over)
        else:
            self._fill(shape.text_frame, [Row(name, round(size * 25), over, "head")], "center", "middle")

    # The frame of a slide

    def _titled(self, form, title, kicker, notes, side=False):
        slide, look = self._slide(form, title, notes), self.look
        kicker, count, middle = (kicker or self.part).strip(), len(self.show.slides), self.l["title"] == "middle"
        side = side and self.l["title"] == "side"
        wide, x, top = 3.5 if side else ROOM, EDGE, 0.62
        align = "center" if middle else "left"
        if look == "bold":
            colour = [self.fill, self.second, self.third][count % 3]
            self.box(slide, 0, 0, 0.32, HIGH, colour)
            self.box(slide, 0, 0, 0.32, 1.1, self.text_)
        elif look == "swiss":
            self.box(slide, EDGE, 0.42, ROOM, 0.07, self.text_)
            top = 0.72
        elif look == "luxe":
            self.box(slide, 0.2, 0.2, WIDE - 0.4, HIGH - 0.4, None, edge=mix(self.paper, self.fill, 0.55), thick=0.75)
        elif look == "organic":
            self._corner(slide, looks.blob(WIDE - 0.1, 0.0, 1.25, looks.random.Random(count)), mix(self.paper, self.fill, 0.2))
        elif look == "playful":
            luck = looks.random.Random(count)
            self._corner(slide, looks.blob(WIDE - 0.2, 0.1, 1.0, luck), [self.third, self.second, self.fill][count % 3])
            self._corner(slide, looks.blob(0.0, HIGH, 0.52, luck), mix([self.second, self.fill, self.third][count % 3], self.paper, 0.35))
        elif look == "studio":
            self._corner(slide, looks.ring(WIDE, 0, 1.0, 0.62), mix(self.paper, self.fill, 0.22))
            self._corner(slide, looks.ring(WIDE, 0, 0.42), self.second)
        room = wide - (1.0 if look in ("studio", "organic", "playful") else 0)
        if look == "editorial":
            self.line(slide, EDGE, 0.98, ROOM, colour=self.text_, thick=0.75)
            self.text(slide, kicker or self.name or " ", EDGE, 0.6, 8, 0.3, 13, self.soft, "label")
            self.text(slide, str(count), WIDE - EDGE - 1, 0.6, 1, 0.3, 13, self.soft, "label", align="right")
            top = 1.22
        elif kicker:
            label = f"{count:02d} / {kicker}" if look == "tech" else kicker
            self.text(slide, label, x, top, wide, 0.26, 12, self.ink, "label", align=align)
            top += 0.36
        make = lambda s: [Row(title, s, self.text_, "head")]
        size = self.fit(make, room, 3.6 if side else 1.12, (30, 28, 26, 24, 22) if side else (36, 34, 32, 30, 28, 26, 24, 22), "the title is too long")
        high = self.tall(make(size), room)
        self._head(slide, make(size), x if not middle else x + (wide - room) / 2, top, room, high + 0.04, align)
        if side:
            self.area = (EDGE + 4.1, 0.95, ROOM - 4.1, FOOT - 0.95)
        else:
            start = max(top + high + 0.38, 1.75)
            self.area = (EDGE, start, ROOM, FOOT - start)
        if look != "editorial":
            self.text(slide, str(count), WIDE - EDGE - 1, 7.0, 1, 0.22, 11, self.soft, "label" if look == "tech" else "body", align="right")
            if self.name:
                self.text(slide, self.name, EDGE, 7.0, 8, 0.22, 11, self.soft)
        return slide

    def _corner(self, slide, figure, colour):
        figure = looks.cut(figure, 0, 0, WIDE, HIGH)
        left, top = min(p[0] for p in figure), min(p[1] for p in figure)
        wide, high = max(p[0] for p in figure) - left, max(p[1] for p in figure) - top
        steps = [(("L" if n else "M"), [(a - left, b - top)]) for n, (a, b) in enumerate(figure)] + [("Z", [])]
        self._drawn(slide, steps, left, top, wide, high, wide, high, colour, name="Art")

    def _down(self, high, share=0.32):
        """Where a block of that height begins, so that it hangs a little above the middle."""
        return self.area[1] + max(0.0, self.area[3] - high) * share

    def _source(self, slide, source):
        if source:
            x, _, w, _ = self.area
            self.text(slide, f"Source: {source}", x, 6.72, w - 1.2, 0.22, 11, self.soft)
            self.area = (*self.area[:3], self.area[3] - 0.22)

    def _cell(self, slide, x, y, w, h, n=0, strong=False):
        """The ground of a card in the look. Gives the colours for heading, text and marks on it, and its inner edge."""
        form, look = self.l["form"], self.look
        if look == "bold":
            colour = [self.fill, self.second, self.third, self.text_][n % 4]
            self.box(slide, x, y, w, h, colour)
            over = self.on(colour)
            return over, self.pale(over, colour, 0.08), over, 0.32
        if look == "playful":
            colour = [self.fill, self.second, self.third, self.deep][n % 4]
            self.box(slide, x, y, w, h, mix(colour, WHITE, 0.8), round=0.32)
            return self.text_, mix(self.text_, self.soft, 0.4), colour, 0.32
        if look in ("editorial", "swiss"):
            self.box(slide, x, y, w, 0.045 if look == "editorial" else 0.06, self.ink if strong or look == "editorial" else self.text_)
            return self.text_, self.soft, self.fill, 0.0
        if form == "line":
            colour = mix(self.card, self.fill, 0.16) if strong else self.card
            self.box(slide, x, y, w, h, colour, round=self.l["round"], edge=self.fill if strong else self.rule, thick=1.25 if strong else 0.75)
            return self.text_, self.soft, self.fill, 0.32
        self.box(slide, x, y, w, h, mix(self.card, self.fill, 0.16) if strong else self.card, round=self.l["round"])
        return self.text_, self.soft, self.fill, 0.34

    # Openings

    def _open(self, form, title, notes, picture, ground):
        """The ground of a cover, a section or an end: gives the slide and the field for its words."""
        kind = self.l["cover"]
        colour = {"deep": self.deep, "paper": self.paper, "accent": self.fill}[ground]
        slide = self._slide(form, title, notes, colour)
        if kind == "split":
            wide = 5.75 if form == "cover" else 4.3
            left = WIDE - wide if form != "section" else 0
            self.place(slide, picture, left, 0, wide, HIGH)
            field = (EDGE, 0.75, left - EDGE - 0.6, 6.0) if form != "section" else (wide + 0.8, 0.75, WIDE - wide - 1.55, 6.0)
        elif kind == "band" and form != "closing":
            self.place(slide, picture, 0, 0, WIDE, 3.3)
            field = (EDGE, 3.65, ROOM, 3.1)
        else:
            if picture or form != "closing" or kind == "full":
                self.place(slide, picture, 0, 0, WIDE, HIGH)
                dark = self.deep if kind == "full" else BLACK
                self.shade(slide, 0, 0, WIDE, HIGH, dark, 0.94 if picture else 0.9, 0.05 if picture or form == "cover" else 0.55)
                self.ground = dark
            field = (EDGE, 0.75, 7.6 if kind == "full" else ROOM, 6.0)
        return slide, field

    def cover(self, title, subtitle="", footer="", notes="", picture=None, kicker=""):
        """The first slide: the title large, beside, above or over a picture or a drawing."""
        slide, (x, y, w, h) = self._open("cover", title, notes, picture, self.l["ground"])
        band = self.l["cover"] == "band"
        main, over = self.on(self.ground), lambda part: self.pale(self.on(self.ground), self.ground, part)
        bright = until(self.fill if self.ground != self.fill else self.third, self.ground, 4.5)
        top = [Row(kicker, 14, bright, "label", after=14)] if kicker else []
        make = lambda s: [*top, Row(title, s, main, "head", after=16 if subtitle else 0), *([Row(subtitle, 20 if s > 34 else 18, over(0.16))] if subtitle else [])]
        size = self.fit(make, w, h - (0.55 if footer else 0.1), (80, 72, 66, 60, 54, 48, 44, 40, 36, 32, 28), "the title or the line below it is too long", 2 if band else 3)
        rows, at = make(size), y
        room = self.tall(rows, w)
        if not band:
            at = y + (h - (0.6 if footer else 0) - room) * (0.62 if self.l["cover"] == "full" else 0.5)
        if top:
            self.text(slide, top, x, at, w, 0.3)
            at += self.tall(top, w)
        high = self.tall([rows[len(top)]], w)
        self._head(slide, [rows[len(top)]], x, at, w, high)
        if subtitle:
            self.text(slide, [rows[-1]], x, at + high, w)
        if footer:
            self.text(slide, footer, x, 6.62, w, 0.3, 14, over(0.25))
        return slide

    def section(self, title, text="", notes="", picture=None):
        """Opens a part of the talk; its title stands above the slides that follow."""
        self.parts += 1
        ground = {"split": "paper", "full": "deep", "band": "accent"}[self.l["cover"]]
        if self.l["cover"] == "band":
            slide, field = self._slide("section", title, notes, self.fill), (EDGE, 0.75, ROOM, 6.0)
        else:
            slide, field = self._open("section", title, notes, picture, ground)
        self.part = title
        (x, y, w, h), main = field, self.on(self.ground)
        number = Row(f"{self.parts:02d}", 96 if self.l["cover"] != "band" else 200, until(self.fill, self.ground, 3) if self.ground != self.fill else main, "head", after=6)
        make = lambda s: [Row(title, s, main, "head", after=14 if text else 0)]
        size = self.fit(make, w, 2.6, (54, 48, 44, 40, 36, 32))
        below = [Row(text, 20, self.pale(main, self.ground, 0.2))] if text else []
        a, b = self.tall([number], w), self.tall(make(size), w)
        at = y + max(0, h - a - b - self.tall(below, w)) / 2
        self.text(slide, [number], x, at, w, a)
        self._head(slide, make(size), x, at + a, w, b)
        if text:
            self.text(slide, below, x, at + a + b, w)
        return slide

    def closing(self, title, items=(), notes="", picture=None, footer=""):
        """What should happen now, on the ground of the cover."""
        slide, (x, y, w, h) = self._open("closing", title, notes, picture, "accent" if self.l["cover"] == "band" else self.l["ground"])
        items = [_parts(i) for i in ([items] if isinstance(items, str) else items)]
        main = self.on(self.ground)
        make = lambda s: [Row(title, s, main, "head", after=22 if items else 0)]
        size = self.fit(make, w, 2.7, (50, 46, 42, 38, 34, 30, 28))
        high = self.tall(make(size), w)
        rows = lambda s: [Row(f"**{a}**  {b}" if b else a, s, mix(main, self.ground, 0.06), after=s * 0.75) for a, b, _ in items]
        room = h - high - (0.5 if footer else 0)
        small = self.fit(rows, w - 0.65, room, (22, 20, 18, 16, 15)) if items else 0
        tall = self.tall(rows(small), w - 0.65) if items else 0
        at = y + max(0, room - tall) / 2
        self._head(slide, make(size), x, at, w, high)
        at += high
        for n, row in enumerate(rows(small) if items else []):
            one = self.tall([row], w - 0.65)
            self.text(slide, str(n + 1), x, at - 0.02, 0.5, 0.4, small, until(self.fill if self.ground != self.fill else self.third, self.ground, 4.5), "head")
            self.text(slide, [row], x + 0.65, at, w - 0.65, one)
            at += one
        if footer:
            self.text(slide, footer, x, 6.62, w, 0.3, 14, self.pale(main, self.ground, 0.25))
        return slide

    def agenda(self, title, items, notes=""):
        return self.points(title, items, notes=notes, numbered=True, form="agenda")

    def statement(self, words, text="", notes="", ground="deep", picture=None):
        """One sentence that fills the slide."""
        if picture:
            return self.photo(words, picture, text, notes)
        colour = {"deep": self.deep, "accent": self.fill, "second": self.second, "paper": self.paper}[ground]
        slide, x, w = self._slide("statement", words, notes, colour), 1.3, WIDE - 2.6
        main = self.on(colour)
        make = lambda s: [Row(words, s, main, "head", after=18 if text else 0)]
        size = self.fit(make, w, 3.9, (60, 54, 48, 44, 40, 36, 32))
        a, below = self.tall(make(size), w), [Row(text, 20, mix(main, colour, 0.18))] if text else []
        at = (HIGH - a - self.tall(below, w)) / 2
        self.box(slide, x, at - 0.45, 1.0, 0.07, until(self.fill if colour != self.fill else self.third, colour, 2.5))
        self._head(slide, make(size), x, at, w, a)
        if text:
            self.text(slide, below, x, at + a, w * 0.8)
        return slide

    # Lists and boxes

    def points(self, title, items, picture=None, notes="", kicker="", numbered=False, form="points"):
        """Two to eight points, each "…", (heading, text) or (heading, text, icon); with a picture beside them."""
        if picture:
            return self.split(title, items, picture, notes=notes, kicker=kicker)
        slide = self._titled(form, title, kicker, notes, side=True)
        x, _, w, h = self.area
        self._rows(slide, items, x, w, h, 2 if len(items) > 4 and w > 9 else 1, numbered)
        return slide

    def _rows(self, slide, items, x, w, h, across=1, numbered=False, sizes=(24, 22, 20, 18, 16, 14)):
        """Points under each other, parted by fine lines, with an icon or a number in front."""
        items = [_parts(i) for i in items]
        down, wide = -(-len(items) // across), (w - 0.6 * (across - 1)) / across
        marked = numbered or any(i[2] for i in items)
        lead = 0.95 if marked else 0.0
        inner = wide - lead
        make = lambda i, s: [Row(i[0], s, self.text_, "head" if i[1] or marked else "body", after=4 if i[1] else 0), *([Row(i[1], max(14, round(s * 0.84)), self.soft)] if i[1] else [])]
        for size in sizes:
            tall = [self.tall(make(i, size), inner) for i in items]
            if (max(tall) + 0.28) * down <= h:
                break
        else:
            self._fault("too many words, shorten or split them")
        each = min(h / down, max(max(tall) + 0.42, 0.78 if marked else 0))
        each = min(h / down, each * (1.45 if down < 5 else 1.2))
        y = self._down(each * down)
        for n, item in enumerate(items):
            left, top = x + n // down * (wide + 0.6), y + n % down * each
            self.line(slide, left, top, wide, colour=self.rule, thick=1)
            at = top + (each - (tall[n] if marked else max(tall))) / 2  # Without marks every heading is as far below its line.
            if marked and item[2] and not numbered:
                self.chip(slide, item[2], left, top + (each - 0.6) / 2, 0.6, self.shades[n % 3] if self.look in ("playful", "bold") else None)
            elif marked:
                self.text(slide, f"{n + 1:02d}" if self.look in ("tech", "swiss", "studio") else str(n + 1), left, top, 0.85, each, 30, self.ink, "head", anchor="middle")
            self.text(slide, make(item, size), left + lead, at, inner, tall[n])

    def cards(self, title, items, notes="", kicker="", numbered=False, form="cards"):
        """Two to six boxes, each (heading, text) or (heading, text, icon or picture file)."""
        slide = self._titled(form, title, kicker, notes)
        items = [_parts(i) for i in items][:9]
        x0, _, w, h = self.area
        across = len(items) if len(items) <= 4 else 3
        if len(items) == 4 and max(len(i[1]) for i in items) > 130:
            across = 2
        down = -(-len(items) // across)
        wide, most = (w - GAP * (across - 1)) / across, (h - GAP * (down - 1)) / down
        shown = [re.search(r"\.(jpe?g|png|webp)$", i[2], re.I) for i in items]
        pictured, marked = any(shown), numbered or any(i[2] for i in items)
        pad = 0.0 if self.look in ("editorial", "swiss") else 0.33
        head = min(2.0, most * 0.42) if pictured else 0.95 if marked else 0.0
        inner = wide - 2 * pad
        make = lambda i, s: [Row(i[0], s, self.text_, "head", after=6), *([Row(i[1], max(14, round(s * 0.78)), self.soft)] if i[1] else [])]
        for size in ((30, 28, 26) if across < 4 and down == 1 else ()) + (24, 22, 20, 18, 16, 14):
            tall = max(self.tall(make(i, size), inner) for i in items)
            whole = all(looks.runs(word, size, self.l["head"], self.l["heavy"]) <= inner for i in items for word in i[0].split())
            if whole and tall + head + 0.66 <= most:
                break
        else:
            self._fault("too many words for the boxes")
        high = min(most, max(tall + head + 0.75, 1.8 if down > 1 else 3.0))
        y = self._down(high * down + GAP * (down - 1), 0.4)
        for n, item in enumerate(items):
            x, top = x0 + n % across * (wide + GAP), y + n // across * (high + GAP)
            main, soft, mark, _ = self._cell(slide, x, top, wide, high, n)
            at = top + 0.3
            if pictured:
                self.place(slide, item[2], x, top, wide, head)
                at = top + head + 0.25
            elif marked:
                solid = self.look == "bold"
                word = str(n + 1) if numbered else item[2] or str(n + 1)
                if solid:
                    drawn = not numbered and looks.icon(word) is not None
                    self.icon(slide, word, x + pad, at, 0.62, main) if drawn else self.text(slide, word, x + pad, at - 0.05, 1.2, 0.7, 36, main, "head")
                else:
                    self.chip(slide, word, x + pad, at, 0.62, mark if self.look == "playful" else None)
                at += head - 0.05
                if numbered and n % across < across - 1 and n < len(items) - 1 and self.look not in ("bold", "playful"):
                    self.line(slide, x + pad + 0.8, top + 0.61, wide - pad - 1.0, colour=mix(self.paper, self.fill, 0.5), thick=1.25, arrow=True)
            rows = [r._replace(colour=main if k == 0 else soft) for k, r in enumerate(make(item, size))]
            self.text(slide, rows, x + pad, at, inner, self.tall(rows, inner))
        return slide

    def steps(self, title, items, notes="", kicker=""):
        """The same with numbers, for things that follow each other."""
        return self.cards(title, items, notes, kicker, numbered=True, form="steps")

    def kpis(self, title, items, notes="", kicker="", source="", text=""):
        """Two to four large figures side by side, each (value, label) or (value, label, sentence)."""
        slide = self._titled("kpis", title, kicker, notes)
        self._source(slide, source)
        items = [_parts(i) for i in items][:5]
        x0, _, w, h = self.area
        below = [Row(text, 18, self.soft)] if text else []
        spare = self.tall(below, w * 0.8) + 0.35 if text else 0
        pad = 0.0 if self.look in ("editorial", "swiss") else 0.33
        wide = (w - GAP * (len(items) - 1)) / len(items)
        inner = wide - 2 * pad
        big = next((s for s in (80, 72, 64, 56, 48, 42, 36, 30) if all(looks.runs(i[0], s, self.l["head"], self.l["heavy"], self.l["track"] * s / 34) * 1.1 <= inner for i in items)), 26)
        make = lambda i, s: [Row(i[0], big, self.ink, "head", after=8), Row(i[1], s, self.text_, bold=True, after=6), *([Row(i[2], max(14, s - 4), self.soft)] if i[2] else [])]
        size = next((s for s in (26, 24, 22, 20, 18, 16) if max(self.tall(make(i, s), inner) for i in items) + 0.7 <= h - spare), 0)
        if not size:
            self._fault("too many words below the figures")
        size = size or 16
        high = min(h - spare, max(max(self.tall(make(i, size), inner) for i in items) + 0.75, 2.7))
        y = self._down(high + spare, 0.4)
        for n, item in enumerate(items):
            x = x0 + n * (wide + GAP)
            main, soft, mark, _ = self._cell(slide, x, y, wide, high, n)
            colours = [main if self.look == "bold" else until(mark, mix(mark, WHITE, 0.8), 3.2) if self.look == "playful" else self.ink, main, soft]
            rows = [r._replace(colour=c) for r, c in zip(make(item, size), colours)]
            self.text(slide, rows, x + pad, y + 0.36, inner, self.tall(rows, inner))
        if text:
            self.text(slide, below, x0, y + high + 0.35, w * 0.8)
        return slide

    def number(self, title, value, label, text="", notes="", kicker="", source=""):
        """One figure that is remembered, with what it means beside it."""
        slide = self._titled("number", title, kicker, notes)
        self._source(slide, source)
        texts = [t for t in ([text] if isinstance(text, str) else list(text)) if t]
        x, y, w, h = self.area
        left = w * 0.56 if texts else w
        style = lambda s: (self.l["head"], self.l["heavy"], self.l["track"] * s / 34)
        size = next((s for s in (200, 180, 160, 138, 120, 104, 88, 72, 60) if looks.runs(value, s, *style(s)) * 1.12 <= left - 0.2), 54)  # Digits are wider than letters.
        rows = [Row(str(value).replace(" ", "\u00a0"), size, self.ink, "head", after=2), Row(label, 24, self.text_, bold=True)]
        high = self.tall(rows, left - 0.2)
        at = y + max(0, h - high) * 0.4
        self.text(slide, rows, x, at, left - 0.2, high)
        if texts:
            room = w - left - 0.6
            make = lambda s: [Row(t, s, self.text_ if n == 0 else self.soft, after=s * 0.7) for n, t in enumerate(texts)]
            small = self.fit(make, room, h, (22, 20, 18, 16, 14))
            tall = self.tall(make(small), room)
            top = max(y, at + high / 2 - tall / 2)
            self.box(slide, x + left, top, 0.05, tall, self.fill)
            self.text(slide, make(small), x + left + 0.45, top, room, tall)
        return slide

    def compare(self, title, left, right, notes="", kicker=""):
        """Two sides, each ("Heading", ["point", …]); the right one is the one that matters. A point that begins with
        "+ " gets a tick, one with "- " a cross; without them the right side has ticks and the left side dashes."""
        slide = self._titled("compare", title, kicker, notes)
        x0, _, w, h = self.area
        wide = (w - GAP) / 2
        sides = [(str(a), [": ".join(filter(None, _parts(p)[:2])) for p in ([b] if isinstance(b, str) else b)]) for a, b in (left, right)]
        pad = 0.42
        head = lambda t, c: [Row(t, 24, c, "head", after=14)]
        rows = lambda ps, s, c: [Row(p, s, c, after=s * 0.75) for p in ps]
        for size in (26, 24, 22, 20, 18, 16, 14):
            tall = [self.tall(head(a, None), wide - 2 * pad) + self.tall(rows(b, size, None), wide - 2 * pad - 0.45) for a, b in sides]
            if max(tall) + 0.7 <= h:
                break
        else:
            self._fault("too many words, shorten the points")
        high = min(h, max(max(tall) + 0.9, 2.6))
        y = self._down(high, 0.4)
        for n, (name, points) in enumerate(sides):
            x = x0 + n * (wide + GAP)
            ground = (self.deep if self.look not in ("tech", "luxe") else mix(self.card, self.fill, 0.2)) if n else self.card if self.look != "playful" else mix(self.paper, self.text_, 0.07)
            self.box(slide, x, y, wide, high, ground, round=self.l["round"])
            main = self.on(ground)
            top = self.tall(head(name, main), wide - 2 * pad)
            self.text(slide, head(name, main), x + pad, y + 0.4, wide - 2 * pad, top)
            at = y + 0.4 + top
            for row in rows(points, size, main if n else mix(main, ground, 0.15)):
                sign = {"+ ": "check", "- ": "x"}.get(row.words[:2], "")
                row = row._replace(words=row.words[2:]) if sign else row
                strong = sign == "check" or not sign and n
                one = self.tall([row], wide - 2 * pad - 0.45)
                self.icon(slide, sign or ("check" if n else "minus"), x + pad, at + size / 72 * 0.1, size / 72 * 1.0, until(self.fill if ground != self.fill else self.third, ground, 3) if strong else mix(main, ground, 0.45), 2)
                self.text(slide, [row], x + pad + 0.45, at, wide - 2 * pad - 0.45, one)
                at += one
        return slide

    def timeline(self, title, items, notes="", kicker=""):
        """Three to seven moments, each (when, heading) or (when, heading, sentence)."""
        slide = self._titled("timeline", title, kicker, notes)
        items = [_parts(i) for i in items][:7]
        x0, y, w, h = self.area
        apart_ = len(items) > 4  # Above and below the line in turn, so each has twice the width.
        step = w / (len(items) + (0.8 if apart_ else 0))
        wide = min(step * (1.85 if apart_ else 1) - 0.3, 4.2)
        room = h / 2 - 0.4 if apart_ else h * 0.62
        make = lambda i, s: [Row(i[0], s + 6, self.ink, "head", after=4), Row(i[1], s, self.text_, bold=True, after=3), *([Row(i[2], max(13, s - 3), self.soft)] if i[2] else [])]
        size = next((s for s in (() if apart_ else (26, 24, 22)) + (20, 18, 16, 15, 14) if max(self.tall(make(i, s), wide) for i in items) <= room), 0)
        if not size:
            self._fault("too many words, shorten the moments")
        size = size or 14
        axis = y + h / 2 if apart_ else y + 0.13 + max(0.0, h - 0.55 - max(self.tall(make(i, size), wide) for i in items)) * 0.36
        self.box(slide, x0, axis - 0.025, w, 0.05, mix(self.paper, self.fill, 0.55))
        for n, item in enumerate(items):
            x = x0 + n * step
            high = self.tall(make(item, size), wide)
            above = apart_ and n % 2 == 0
            self.oval(slide, x, axis - 0.13, 0.26, colour=self.fill, edge=self.paper, thick=3)
            if apart_:
                self.line(slide, x + 0.13, axis - 0.55 if above else axis + 0.15, 0, 0.4, mix(self.paper, self.fill, 0.55), 1.25)
            self.text(slide, make(item, size), x, axis - 0.62 - high if above else axis + (0.62 if apart_ else 0.42), wide, high)
        return slide

    def roadmap(self, title, periods, lanes, notes="", kicker=""):
        """Bars over time: periods ["Q1", …], lanes [("Team", [(first, last, "What"), …]), …] counted from 1."""
        slide = self._titled("roadmap", title, kicker, notes)
        x0, y, w, h = self.area
        side = min(2.6, max(looks.runs(n, 16, self.l["body"], True) for n, _ in lanes) + 0.35)
        step, x1 = (w - side) / len(periods), x0 + side
        each = min(1.3, (h - 0.6) / max(1, len(lanes)))
        for n, name in enumerate(periods):
            self.box(slide, x1 + n * step, y, step - 0.06, 0.42, self.card if self.look != "playful" else mix(self.third, WHITE, 0.55), round=self.l["round"] / 2)
            self.text(slide, name, x1 + n * step, y, step - 0.06, 0.42, 14, self.text_, bold=True, align="center", anchor="middle")
        for r, (name, bars) in enumerate(lanes):
            top = y + 0.6 + r * each
            self.line(slide, x0, top, w, colour=self.rule)
            self.text(slide, name, x0, top, side - 0.2, each, 16, self.text_, bold=True, anchor="middle")
            colour = self.shades[r % 3]
            for first, last, what in bars:
                bar = self.box(slide, x1 + (first - 1) * step + 0.04, top + each * 0.16, (last - first + 1) * step - 0.14, each * 0.68, colour, round=min(self.l["round"], 0.2))
                size = next((s for s in (16, 15, 14, 13, 12) if self.tall([Row(what, s, bold=True)], (last - first + 1) * step - 0.44) <= each * 0.64), 0)
                if not size:
                    self._fault(f"the bar \"{what}\" is too short for its words")
                self._fill(bar.text_frame, [Row(what, size or 12, self.on(colour), bold=True)], "center", "middle")
        return slide

    def matrix(self, title, across, down, fields, notes="", kicker=""):
        """Two by two: across and down are (low, high) names of the axes; fields are four (heading, text): top left,
        top right, bottom left, bottom right."""
        slide = self._titled("matrix", title, kicker, notes)
        x0, y, w, h = self.area
        x1, wide, high = x0 + 1.5, (w - 1.5 - 0.12) / 2, (h - 0.45 - 0.12) / 2
        make = lambda f, s: [Row(f[0], s, None, "head", after=5), Row(f[1], max(14, s - 5), None)]
        fields = [_parts(f) for f in fields]
        size = next((s for s in (24, 22, 20, 18, 16) if max(self.tall(make(f, s), wide - 0.7) for f in fields) <= high - 0.4), 0)
        if not size:
            self._fault("too many words in the fields")
        for n, field in enumerate(fields):
            x, top = x1 + n % 2 * (wide + 0.12), y + n // 2 * (high + 0.12)
            colour = self.fill if n == 1 else mix(self.paper, self.fill, 0.13 if n != 2 else 0.05)
            self.box(slide, x, top, wide, high, colour, round=self.l["round"])
            over = self.on(colour)
            rows = [r._replace(colour=over if k == 0 else mix(over, colour, 0.14 if n != 1 else 0.02)) for k, r in enumerate(make(field, size or 16))]
            self.text(slide, rows, x + 0.35, top, wide - 0.7, high, anchor="middle")
        for n, words in enumerate((down[1], down[0])):
            self.text(slide, words, x0, y + n * (high + 0.12), 1.3, high, 15, self.soft, bold=True, anchor="middle")
        for n, words in enumerate(across):
            self.text(slide, words, x1 + n * (wide + 0.12), y + h - 0.32, wide, 0.3, 15, self.soft, bold=True, align="center")
        return slide

    def team(self, title, people, notes="", kicker=""):
        """Two to eight people: (name, role), (name, role, picture) or (name, role, picture, sentence)."""
        slide = self._titled("team", title, kicker, notes)
        x0, _, w, h = self.area
        across = len(people) if len(people) <= 4 else -(-len(people) // 2)
        down = -(-len(people) // across)
        step, each = w / across, h / down
        face = min(step * 0.6, each * (0.52 if down == 1 else 0.46), 2.4)
        for n, one in enumerate(people):
            name, role, file, about = (*one, "", "", "")[:4]
            x, y = x0 + n % across * step, self.area[1] + n // across * each + (max(0, h - face - 1.4) * 0.4 if down == 1 else 0)
            left = x + (step - face) / 2
            if file and Path(file).is_file():
                self.place(slide, file, left, y, face, face, "oval", about=name)
            else:
                colour = self.shades[n % 3]
                dot = self.oval(slide, left, y, face, colour=colour)
                self._fill(dot.text_frame, [Row("".join(p[0] for p in name.split()[:2]).upper(), round(face * 24), self.on(colour, 3), "head")], "center", "middle")
            rows = [Row(name, 20 if across < 5 else 17, self.text_, "head", after=3), Row(role, 15, self.ink, bold=True, after=5), *([Row(about, 14, self.soft)] if about else [])]
            high = self.tall(rows, step - 0.4)
            if high > each - face - 0.2:
                self._fault(f"too many words about {name}")
            self.text(slide, rows, x + 0.2, y + face + 0.2, step - 0.4, high, align="center")
        return slide

    # Numbers

    def chart(self, title, kind, labels, values, text="", unit="", highlight=None, source="", notes="", kicker=""):
        """kind: bar, column, line, area, pie, doughnut, stacked, stackedbar. values: numbers, or {"name": numbers}.
        text: what the numbers mean, the first sentence stands out."""
        if kind not in KINDS:
            sys.exit(f"aureodeck: there is no chart {kind}; there are {', '.join(KINDS)}")
        slide = self._titled("chart", title, kicker, notes)
        self._source(slide, source)
        sets = values if isinstance(values, dict) else {str(title): values}
        for name, numbers in sets.items():
            if len(numbers) != len(labels):
                sys.exit(f"aureodeck: {name} has {len(numbers)} numbers for {len(labels)} labels")
        shown, front = [str(l) for l in labels], unit in ("$", "€", "£", "₹", "¥")
        if kind in ("bar", "stackedbar"):  # PowerPoint draws the first one at the bottom.
            shown, sets = shown[::-1], {k: list(v)[::-1] for k, v in sets.items()}
        digits = max((len(str(v).partition(".")[2]) for numbers in sets.values() for v in numbers if isinstance(v, float) and v != int(v)), default=0)
        number = "#,##0" + ("." + "0" * min(digits, 2) if digits else "")
        code = f'"{unit}"{number}' if front else f'{number}"{unit}"' if unit else number
        data = CategoryChartData(number_format=code)
        data.categories = shown
        for name, numbers in sets.items():
            data.add_series(str(name), numbers)
        x, y, w, h = self.area
        wide = w * 0.63 if text else w
        frame = slide.shapes.add_chart(getattr(XL_CHART_TYPE, KINDS[kind]), Inches(x), Inches(y), Inches(wide), Inches(h), data)
        self._styled(frame.chart, kind, shown, len(sets), code, highlight)
        if text:
            texts = [text] if isinstance(text, str) else list(text)
            left, room = x + wide + 0.6, w - wide - 0.6
            make = lambda s: [Row(t, s if n or len(texts) == 1 else s + 4, self.text_ if n == 0 else self.soft, "head" if n == 0 and len(texts) > 1 else "body", after=s * 0.7) for n, t in enumerate(texts)]
            size = self.fit(make, room, h, (20, 18, 16, 15, 14), "too many words beside the chart")
            tall = self.tall(make(size), room)
            top = self._down(tall, 0.4)
            self.box(slide, left, top - 0.25, 0.7, 0.06, self.fill)
            self.text(slide, make(size), left, top, room, tall)
        return slide

    def _styled(self, chart, kind, labels, sets, code, highlight):
        plot, colour = chart.plots[0], lambda c: RGBColor(*c)
        chart.has_title = False
        chart.font.size, chart.font.name = Pt(14), self.l["body"]
        chart.font.color.rgb = colour(self.text_)
        round_, lying = kind in ("pie", "doughnut"), kind in ("bar", "stackedbar")
        chart.has_legend = round_ or sets > 1
        if chart.has_legend:
            chart.legend.position = XL_LEGEND_POSITION.RIGHT if round_ else XL_LEGEND_POSITION.TOP
            chart.legend.include_in_layout, chart.legend.font.size = False, Pt(15)
            chart.legend.font.color.rgb = colour(self.text_)
        shades, quiet = self.shades, mix(self.paper, self.fill, 0.34)
        for n, series in enumerate(plot.series):
            own = shades[n % len(shades)]
            if kind == "line":
                faded = highlight and sets > 1 and str(highlight) != series.name
                series.smooth = False
                series.format.line.width, series.format.line.color.rgb = Pt(2.25 if faded else 3.5), colour(mix(self.paper, self.soft, 0.5) if faded else own)
                series.marker.style = XL_MARKER_STYLE.NONE
                last = series.points[len(labels) - 1]
                last.marker.style, last.marker.size = XL_MARKER_STYLE.CIRCLE, 10
                last.marker.format.fill.solid()
                last.marker.format.fill.fore_color.rgb = colour(own)
                last.marker.format.line.fill.background()
                mark = last.data_label
                mark.position = XL_LABEL_POSITION.ABOVE
                mark.font.size, mark.font.bold = Pt(16), True
                mark.font.color.rgb = colour(until(own, self.paper, 4.5))
                kept = mark._dLbl
                for tag in ("showVal",):
                    kept.find(f"{{*}}{tag}").set("val", "1")
                continue
            if round_:
                for at in range(len(labels)):
                    point = series.points[at].format
                    point.fill.solid()
                    point.fill.fore_color.rgb = colour(shades[at % len(shades)])
                    point.line.color.rgb, point.line.width = colour(self.paper), Pt(2)
                continue
            series.format.fill.solid()
            series.format.fill.fore_color.rgb = colour(quiet if highlight and sets == 1 else own)
            if highlight and sets == 1 and str(highlight) in labels:
                point = series.points[labels.index(str(highlight))].format
                point.fill.solid()
                point.fill.fore_color.rgb = colour(self.fill)
        if not round_ and kind not in ("line", "area"):
            plot.gap_width = 45
            if not kind.startswith("stacked") and sets > 1:
                plot.overlap = -6
        plain = kind not in ("line", "area") and len(labels) * sets <= 16
        if plain:
            plot.has_data_labels = True
            marks = plot.data_labels
            marks.number_format, marks.number_format_is_linked = code, False
            marks.show_value, marks.font.size, marks.font.bold = True, Pt(16), True
            if kind in ("bar", "column"):
                marks.position = XL_LABEL_POSITION.OUTSIDE_END
                marks.font.color.rgb = colour(self.text_)
            else:
                for n, series in enumerate(plot.series):  # On the colour of each part.
                    for at in range(len(labels)):
                        label = series.points[at].data_label
                        label.font.size, label.font.bold = Pt(15), True
                        label.font.color.rgb = colour(self.on(shades[(at if round_ else n) % len(shades)], 3))
                        label._dLbl.find("{*}showVal").set("val", "1")
        if round_:
            return
        for axis in (chart.category_axis, chart.value_axis):
            axis.format.line.color.rgb = colour(self.rule)
            axis.tick_labels.font.size = Pt(15 if axis is chart.category_axis else 13)
            axis.tick_labels.font.color.rgb = colour(self.text_ if lying else self.soft)
            axis.has_major_gridlines = False
        if plain and not kind.startswith("stacked"):
            numbers = [v for s in plot.series for v in s.values if v is not None]
            if numbers and max(numbers) > 0:  # Room for the number at the end of the longest bar.
                chart.value_axis.maximum_scale = max(numbers) * (1.2 if lying else 1.12)
                chart.value_axis.minimum_scale = min(0, min(numbers) * 1.2)
            chart.value_axis.visible = False
        else:
            chart.value_axis.has_major_gridlines = True
            chart.value_axis.major_gridlines.format.line.color.rgb = colour(self.rule)
            chart.value_axis.format.line.fill.background()

    def table(self, title, head, rows, total=False, source="", notes="", kicker="", highlight=None):
        """Numbers stand at the right; total=True makes the last row stand out, highlight a column by its name."""
        slide = self._titled("table", title, kicker, notes)
        self._source(slide, source)
        head = [str(h) for h in head]
        rows = [head] + [["" if c is None else str(c) for c in r] for r in rows]
        count, (x0, _, w, h) = len(head), self.area
        if any(len(r) != count for r in rows):
            sys.exit(f"aureodeck: every row of the table \"{self.now}\" needs {count} cells")
        counts = lambda text: bool(re.fullmatch(r"[^\w]*[\d][\d.,\s]*\W*\w{0,3}", text.strip()))
        right = [c > 0 and all(counts(r[c]) or not r[c] for r in rows[1:]) for c in range(count)]
        font, ruled = self.l["body"], self.look in ("editorial", "swiss", "luxe")
        for size in (20, 18, 16, 15, 14, 13, 12):
            need = [min(5.5, max(max([looks.runs(t, size, font, True) for t in r[c].split()] or [0]) for r in rows) + 0.5) for c in range(count)]
            like = [min(5.0, max(looks.runs(r[c], size, font, True) for r in rows) + 0.55) for c in range(count)]
            more = [max(0.0, b - a) + 0.05 for a, b in zip(need, like)]  # First the longest word of each, then the rest.
            wides = [a + b * max(0.0, w - sum(need)) / sum(more) for a, b in zip(need, more)]
            highs = [max(looks.lines(r[c], size, wides[c] - 0.36, font, True) for c in range(count)) * size * 1.24 / 72 + 0.26 for r in rows]
            if sum(highs) <= h and sum(need) <= w:
                break
        else:
            self._fault("the table is too long, split it or leave rows out")
        spare = min(0.34, max(0.0, h - sum(highs)) / len(rows))
        highs = [v + spare for v in highs]
        frame = slide.shapes.add_table(len(rows), count, Inches(x0), Inches(self._down(sum(highs))), Inches(w), Inches(sum(highs)))
        table = frame.table
        style = table._tbl.tblPr.find("{*}tableStyleId")
        if style is not None:
            style.text = "{2D5ABB26-0587-4C30-8999-92F81FD0307C}"  # No style, no grid.
        table.horz_banding = False
        chosen = head.index(highlight) if highlight in head else None
        top = self.deep if self.look not in ("tech",) else mix(self.card, self.fill, 0.22)
        for c, wide in enumerate(wides):
            table.columns[c].width = Inches(wide)
        for r, row in enumerate(rows):
            table.rows[r].height = Inches(highs[r])
            last = total and r == len(rows) - 1
            for c, words in enumerate(row):
                cell = table.cell(r, c)
                ground = None
                if r == 0 and not ruled:
                    ground = top
                elif c == chosen or last:
                    ground = mix(self.paper, self.fill, 0.14)
                if ground:
                    cell.fill.solid()
                    cell.fill.fore_color.rgb = RGBColor(*ground)
                else:
                    cell.fill.background()
                colour = self.on(ground or self.paper) if r else self.on(top) if not ruled else self.ink
                self._fill(cell.text_frame, [Row(words, size if r else max(12, size - 2), colour, bold=r == 0 or last or c == 0 or c == chosen)], "right" if right[c] else "left")
                cell.vertical_anchor = MSO_ANCHOR.MIDDLE
                cell.margin_left = cell.margin_right = Inches(0.18)
                cell.margin_top = cell.margin_bottom = Inches(0.05)
                self._under(cell, self.text_ if ruled and r == 0 else self.rule, 1.5 if r == 0 else 0.75)
        return slide

    def _under(self, cell, colour, points):
        about = cell._tc.get_or_add_tcPr()
        about.insert(0, parse_xml(f'<a:lnB xmlns:a="{A}" w="{int(points * 12700)}"><a:solidFill><a:srgbClr val="{hexed(colour)}"/></a:solidFill></a:lnB>'))

    # Words and pictures

    def quote(self, text, who="", notes="", picture=None, role=""):
        """The words of somebody, with a picture of them or without."""
        ground = self.card if self.look != "playful" else mix(self.third, WHITE, 0.6)
        slide = self._slide("quote", text, notes, ground)
        x, w = (5.6, WIDE - 6.4) if picture else (1.5, WIDE - 3.0)
        if picture:
            self.place(slide, picture, 0, 0, 4.8, HIGH)
        make = lambda s: [Row(text, s, self.on(ground), "head", italic=self.look in ("editorial", "luxe"))]
        size = self.fit(make, w, 3.7, (44, 40, 36, 32, 28, 26, 24, 22), "the quote is too long")
        high = self.tall(make(size), w)
        below = [Row(who, 20, self.on(ground), bold=True, after=2), *([Row(role, 16, mix(self.on(ground), ground, 0.3))] if role else [])] if who else []
        y = (HIGH - high - 1.0 - (self.tall(below, w) + 0.4 if who else 0)) / 2
        mark = "M0 24V14C0 6 4 1 11 0v5C7 6 5.500 9 5.500 12H11V24ZM14 24V14C14 6 18 1 25 0v5c-4 1-5.500 4-5.500 7H25V24Z"
        self._drawn(slide, looks.moves(mark), x, y, 0.83, 0.8, 25, 24, until(self.fill, ground, 2.5))
        self._head(slide, make(size), x, y + 1.05, w, high)
        if who:
            self.text(slide, below, x, y + 1.05 + high + 0.35, w)
        return slide

    def photo(self, title, picture, text="", notes="", side="left"):
        """A picture that fills the slide, with the title over its darkened left, or its bottom."""
        slide = self._slide("photo", title, notes, self.deep)
        self.place(slide, picture, 0, 0, WIDE, HIGH)
        dark = mix(self.deep, BLACK, 0.5) if looks.light(self.deep) < 0.12 else BLACK
        self.ground = dark
        if side == "bottom":
            self.shade(slide, 0, 2.2, WIDE, HIGH - 2.2, dark, 0.0, 0.94, 90)
            x, w, h = EDGE, ROOM * 0.8, 2.9
        else:
            self.shade(slide, 0, 0, 10.4, HIGH, dark, 0.94, 0.0)
            x, w, h = EDGE, 5.6, 5.4
        make = lambda s: [Row(title, s, WHITE, "head", after=14 if text else 0), *([Row(text, 18, mix(WHITE, dark, 0.1))] if text else [])]
        size = self.fit(make, w, h, (48, 44, 40, 36, 32, 28, 26))
        a, b = make(size)[0], make(size)[1:]
        high, under = self.tall([a], w), self.tall(b, w)
        y = HIGH - 0.75 - high - under if side == "bottom" else (HIGH - high - under) / 2
        self._head(slide, [a], x, y, w, high)
        if b:
            self.text(slide, b, x, y + high, w, under)
        return slide

    def split(self, title, items, picture=None, notes="", kicker="", side=None, caption=""):
        """Half the slide a picture up to the edges, the other half a title with points or a text."""
        slide = self._slide("split", title, notes)
        side = side or ("right" if self.forms.count("split") % 2 else "left")
        wide = 5.7
        x = EDGE if side == "right" else wide + 0.7
        w = WIDE - wide - EDGE - 0.7
        self.place(slide, picture, WIDE - wide if side == "right" else 0, 0, wide, HIGH)
        kicker, y = kicker or self.part, 0.75
        if kicker:
            self.text(slide, kicker, x, y, w, 0.26, 12, self.ink, "label")
            y += 0.38
        make = lambda s: [Row(title, s, self.text_, "head")]
        size = self.fit(make, w, 2.0, (36, 34, 32, 30, 28, 26, 24, 22), "the title is too long")
        high = self.tall(make(size), w)
        self._head(slide, make(size), x, y, w, high)
        self.area = (x, y + high + 0.3, w, FOOT - y - high - 0.3 - (0.2 if caption else 0))
        if isinstance(items, str):
            rows = lambda s: [Row(t, s, self.text_, after=s * 0.7) for t in items.split("\n") if t.strip()]
            small = self.fit(rows, w, self.area[3], (22, 20, 18, 16, 14))
            self.text(slide, rows(small), x, self.area[1], w)
        else:
            self._rows(slide, items, x, w, self.area[3], sizes=(22, 20, 18, 16, 14))
        if caption:
            self.text(slide, caption, x, 6.9, w - 0.6, 0.22, 11, self.soft)
        self.text(slide, str(len(self.show.slides)), x + w - 0.5, 7.0, 0.5, 0.22, 11, self.soft, align="right")
        return slide

    def gallery(self, title, pictures, notes="", kicker=""):
        """Two to six pictures, each a file or (file, words below it); the first is the largest."""
        slide = self._titled("gallery", title, kicker, notes)
        items = [_parts(p) for p in pictures][:6]
        x0, y, w, h = self.area
        below = 0.42 if any(i[1] for i in items) else 0.0
        if len(items) in (3, 5):
            big = w * (0.56 if len(items) == 3 else 0.42)
            across = 1 if len(items) == 3 else 2
            wide, high = (w - big - 0.2 * across) / across, (h - 0.2) / 2
            spots = [(x0, y, big, h)] + [(x0 + big + 0.2 + n % across * (wide + 0.2), y + n // across * (high + 0.2), wide, high) for n in range(len(items) - 1)]
        else:
            across = {2: 2, 4: 2, 6: 3}.get(len(items), 1)
            down = -(-len(items) // across)
            wide, high = (w - 0.2 * (across - 1)) / across, (h - 0.2 * (down - 1)) / down
            spots = [(x0 + n % across * (wide + 0.2), y + n // across * (high + 0.2), wide, high) for n in range(len(items))]
        for (file, words, _), (x, top, wide, high) in zip(items, spots):
            self.place(slide, file, x, top, wide, high - below, "round", about=words)
            if words:
                if looks.runs(words, 14, self.l["body"]) > wide:
                    self._fault(f"the words \"{words[:30]}\" are too long for one line below their picture")
                self.text(slide, words, x, top + high - below + 0.08, wide, 0.26, 14, self.soft)
        return slide

    def picture(self, title, file, text="", notes="", kicker="", source=""):
        """A drawing, a map or a screenshot shown whole, with what it says beside it."""
        slide = self._titled("picture", title, kicker, notes)
        self._source(slide, source)
        x, y, w, h = self.area
        wide = w * 0.64 if text else w
        self.place(slide, file, x, y, wide, h, whole=True)
        if text:
            items = [text] if isinstance(text, str) else list(text)
            make = lambda s: [Row(t, s, self.text_ if n == 0 else self.soft, after=s * 0.7) for n, t in enumerate(items)]
            room = w - wide - 0.55
            size = self.fit(make, room, h, (22, 20, 18, 16, 14), "too many words beside the picture")
            tall = self.tall(make(size), room)
            self.text(slide, make(size), x + wide + 0.55, self._down(tall, 0.4), room, tall)
        return slide

    def sources(self, items, title="Sources", notes=""):
        """Where facts and photos come from; the credits of photos found with photo() come by themselves."""
        slide = self._titled("sources", title, " ", notes or "For questions after the talk.")
        photos = list(dict.fromkeys(filter(None, (credit(f) for f in self.used))))
        rows = lambda s: [*(Row(i, s, self.text_, after=5) for i in items), *([Row("Photos: " + "; ".join(p.split(", https://")[0] for p in photos), s - 1, self.soft)] if photos else [])]
        x, y, w, h = self.area
        size = self.fit(rows, w, h, (16, 15, 14, 13, 12, 11))
        self.text(slide, rows(size), x, y, w)
        return slide

    def blank(self, title="", notes="", kicker="", ground=None):
        """An empty slide in the look for a layout of your own: draw in self.area (x, y, w, h) in inches."""
        if title:
            return self._titled("own", title, kicker, notes)
        slide = self._slide("own", "", notes, ground)
        slide.shapes._spTree.remove(slide.shapes.title._element)
        self.area = (EDGE, EDGE, ROOM, HIGH - 2 * EDGE)
        return slide

    def _thin(self):
        """What makes a deck look cheap although nothing in it is broken."""
        out, count = [], len(self.forms)
        if count < 6:
            return out
        boxes, named, poor = ("cards", "steps", "kpis", "compare"), [], []
        for n, (form, slide) in enumerate(zip(self.forms, self.show.slides), 1):
            title = slide.shapes.title.text_frame.text if slide.shapes.title is not None else ""
            if form not in ("cover", "section", "closing", "statement", "sources", "agenda", "quote", "team", "gallery", "photo") and 0 < len(title.split()) < 5:
                named.append(f"{n} \"{title}\"")
            if form in (*boxes, "points", "timeline", "own"):
                words = sum(len(s.text_frame.text.split()) for s in slide.shapes if s.has_text_frame) - len(title.split())
                if words < 38 and not any(s.shape_type == 13 or getattr(s, "has_chart", False) for s in slide.shapes):
                    poor.append(f"{n} ({words} words)")
        if poor:
            out.append(f"half empty: slide {', '.join(poor)}. Give every card, step and moment a whole sentence of 10 to 20 words with a figure, a name or an example from your research, "
                       "or turn the slide into a split with a photo, a chart or one large number")
        if len(named) > 1:
            out.append(f"titles that are only labels: slide {', '.join(named)}. Write what the slide proves, as a full statement")
        photos, want = len(set(self.used)), min(6, max(3, count // 3))
        if photos < want:
            out.append(f"{photos or 'no'} {'picture' if photos == 1 else 'pictures'} on {count} slides, it needs at least {want}: photo(\"plain words\", \"photos/name.jpg\"), then split, photo, section or cards with them")
        rows = [n for n, f in enumerate(self.forms, 1) if f in boxes]
        if len(rows) > max(3, count * 0.4):
            out.append(f"slides {', '.join(map(str, rows))} are all rows of boxes. Turn some into split, photo, number, chart, table or a drawing of your own")
        if not {"chart", "table", "number"} & set(self.forms) and "kpis" in self.forms and count > 7:
            out.append("figures but no chart, table or single large number: draw the most telling comparison or change over time as a chart")
        return out

    def save(self):
        self.file.parent.mkdir(parents=True, exist_ok=True)
        self.show.core_properties.title = self.forms and self.show.slides[0].shapes.title is not None and self.show.slides[0].shapes.title.text_frame.text or self.file.stem
        self.show.save(str(self.file))
        count = len(self.show.slides)
        print(f"Saved {self.file.name}: {count} {'slide' if count == 1 else 'slides'}, look {self.look}")
        faults = self.faults + looks.inspect(self.show)
        if faults:
            print("To repair:\n- " + "\n- ".join(faults[:16]))
        if self.wanted:
            print("Pictures that are not there, a drawing stands in for each: " + ", ".join(self.wanted) + ". Get them with photo(\"words\", \"file\") and run again.")
        thin = self._thin()
        if thin:
            print("Not good enough to hand over yet, a studio would send it back:\n- " + "\n- ".join(thin))
        hints = [f"slides {n} and {n + 1} are both {a}" for n, (a, b) in enumerate(zip(self.forms, self.forms[1:]), 1) if a == b and a != "own"]
        silent = [str(n) for n, s in enumerate(self.show.slides, 1) if not s.has_notes_slide]
        twice = sorted({Path(f).name for f in self.used if self.used.count(f) > 1})
        hints += [f"the same picture on more than one slide: {', '.join(twice)}"] if twice else []
        hints += [f"no notes for the speaker on {', '.join(silent)}"] if silent else []
        if hints:
            print("Could be better: " + "; ".join(hints) + ".")
        if not faults and not thin:
            print("Checked: words fit, nothing overlaps, everything can be read. Now look at every slide.")
        return str(self.file)


def check(file):
    """The same check for any .pptx, also one made with python-pptx alone."""
    faults = looks.inspect(Presentation(str(file)))
    print(f"{file}: " + ("\n- " + "\n- ".join(faults) if faults else "words fit, nothing overlaps, everything can be read."))
    return faults


if __name__ == "__main__":
    if len(sys.argv) > 3 and sys.argv[1] == "photo":
        photo(sys.argv[2], sys.argv[3], *[int(n) for n in sys.argv[4:5]])
    elif len(sys.argv) > 2 and sys.argv[1] == "check":
        sys.exit(1 if check(sys.argv[2]) else 0)
    else:
        print("python3 -m aureodeck photo \"words\" photos/name.jpg [number] | python3 -m aureodeck check deck.pptx")
