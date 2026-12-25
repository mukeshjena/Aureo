"""The inside of aureoword: styles, lists, fields, charts and the picture of the cover."""

import csv
import io
import math
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import zlib

from docx.enum.style import WD_STYLE_TYPE
from docx.enum.text import WD_LINE_SPACING, WD_TAB_ALIGNMENT
from docx.opc.constants import RELATIONSHIP_TYPE as RT
from docx.opc.packuri import PackURI
from docx.opc.part import Part
from docx.oxml import OxmlElement, parse_xml
from docx.oxml.ns import nsdecls, qn
from docx.shared import Pt, RGBColor

LOOKS = {  # Body, headings, size of the body, whether headings are bold.
    "modern": ("Calibri", "Calibri", 11, True),
    "elegant": ("Calibri", "Cambria", 11, False),
    "classic": ("Cambria", "Cambria", 11, True),
}
TONES = {"note": None, "tip": ("E9F5EE", "1B6B3F"), "warn": ("FDF3E3", "8A5200"), "key": "key"}


def colour(value):
    value = str(value).strip().lstrip("#").upper()
    value = "".join(c * 2 for c in value) if len(value) == 3 else value
    if not re.fullmatch(r"[0-9A-F]{6}", value):
        raise SystemExit(f"aureoword: {value} is not a colour like 1F4E79")
    return value


def mix(c, part, other="FFFFFF"):
    """`c` with `part` of the other colour in it."""
    pair = ((int(c[i:i + 2], 16), int(other[i:i + 2], 16)) for i in (0, 2, 4))
    return "".join(f"{round(a * (1 - part) + b * part):02X}" for a, b in pair)


def element(tag, **values):
    e = OxmlElement(tag)
    for name, value in values.items():
        e.set(qn("w:" + name), str(value))
    return e


def shade(properties, fill):
    for old in properties.findall(qn("w:shd")):
        properties.remove(old)
    properties.append(element("w:shd", val="clear", color="auto", fill=fill))


def edge(paragraph, side, size, space, tone):
    """A line at one side of a paragraph."""
    edges = element("w:pBdr")
    edges.append(element("w:" + side, val="single", sz=size, space=space, color=tone))
    paragraph._p.get_or_add_pPr().insert_element_before(edges, "w:shd", "w:tabs", "w:spacing", "w:ind", "w:jc", "w:rPr")


# Styles

def _font(style, name, size=None, tone=None, bold=None, italic=None):
    style.font.name = name
    r = style.element.get_or_add_rPr()
    fonts = r.find(qn("w:rFonts"))
    for key in list(fonts.attrib):
        del fonts.attrib[key]
    for key in ("ascii", "hAnsi", "cs", "eastAsia"):
        fonts.set(qn("w:" + key), name)
    if size:
        style.font.size = Pt(size)
    if tone:
        style.font.color.rgb = RGBColor.from_string(tone)
    if bold is not None:
        style.font.bold = bold
    if italic is not None:
        style.font.italic = italic


def _space(style, before, after, line=None, near=False):
    f = style.paragraph_format
    f.space_before, f.space_after = Pt(before), Pt(after)
    if line:
        f.line_spacing_rule, f.line_spacing = WD_LINE_SPACING.MULTIPLE, line
    f.keep_with_next = near
    f.widow_control = True


def styles(doc, look, accent, wide):
    """Sets up real styles, so that a change of one changes all of its text."""
    body, heads, size, bold = LOOKS[look]
    all_ = doc.styles

    def of(name, base="Normal", kind=WD_STYLE_TYPE.PARAGRAPH):
        try:
            return all_[name]
        except KeyError:
            made = all_.add_style(name, kind)
            if base:
                made.base_style = all_[base]
            return made
    ink = "1F242B"
    _font(of("Normal"), body, size, ink)
    _space(of("Normal"), 0, 8, 1.16)
    for name, points, tone, before, after in (("Heading 1", 20, accent, 26, 8), ("Heading 2", 14, ink, 18, 4), ("Heading 3", 11.5, mix(accent, .15, "000000"), 12, 3)):
        _font(of(name), heads, points + (2 if not bold else 0), tone, bold or name == "Heading 3", False)
        _space(of(name), before, after, 1.05, True)
    _font(of("Title"), heads, 34, "FFFFFF", bold)
    _space(of("Title"), 0, 10, 1.0)
    border = of("Title").element.get_or_add_pPr().find(qn("w:pBdr"))
    if border is not None:
        border.getparent().remove(border)
    _font(of("Subtitle"), body, 15, "FFFFFF", False, False)
    _space(of("Subtitle"), 0, 6, 1.2)
    _font(of("Caption"), body, 9.5, ink, True)
    _space(of("Caption"), 12, 5, 1.1, True)
    _font(of("Lead"), body, size + 2.5, "4A535E")
    _space(of("Lead"), 0, 12, 1.2)
    _font(of("Source Note"), body, 8.5, "6A727D")
    _space(of("Source Note"), 4, 12, 1.1)
    _font(of("Table Text"), body, 9.5, ink)
    _space(of("Table Text"), 0, 0, 1.08)
    _font(of("Table Head", "Table Text"), body, 9, mix(accent, .25, "000000"), True)
    _font(of("Box Text", "Table Text"), body, 10, ink)
    _space(of("Box Text"), 0, 3, 1.14)
    _font(of("Quote"), heads, 15, accent, False, look != "modern")
    _space(of("Quote"), 0, 4, 1.2)
    _font(of("Contents Heading"), heads, 20, accent, bold)
    _space(of("Contents Heading"), 0, 12)
    for name in ("List Bullet", "List Number"):
        _space(of(name), 0, 4, 1.14)
        old = of(name).element.get_or_add_pPr().find(qn("w:numPr"))
        if old is not None:
            old.getparent().remove(old)
    for level in (1, 2, 3):
        toc = of(f"TOC {level}")
        _font(toc, body, 11 if level == 1 else 10, ink if level == 1 else "59616C", level == 1)
        _space(toc, 8 if level == 1 else 1, 2, 1.0)
        toc.paragraph_format.left_indent = Pt((0, 0, 14, 30)[level])
        p = toc.element.get_or_add_pPr()
        tabs = element("w:tabs")
        tabs.append(element("w:tab", val="right", leader="dot", pos=wide))
        p.insert_element_before(tabs, "w:spacing", "w:ind", "w:jc", "w:rPr")
    for name in ("Header", "Footer"):
        _font(of(name), body, 8.5, "6A727D")


# Lists: bullets, numbers and headings with numbers

class Lists:
    BULLET, NUMBER, CHECK, HEADS = 91, 92, 93, 94

    def __init__(self, doc, accent, body):
        self.root, self.next = doc.part.numbering_part.element, 200
        dot = lambda sign, font: (f'<w:numFmt w:val="bullet"/><w:lvlText w:val="{sign}"/><w:lvlJc w:val="left"/>', font)
        kinds = {
            self.BULLET: [dot("•", body), dot("–", body)],
            self.CHECK: [dot("✓", "Segoe UI Symbol"), dot("–", body)],
            self.NUMBER: [('<w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:lvlJc w:val="left"/>', body),
                          ('<w:numFmt w:val="lowerLetter"/><w:lvlText w:val="%2)"/><w:lvlJc w:val="left"/>', body)],
        }
        for ident, levels in kinds.items():
            inner = "".join(
                f'<w:lvl w:ilvl="{i}"><w:start w:val="1"/>{how}<w:pPr><w:ind w:left="{340 + 340 * i}" w:hanging="340"/></w:pPr>'
                f'<w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:cs="{font}"/><w:b/><w:color w:val="{accent}"/></w:rPr></w:lvl>'
                for i, (how, font) in enumerate(levels))
            self._add(ident, "hybridMultilevel", inner)
            self._add(ident + 10, "hybridMultilevel", inner.replace(f'w:color w:val="{accent}"', 'w:color w:val="FFFFFF"'))
        heads = "".join(
            f'<w:lvl w:ilvl="{i}"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:pStyle w:val="Heading{i + 1}"/><w:suff w:val="tab"/>'
            f'<w:lvlText w:val="{".".join(f"%{n + 1}" for n in range(i + 1))}"/><w:lvlJc w:val="left"/>'
            f'<w:pPr><w:tabs><w:tab w:val="num" w:pos="{640 if i < 2 else 760}"/></w:tabs><w:ind w:left="{640 if i < 2 else 760}" w:hanging="{640 if i < 2 else 760}"/></w:pPr></w:lvl>' for i in range(3))
        self._add(self.HEADS, "multilevel", heads)
        self.heads = self.fresh(self.HEADS, False)

    def _add(self, ident, kind, inner):
        made = parse_xml(f'<w:abstractNum {nsdecls("w")} w:abstractNumId="{ident}"><w:multiLevelType w:val="{kind}"/>{inner}</w:abstractNum>')
        first = self.root.find(qn("w:num"))
        first.addprevious(made) if first is not None else self.root.append(made)

    def fresh(self, kind, restart=True, white=False):
        """A list of its own, which begins at 1."""
        self.next += 1
        kind += 10 if white else 0
        over = '<w:lvlOverride w:ilvl="0"><w:startOverride w:val="1"/></w:lvlOverride>' if restart else ""
        self.root.append(parse_xml(f'<w:num {nsdecls("w")} w:numId="{self.next}"><w:abstractNumId w:val="{kind}"/>{over}</w:num>'))
        return self.next


def numbered(properties, num, level=0):
    n = element("w:numPr")
    n.append(element("w:ilvl", val=level))
    n.append(element("w:numId", val=num))
    properties.insert_element_before(n, "w:suppressLineNumbers", "w:pBdr", "w:shd", "w:tabs", "w:suppressAutoHyphens", "w:kinsoku",
                                     "w:spacing", "w:ind", "w:contextualSpacing", "w:jc", "w:outlineLvl", "w:rPr")


# Fields and bookmarks

def field(paragraph, code, shown="1", tone=None):
    """A field Word can work out again, with what it shows until then."""
    was = len(paragraph.runs)
    begin = paragraph.add_run()
    begin._r.append(element("w:fldChar", fldCharType="begin"))
    said = OxmlElement("w:instrText")
    said.set(qn("xml:space"), "preserve")
    said.text = f" {code} "
    paragraph.add_run()._r.append(said)
    paragraph.add_run()._r.append(element("w:fldChar", fldCharType="separate"))
    run = paragraph.add_run(shown)
    paragraph.add_run()._r.append(element("w:fldChar", fldCharType="end"))
    for part in paragraph.runs[was:] if tone else []:  # All of it, or the colour is lost when Word works it out.
        part.font.color.rgb = RGBColor.from_string(tone)
    return run


def bookmark(paragraph, name, number):
    start, end = element("w:bookmarkStart", id=number, name=name), element("w:bookmarkEnd", id=number)
    first = next((c for c in paragraph._p if c.tag != qn("w:pPr")), None)
    first.addprevious(start) if first is not None else paragraph._p.append(start)
    paragraph._p.append(end)


# Charts that Word can edit

def _tones(accent):
    return [accent, "D98A1F", mix(accent, .5), "4B5563", "2F8F6B", "B8443C", mix("D98A1F", .5)]


def chart_part(doc, kind, names, rows, accent, body, unit, number):
    """A chart as Word keeps it, with its numbers in a small Excel file inside; gives the relationship."""
    try:
        from pptx.chart.chart import Chart
        from pptx.chart.data import CategoryChartData
        from pptx.dml.color import RGBColor as Tone
        from pptx.enum.chart import XL_CHART_TYPE as X, XL_LABEL_POSITION as At, XL_LEGEND_POSITION as Side
        from pptx.oxml import parse_xml as read
        from pptx.util import Pt as Size
    except ImportError:
        raise SystemExit("aureoword: charts need python-pptx. In the app: aureo add office. Elsewhere: pip install python-pptx")
    kinds = {"column": X.COLUMN_CLUSTERED, "bar": X.BAR_CLUSTERED, "stack": X.COLUMN_STACKED, "stackbar": X.BAR_STACKED,
             "line": X.LINE_MARKERS, "area": X.AREA_STACKED, "donut": X.DOUGHNUT, "pie": X.PIE}
    if kind not in kinds:
        raise SystemExit(f"aureoword: a chart can be {', '.join(kinds)}, not {kind}")
    values = [v for _, r in rows for v in r if v is not None]
    broken = any(v != int(v) for v in values)
    plain = "#,##0" + (".0" if broken else "")
    pattern = f'"{unit[0]}"{plain}"{unit[1:]}"' if unit and unit[0] in "$€£₹¥" else f'{plain}"{unit}"' if unit == "%" else f'{plain}" {unit}"' if unit else plain
    data = CategoryChartData(number_format=pattern)
    data.categories = [r[0] for r in rows]
    for i, name in enumerate(names):
        data.add_series(name, [r[1][i] for r in rows])
    space = read(data.xml_bytes(kinds[kind]))
    chart = Chart(space, None)
    chart.font.name, chart.font.size, chart.font.color.rgb = body, Size(9), Tone.from_string("4A535E")
    chart.has_title = False
    many = len(names) > 1 or kind in ("donut", "pie")
    chart.has_legend = many
    if many:
        chart.legend.position = Side.RIGHT if kind in ("donut", "pie") else Side.TOP
        chart.legend.include_in_layout = False
    plot, tones = chart.plots[0], _tones(accent)
    if kind in ("donut", "pie"):
        tones = [accent, mix(accent, .3), "D98A1F", mix(accent, .5), "4B5563", "B8443C", "7F8A96"]
        for i in range(len(rows)):
            point = plot.series[0].points[i].format
            point.fill.solid()
            point.fill.fore_color.rgb = Tone.from_string(tones[i % len(tones)])
            point.line.color.rgb = Tone.from_string("FFFFFF")
    else:
        for series, tone in zip(plot.series, tones * 3):
            if kind == "line":
                series.smooth = False
                series.format.line.width, series.format.line.color.rgb = Size(2.25), Tone.from_string(tone)
                series.marker.size = 6
                series.marker.format.fill.solid()
                series.marker.format.fill.fore_color.rgb = Tone.from_string(tone)
                series.marker.format.line.color.rgb = Tone.from_string("FFFFFF")
            else:
                series.format.fill.solid()
                series.format.fill.fore_color.rgb = Tone.from_string(tone)
        if kind not in ("line", "area"):
            plot.gap_width = 55 if len(names) == 1 or kind.startswith("stack") else 70
            plot.overlap = 100 if kind.startswith("stack") else -5
        across, up = chart.category_axis, chart.value_axis
        across.format.line.color.rgb = Tone.from_string("B9C0C9")
        across.has_major_gridlines = False
        up.format.line.fill.background()
        up.major_gridlines.format.line.color.rgb = Tone.from_string("E3E6EA")
        if kind.endswith("bar"):
            across.reverse_order = True
            up.visible = up.has_major_gridlines = False
        up.tick_labels.number_format = pattern.replace("#,##0.0", "#,##0") if max(values) > 8 else pattern
        up.tick_labels.number_format_is_linked = False
    small = len(rows) * len(names) <= 14 and kind != "area"
    if small or kind in ("donut", "pie"):
        plot.has_data_labels = True
        labels = plot.data_labels
        labels.font.size, labels.number_format, labels.number_format_is_linked = Size(9), pattern, False
        labels.show_value = True
        if kind in ("column", "bar"):
            labels.position = At.OUTSIDE_END
            if len(names) == 1:  # The bars carry their numbers, so the axis is not needed.
                up.visible = up.has_major_gridlines = False
        elif kind == "line":
            labels.position = At.ABOVE
        if kind.startswith("stack") or kind in ("donut", "pie"):
            labels.font.color.rgb = Tone.from_string("FFFFFF")
            labels.font.bold = True
    from lxml import etree
    package = doc.part.package
    sheet = Part(PackURI(f"/word/embeddings/chart{number}.xlsx"), "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                 data._workbook_writer.xlsx_blob, package)
    part = Part(PackURI(f"/word/charts/chart{number}.xml"), "application/vnd.openxmlformats-officedocument.drawingml.chart+xml", b"", package)
    link = part.relate_to(sheet, RT.PACKAGE)
    c = "http://schemas.openxmlformats.org/drawingml/2006/chart"
    for old in space.findall(f"{{{c}}}externalData"):
        space.remove(old)
    frame = space.find(f"{{{c}}}roundedCorners")
    if frame is None:
        frame = etree.Element(f"{{{c}}}roundedCorners")
        space.insert(1 if space.find(f"{{{c}}}date1904") is not None else 0, frame)
    frame.set("val", "0")
    space.find(f"{{{c}}}chart").addnext(read(
        f'<c:spPr xmlns:c="{c}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>'))
    outer = etree.SubElement(space, f"{{{c}}}externalData")
    outer.set("{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id", link)
    etree.SubElement(outer, f"{{{c}}}autoUpdate").set("val", "0")
    part._blob = etree.tostring(space, xml_declaration=True, encoding="UTF-8", standalone=True)
    return doc.part.relate_to(part, RT.CHART)


def chart_xml(link, wide, high, number, words):
    words = re.sub(r"[<>&\"]", " ", words)
    return parse_xml(
        f'<w:drawing {nsdecls("w", "wp", "a", "r")}><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{wide}" cy="{high}"/>'
        f'<wp:docPr id="{500 + number}" name="Chart {number}" descr="{words}"/><wp:cNvGraphicFramePr/><a:graphic>'
        '<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart">'
        f'<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="{link}"/>'
        '</a:graphicData></a:graphic></wp:inline></w:drawing>')


# The cover

def cover_picture(kind, ground, tone, seed, wide, high):
    """The drawing of aureodoc's covers as a PNG for the whole page."""
    from PIL import Image, ImageDraw

    import aureodoc_parts
    scale, w, h = 12, 210, round(210 * high / wide)
    random.seed(zlib.crc32(seed.encode()))
    sheet = Image.new("RGB", (w * scale, h * scale), "#" + ground)
    pen = ImageDraw.Draw(sheet)
    get = lambda tag, name, usual="0": (re.search(rf'\b{name}="([^"]*)"', tag) or [0, usual])[1]
    for tag in re.findall(r"<(?:polyline|circle|rect|line|path)\b[^>]*>", aureodoc_parts.art(kind, "#" + tone, seed, w, h)):
        see = float(get(tag, "stroke-opacity", get(tag, "fill-opacity", "1")))
        ink, line = "#" + mix(ground, see, tone), max(1, round(float(get(tag, "stroke-width")) * scale))
        n = lambda name: float(get(tag, name)) * scale
        if tag.startswith("<polyline"):
            points = [tuple(float(v) * scale for v in p.split(",")) for p in get(tag, "points").split()]
            pen.line(points, fill=ink, width=line, joint="curve")
        elif tag.startswith("<path"):  # A quarter of a circle: centre, one end, radius, other end.
            v = [float(x) * scale for x in re.findall(r"-?[\d.]+", get(tag, "d"))]
            turn = round(math.degrees(math.atan2(v[3] - v[1], v[2] - v[0])))
            pen.pieslice((v[0] - v[4], v[1] - v[4], v[0] + v[4], v[1] + v[4]), turn, turn + 90, fill=ink)
        elif tag.startswith("<line"):
            pen.line((n("x1"), n("y1"), n("x2"), n("y2")), fill=ink, width=line)
        elif tag.startswith("<rect"):
            pen.rectangle((n("x"), n("y"), n("x") + n("width"), n("y") + n("height")), fill=ink)
        else:
            x, y, r = n("cx"), n("cy"), n("r")
            hollow = get(tag, "fill") == "none"
            pen.ellipse((x - r, y - r, x + r, y + r), fill=None if hollow else ink, outline=ink if hollow else None, width=line)
    sheet = sheet.resize((w * scale // 2, h * scale // 2), Image.LANCZOS).quantize(128)
    out = io.BytesIO()
    sheet.save(out, "PNG", optimize=True)
    out.seek(0)
    return out


def behind(run, picture, wide, high):
    """A picture over the whole page, behind the text."""
    run.add_picture(picture, width=wide, height=high)
    inline = run._r.find(".//" + qn("wp:inline"))
    anchor = parse_xml(
        f'<wp:anchor {nsdecls("wp", "a", "r")} distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" behindDoc="1" '
        'locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/>'
        '<wp:positionH relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionH>'
        '<wp:positionV relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionV></wp:anchor>')
    for child in list(inline):
        if child.tag == qn("wp:docPr"):
            anchor.append(parse_xml(f'<wp:wrapNone {nsdecls("wp")}/>'))
        anchor.append(child)
    inline.getparent().replace(inline, anchor)


# The rest

def rows_of(text):
    """CSV text as rows; the sign between is a tab, | or ; when the first line has one."""
    lines = [line.strip() for line in text.strip().splitlines() if line.strip()]
    sign = next((s for s in "\t|;" if s in lines[0]), ",")
    return [[cell.strip() for cell in row] for row in csv.reader(lines, delimiter=sign, skipinitialspace=True)]


def blocks(markdown):
    """Markdown as calls of the document: the name of the method and what it is given."""
    for block in filter(str.strip, re.split(r"\n\s*\n", re.sub(r"(?m)^(#{1,3} .*)$", r"\n\1\n", markdown.strip("\n")))):
        lines = [line.rstrip() for line in block.strip("\n").splitlines() if line.strip()]
        first, head = lines[0].lstrip(), re.match(r"(#{1,3}) +(.*)", lines[0].lstrip())
        if head:
            yield "heading", (head[2].strip("# "), len(head[1]))
        elif first.startswith("|"):
            rows = [[c.strip() for c in line.strip().strip("|").split("|")] for line in lines]
            yield "table", ([r for r in rows if not all(re.fullmatch(r":?-+:?", c) for c in r)],)
        elif first.startswith(">"):
            yield "quote", (" ".join(line.lstrip("> ") for line in lines),)
        elif re.match(r"([-*•]|\d+[.)]) ", first):
            items = []
            for line in lines:
                found = re.match(r"(\s*)(?:[-*•]|\d+[.)]) +(.*)", line)
                deep = bool(items) and isinstance(items[-1], list)
                if not found:  # The line before goes on.
                    (items[-1] if deep else items)[-1] += " " + line.strip()
                elif len(found[1]) > 1 and items:
                    items[-1].append(found[2]) if deep else items.append([found[2]])
                else:
                    items.append(found[2])
            yield "steps" if first[0].isdigit() else "bullets", (items,)
        else:
            yield "text", (" ".join(line.strip() for line in lines),)


def running(section, left, foot, wide, accent):
    """The title and the chapter above, a name and the page number below; not on the first page."""
    section.different_first_page_header_footer = True
    for place, side in ((section.header, "bottom"), (section.footer, "top")):
        p = place.paragraphs[0]
        p.style.paragraph_format.tab_stops.clear_all()
        p.paragraph_format.tab_stops.add_tab_stop(wide, WD_TAB_ALIGNMENT.RIGHT)
        edge(p, side, 4, 5, "D9DDE2")
        if side == "bottom":
            p.add_run(left + "\t")
            field(p, 'STYLEREF "heading 1"', "")
        else:
            p.add_run(foot + "\t")
            run = field(p, "PAGE", "2")
            run.bold, run.font.color.rgb = True, RGBColor.from_string(accent)


def _with_word(path, names):
    """The pages of the bookmarks as Word itself sees them (Windows, when Word and pywin32 are there)."""
    from win32com.client import DispatchEx
    word = DispatchEx("Word.Application")
    word.DisplayAlerts = 0
    try:
        doc = word.Documents.Open(os.path.abspath(path), False, True)
        return [doc.Bookmarks(n).Range.Information(3) for n in names], doc.ComputeStatistics(2)
    finally:
        word.Quit(False)


def _with_office(path, titles):
    """The same with LibreOffice: its PDF is read page by page."""
    with tempfile.TemporaryDirectory() as room:
        subprocess.run(["soffice", f"-env:UserInstallation=file://{room}/own", "--headless", "--convert-to", "pdf", "--outdir", room, path],
                       capture_output=True, timeout=240, check=True)
        made = os.path.join(room, os.path.splitext(os.path.basename(path))[0] + ".pdf")
        text = subprocess.run(["pdftotext", "-layout", made, "-"], capture_output=True, timeout=60, check=True).stdout.decode("utf8", "replace")
    near = lambda s: re.sub(r"\W+", "", s).lower()
    pages = [[near(line) for line in page.splitlines()] for page in text.split("\f")]
    pages = pages[:-1] if not any(pages[-1]) else pages
    out, at = [], 0
    for number, title, after in titles:
        want, at = near(number + title), max(at, after)
        # A long heading breaks into several lines, so its beginning is enough.
        hit = next((i for i in range(at, len(pages)) if any(line and (line == want or len(line) > 14 and want.startswith(line)) for line in pages[i][2:])), at)
        out.append(hit + 1)
        at = hit
    return out, len(pages)


def places(path, outline, after):
    """The page of every heading and how many pages there are, or None when nothing here can tell."""
    try:
        if sys.platform == "win32":
            return _with_word(path, [o[3] for o in outline])
        if shutil.which("soffice") and shutil.which("pdftotext"):
            return _with_office(path, [(o[1], o[2], after) for o in outline])
    except Exception as e:  # Only the numbers are missing then; Word puts them in.
        print(f"aureoword: the pages could not be counted ({type(e).__name__})")
    return None
