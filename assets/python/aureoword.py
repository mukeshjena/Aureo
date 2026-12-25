"""Word documents like a good office makes them: real styles, a table of contents, captions, charts Word can edit.

    from aureoword import Doc
    d = Doc("proposal.docx", title="A new depot", subtitle="Proposal", by="Northwind", date="May 2026", cover="waves", toc=True)
    d.write('''# Why now ... ''')          Markdown: # headings, lists, | tables |, > quotes, **bold**, [@1] sources
    d.table("Item, Cost\\nLand, 120", caption="What it costs")
    d.save()
"""

import datetime
import os
import re
from functools import partialmethod

try:
    from docx import Document
    from docx.enum.table import WD_ALIGN_VERTICAL as UP, WD_TABLE_ALIGNMENT
    from docx.enum.text import WD_ALIGN_PARAGRAPH as ALIGN, WD_BREAK, WD_TAB_ALIGNMENT as TAB, WD_TAB_LEADER
    from docx.opc.constants import RELATIONSHIP_TYPE as RT
    from docx.oxml.ns import qn
    from docx.shared import Emu, Mm, Pt, RGBColor
except ImportError:
    raise SystemExit("aureoword needs python-docx. In the app: aureo add office. Elsewhere: pip install python-docx python-pptx pillow")

import aureoword_parts as parts
from aureoease import easy, thin as thin_of
from aureoword_parts import element, field, mix, shade

INLINE = re.compile(r"\*\*(?P<bold>.+?)\*\*|(?<![\w*])\*(?P<slant>[^*\s][^*]*?)\*(?!\w)|`(?P<code>[^`]+)`"
                    r"|\[(?P<text>[^\]]+)\]\((?P<url>[^)\s]+)\)|\[@(?P<cite>[\d,\s@]+)\]|\[#(?P<ref>[\w-]+)\]")
FIGURE = re.compile(r"[-+−(]?\s*[$€£₹¥]?\s*[-+−]?\d[\d,.\s]*\s*([^\d\s,.;]{1,6})?\)?|[-–—]|n/a", re.I)


@easy
class Doc:
    def __init__(self, path, title, subtitle="", by="", date="", kicker="", look="modern", accent="1F4E79", cover=None,
                 toc=False, numbers=False, header="", footer="", paper="A4", chapters=False, language="en-GB"):
        if look not in parts.LOOKS:
            raise SystemExit(f"aureoword: look can be {', '.join(parts.LOOKS)}, not {look}")
        self.path, self.title, self.look, self.accent = path, title, look, parts.colour(accent)
        self.numbers, self.date = numbers, date or datetime.date.today().strftime("%d %B %Y").lstrip("0")
        self.doc = Document()
        self.body, self.heads = parts.LOOKS[look][:2]
        s = self.doc.sections[0]
        s.page_width, s.page_height = (Mm(210), Mm(297)) if paper.upper() == "A4" else (Mm(215.9), Mm(279.4))
        s.left_margin = s.right_margin = Mm(25)
        s.top_margin, s.bottom_margin, s.header_distance, s.footer_distance = Mm(27), Mm(24), Mm(12), Mm(11)
        self.wide = s.page_width - s.left_margin - s.right_margin
        parts.styles(self.doc, look, self.accent, self.wide // 635)
        self.lists = parts.Lists(self.doc, self.accent, self.body)
        if numbers:
            for level in (1, 2, 3):
                parts.numbered(self.doc.styles[f"Heading {level}"].element.get_or_add_pPr(), self.lists.heads, level - 1)
        if chapters:
            self.doc.styles["Heading 1"].paragraph_format.page_break_before = True
        lang = element("w:lang", val=language)
        self.doc.styles["Normal"].element.get_or_add_rPr().append(lang)
        about = self.doc.core_properties
        about.title, about.subject, about.author, about.comments, about.language = title, subtitle, by, "", language
        self.marks, self.levels, self.outline, self.begins = 0, [0, 0, 0], [], []
        self.count, self.named, self.refs = {"Figure": 0, "Table": 0}, {}, []
        self.cited, self.listed, self.charts, self.said, self.faults, self.toc, self.turn = set(), 0, 0, [], [], None, False
        parts.running(s, header or title, footer or by, self.wide, self.accent)
        if cover:
            self._cover(s, cover, kicker, subtitle, by)
        else:
            self._head(kicker, subtitle, by)
        if toc:
            self._contents(toc if isinstance(toc, int) and toc is not True else 2, bool(cover))

    # Words

    def _words(self, p, text, tone=None, size=None):
        """Text with **bold**, *italic*, `code`, [links](https://...), [@1] and [#id]."""
        text, at = str(text), 0
        self.said.append(text)

        def run(words, link=None, **how):
            r = p.add_run(words)
            r.bold, r.italic = how.get("bold"), how.get("italic")
            if how.get("code"):
                r.font.name, r.font.size = "Consolas", Pt((size or 10.5) - .5)
            elif size:
                r.font.size = Pt(size)
            if tone or link is not None:
                r.font.color.rgb = RGBColor.from_string(tone or self.accent)
            if link is not None:
                h = element("w:hyperlink")
                if link.startswith("#"):
                    h.set(qn("w:anchor"), link[1:])
                else:
                    h.set(qn("r:id"), p.part.relate_to(link, RT.HYPERLINK, is_external=True))
                    r.font.underline = True
                p._p.append(h)
                h.append(r._r)
            return r
        for m in INLINE.finditer(text):
            if m.start() > at:
                run(text[at:m.start()])
            at = m.end()
            if m["bold"]:
                run(m["bold"], bold=True)
            elif m["slant"]:
                run(m["slant"], italic=True)
            elif m["code"]:
                run(m["code"], code=True)
            elif m["url"]:
                run(m["text"], link=m["url"])
            elif m["cite"]:
                for i, n in enumerate(re.findall(r"\d+", m["cite"])):
                    self.cited.add(int(n))
                    run(f"[{n}]", link=f"#source_{n}").font.superscript = True
            else:
                self.refs.append((field(p, f"REF ref_{m['ref'].replace('-', '_')} \\h", m["ref"], self.accent), m["ref"]))
        if at < len(text):
            run(text[at:])
        return p

    def _p(self, text="", style="Normal", box=None):
        p = self._turned((box or self.doc).add_paragraph(style=style))
        return self._words(p, text) if text else p

    def _turned(self, p):
        """After page() the next paragraph begins a new page, without an empty line at its top."""
        if self.turn:
            p.paragraph_format.page_break_before, self.turn = True, False
        return p

    def _mark(self, p, name):
        self.marks += 1
        parts.bookmark(p, name, self.marks)

    def heading(self, text, level=1):
        p = self._turned(self.doc.add_heading(level=level))
        self._words(p, text)
        self.levels = [n if i < level - 1 else n + 1 if i == level - 1 else 0 for i, n in enumerate(self.levels)]
        name = f"_Toc{260000 + len(self.outline)}"
        self._mark(p, name)
        number = ".".join(map(str, self.levels[:level])) if self.numbers else ""
        if self.outline and level > self.outline[-1][0] + 1:
            self.faults.append(f'"{text}" is a level {level} heading below a level {self.outline[-1][0]} one: do not skip a level')
        self.outline.append((level, number, re.sub(r"[*`]", "", text), name))
        if level == 1:
            self.begins.append(len(self.said))
        return p

    h1, h2, h3 = heading, partialmethod(heading, level=2), partialmethod(heading, level=3)

    def text(self, text):
        return self._p(text)

    def lead(self, text):
        return self._p(text, "Lead")

    def quote(self, text, who=""):
        cell = self._grid(1, [self.wide // 635], (40, 240, 40, 200)).rows[0].cells[0]
        self._edges(cell, left=(24, self.accent))
        cell.paragraphs[0].style = "Quote"
        self._words(cell.paragraphs[0], text)
        if who:
            self._words(cell.add_paragraph(style="Table Text"), who, "6A727D")
        self._after()

    def _list(self, items, kind, style, box=None, tone=None):
        num = self.lists.fresh(kind, white=tone)
        for item in items:
            deep = isinstance(item, (list, tuple))
            for one in item if deep else [item]:
                p = self._words((box or self.doc).add_paragraph(style=style), one, tone)
                parts.numbered(p._p.get_or_add_pPr(), num, int(deep))
        if items and not box:
            p.paragraph_format.space_after = Pt(11)

    def bullets(self, items):
        """A list; a list inside the list is one step further in."""
        self._list(items, parts.Lists.BULLET, "List Bullet")

    def steps(self, items):
        self._list(items, parts.Lists.NUMBER, "List Number")

    def checks(self, items):
        self._list(items, parts.Lists.CHECK, "List Bullet")

    def page(self):
        """What comes next begins on a new page."""
        self.turn = True

    # Tables

    def _grid(self, rows, widths, gap=(60, 100, 60, 100)):
        t = self.doc.add_table(rows, len(widths))
        t.alignment, t.autofit = WD_TABLE_ALIGNMENT.LEFT, False
        pr = t._tbl.tblPr
        for tag in ("w:tblStyle", "w:tblW", "w:tblInd"):
            for old in pr.findall(qn(tag)):
                pr.remove(old)
        pr.insert(0, element("w:tblW", w=sum(widths), type="dxa"))
        pr.insert_element_before(element("w:tblInd", w=gap[1], type="dxa"), "w:tblBorders", "w:shd", "w:tblLayout", "w:tblCellMar", "w:tblLook")
        room = element("w:tblCellMar")
        for side, size in zip(("top", "left", "bottom", "right"), gap):
            room.append(element("w:" + side, w=size, type="dxa"))
        pr.append(room)
        for col, wide in zip(t._tbl.tblGrid.findall(qn("w:gridCol")), widths):
            col.set(qn("w:w"), str(wide))
        for row in t.rows:
            row._tr.get_or_add_trPr().append(element("w:cantSplit"))
            for cell, wide in zip(row.cells, widths):
                cell.width = Emu(wide * 635)
        return t

    def _edges(self, cell, **sides):
        pr = cell._tc.get_or_add_tcPr()
        box = pr.find(qn("w:tcBorders"))
        if box is None:
            box = element("w:tcBorders")
            pr.append(box)
        for side in ("top", "left", "bottom", "right"):
            if side in sides:
                size, tone = sides[side]
                box.append(element("w:" + side, val="single", sz=size, space=0, color=tone))

    def _shares(self, columns, widths):
        total = self.wide // 635
        if widths:
            return [round(total * w / sum(widths)) for w in widths]
        need = []
        for col in columns:
            col = [re.sub(r"[*`]", "", str(c)) for c in col]
            word = max((len(w) for c in col for w in c.split()), default=1)
            need.append((max(word, 5) + 3, min(max(len(c) for c in col), 46) + 3))
        least, best = sum(n[0] for n in need), sum(n[1] for n in need)
        part = min(1, max(0, (95 - least) / max(1, best - least)))
        size = [a + (b - a) * part for a, b in need]
        out = [round(total * s / sum(size)) for s in size]
        out[-1] += total - sum(out)
        return out

    def table(self, data, caption="", source="", total=False, widths=None, id=None, marked=()):
        """`data`: rows, or CSV text; the first row is the head. Columns of numbers stand on the right by themselves."""
        rows = [list(map(str, r)) for r in (parts.rows_of(data) if isinstance(data, str) else data)]
        cols = max(len(r) for r in rows)
        rows = [r + [""] * (cols - len(r)) for r in rows]
        right = [any(r[c].strip() for r in rows[1:]) and all(not r[c].strip() or FIGURE.fullmatch(re.sub(r"\*\*", "", r[c]).strip()) for r in rows[1:]) for c in range(cols)]
        if caption:
            self._caption("Table", caption, id)
        t = self._grid(len(rows), self._shares(list(zip(*rows)), widths))
        t.rows[0]._tr.get_or_add_trPr().append(element("w:tblHeader"))
        for r, (row, said) in enumerate(zip(t.rows, rows)):
            last = total and r == len(rows) - 1
            for c, cell in enumerate(row.cells):
                p = cell.paragraphs[0]
                p.style = "Table Head" if r == 0 else "Table Text"
                self._words(p, f"**{said[c]}**" if last and said[c] and "**" not in said[c] else said[c])
                p.alignment = ALIGN.RIGHT if right[c] else ALIGN.LEFT
                p.paragraph_format.keep_with_next = r < 1 or r in (len(rows) - 2, len(rows) - 3) or len(rows) < 9 and r < len(rows) - 1 or bool(source) and r == len(rows) - 1
                cell.vertical_alignment = UP.BOTTOM if r == 0 else UP.TOP
                if r == 0:
                    self._edges(cell, bottom=(12, self.accent))
                elif last:
                    self._edges(cell, top=(8, self.accent), bottom=(8, self.accent))
                else:
                    self._edges(cell, bottom=(4, "D9DDE2"))
                if last or r in marked:
                    shade(cell._tc.get_or_add_tcPr(), mix(self.accent, .91))
        self._after(source)

    def _after(self, source=""):
        p = self._p(f"Source: {source}" if source and not source.lower().startswith(("source", "note")) else source, "Source Note")
        if not source:
            p.paragraph_format.space_before = p.paragraph_format.space_after = Pt(0)
            p.paragraph_format.line_spacing = Pt(12)

    def facts(self, pairs):
        """What belongs together in two columns: [("Client", "Northwind"), ...]"""
        total = self.wide // 635
        t = self._grid(len(pairs), [round(total * .28), total - round(total * .28)])
        for row, (name, value) in zip(t.rows, pairs):
            for cell, said, tone in zip(row.cells, (name, value), ("6A727D", None)):
                cell.paragraphs[0].style = "Table Text"
                self._words(cell.paragraphs[0], said, tone)
                self._edges(cell, bottom=(4, "D9DDE2"))
        self._after()

    def numbers_row(self, pairs):
        """Two to four large numbers side by side: [("4.2 M", "tickets a year"), ...]"""
        total = self.wide // 635
        t = self._grid(1, [total // len(pairs)] * len(pairs), (140, 160, 140, 120))
        for i, (cell, (big, small)) in enumerate(zip(t.rows[0].cells, pairs)):
            shade(cell._tc.get_or_add_tcPr(), mix(self.accent, .91))
            self._edges(cell, top=(18, self.accent), left=(36 if i else 0, "FFFFFF"))
            p = cell.paragraphs[0]
            p.style = "Table Text"
            r = p.add_run(str(big))
            r.font.name, r.font.size, r.font.color.rgb, r.bold = self.heads, Pt(22 if len(pairs) < 5 else 16), RGBColor.from_string(self.accent), True
            self._words(cell.add_paragraph(style="Table Text"), small)
            self.said.append(str(big))
        self._after()

    def box(self, title="", text="", kind="note"):
        """A box: note, tip, warn or key. `text` can be a list, then it becomes one."""
        ground, tone = {"note": (mix(self.accent, .92), self.accent), "key": (self.accent, "FFFFFF"),
                        "tip": parts.TONES["tip"], "warn": parts.TONES["warn"]}[kind]
        t = self._grid(1, [self.wide // 635], (140, 220, 120, 200))
        cell = t.rows[0].cells[0]
        shade(cell._tc.get_or_add_tcPr(), ground)
        self._edges(cell, left=(36, tone if kind != "key" else self.accent))
        white = "FFFFFF" if kind == "key" else None
        first = cell.paragraphs[0]
        first.style = "Box Text"
        if title:
            self._words(first, f"**{title}**", tone, 11)
        if isinstance(text, (list, tuple)):
            self._list(text, parts.Lists.BULLET, "Box Text", cell, white)
        else:
            for i, piece in enumerate(filter(None, re.split(r"\n\s*\n", text.strip()))):
                p = first if not title and i == 0 else cell.add_paragraph(style="Box Text")
                self._words(p, " ".join(piece.split()), white)
        self._after()

    def sign(self, people):
        """Places to sign: [("For the client", "Name, role"), ...]"""
        total = self.wide // 635
        t = self._grid(1, [total // len(people)] * len(people), (60, 0, 60, 360))
        for cell, (party, who) in zip(t.rows[0].cells, people):
            self._words(cell.paragraphs[0], f"**{party}**")
            for label in ("Signature", "Name", "Date"):
                p = cell.add_paragraph(style="Table Text")
                p.paragraph_format.space_before = Pt(26 if label == "Signature" else 14)
                p.paragraph_format.tab_stops.add_tab_stop(Emu((total // len(people) - 360) * 635), TAB.RIGHT, WD_TAB_LEADER.LINES)
                self._words(p, f"{label}: {who if label == 'Name' and who else ''}")
                p.add_run("\t")
        self._after()

    # Figures

    def _caption(self, kind, text, id=None):
        self.count[kind] += 1
        p = self._turned(self.doc.add_paragraph(style="Caption"))
        p.add_run(f"{kind} ").font.color.rgb = RGBColor.from_string(self.accent)
        field(p, f"SEQ {kind} \\* ARABIC", str(self.count[kind]), self.accent)
        if id:
            self.named[id] = f"{kind} {self.count[kind]}"
            self._mark(p, f"ref_{id.replace('-', '_')}")
        p.add_run("  ")
        self._words(p, text)

    def chart(self, kind, data, caption="", source="", unit="", height=70, width=1.0, id=None):
        """A chart Word can edit. `data`: CSV text, the first line is the head. column, bar, stack, stackbar, line, area, donut."""
        rows = parts.rows_of(data) if isinstance(data, str) else [list(r) for r in data]
        try:
            values = [(str(r[0]), [None if str(v).strip() == "" else float(str(v).replace(",", "").strip("%$€£₹ ")) for v in r[1:]]) for r in rows[1:]]
        except ValueError as e:
            raise SystemExit(f"aureoword: a chart needs plain numbers after the first column ({e})")
        if caption:
            self._caption("Figure", caption, id)
        self.charts += 1
        link = parts.chart_part(self.doc, kind, [str(n) for n in rows[0][1:]], values, self.accent, self.body, unit, self.charts)
        p = self.doc.add_paragraph()
        p.paragraph_format.space_after, p.paragraph_format.keep_with_next = Pt(2), bool(source)
        p.add_run()._r.append(parts.chart_xml(link, int(self.wide * width), int(Mm(height)), self.charts, caption or kind))
        self._after(source)

    def picture(self, file, caption="", source="", width=1.0, id=None):
        if not os.path.exists(file):
            raise SystemExit(f"aureoword: there is no picture {file}")
        if caption:
            self._caption("Figure", caption, id)
        p = self.doc.add_paragraph()
        p.paragraph_format.space_after, p.paragraph_format.keep_with_next = Pt(2), bool(source)
        shown = p.add_run().add_picture(file, width=int(self.wide * width))
        tallest = Mm(200)
        if shown.height > tallest:
            shown.width, shown.height = int(shown.width * tallest / shown.height), tallest
        shown._inline.docPr.set("descr", caption or os.path.basename(file))
        self._after(source)

    def sources(self, items, title="Sources"):
        """The list the [@1] in the text point to, in their order."""
        if title:
            self.h1(title)
        for i, item in enumerate(items, 1):
            p = self.doc.add_paragraph(style="Table Text")
            p.paragraph_format.left_indent, p.paragraph_format.first_line_indent = Pt(24), Pt(-24)
            p.paragraph_format.space_after = Pt(5)
            p.paragraph_format.tab_stops.add_tab_stop(Pt(24))
            p.add_run(f"{i}.").bold = True
            self._mark(p, f"source_{i}")
            p.add_run("\t")
            self._words(p, re.sub(r"(?<![(\[])(https?://[^\s)]+[^\s).,;])", r"[\1](\1)", item))
        self.listed = len(items)

    def write(self, markdown):
        """Long text as Markdown: headings, paragraphs, lists, tables, quotes."""
        for kind, what in parts.blocks(markdown):
            getattr(self, kind)(*what)

    # The first pages

    def _cover(self, section, kind, kicker, subtitle, by):
        wide, high = section.page_width, section.page_height
        dark = mix(self.accent, .35, "0B0F14")
        holder = self.doc.add_paragraph()
        holder.paragraph_format.space_after = Pt(0)
        if os.path.exists(str(kind)):
            parts.behind(holder.add_run(), kind, wide, high)
        else:
            if kind is not True and kind not in ("waves", "arcs", "bars", "rings", "dots", "grid"):
                raise SystemExit(f"aureoword: cover can be waves, arcs, bars, rings, dots, grid or a picture for the whole page, not {kind}")
            parts.behind(holder.add_run(), parts.cover_picture("waves" if kind is True else kind, dark, mix(self.accent, .55), self.title, wide, high), wide, high)
        pale = mix(self.accent, .72)
        top = self._words(self.doc.add_paragraph(), (kicker or " ").upper(), pale, 11)
        top.paragraph_format.space_before = Pt(34)
        self._words(self.doc.add_paragraph(style="Title"), self.title, "FFFFFF")
        if subtitle:
            self._words(self.doc.add_paragraph(style="Subtitle"), subtitle, pale)
        last = self._words(self.doc.add_paragraph(), "   |   ".join(filter(None, (by, self.date))), "FFFFFF", 11)
        last.paragraph_format.space_before = Pt(16)
        last.add_run().add_break(WD_BREAK.PAGE)

    def _head(self, kicker, subtitle, by):
        if kicker:
            self._words(self.doc.add_paragraph(), kicker.upper(), self.accent, 10).paragraph_format.space_after = Pt(4)
        title = self._words(self.doc.add_paragraph(style="Title"), self.title, self.accent, 27)
        title.paragraph_format.space_after = Pt(4)
        if subtitle:
            self._words(self.doc.add_paragraph(style="Subtitle"), subtitle, "4A535E", 13)
        p = self._words(self.doc.add_paragraph(), "   |   ".join(filter(None, (by, self.date))), "6A727D", 9.5)
        p.paragraph_format.space_after = Pt(16)
        parts.edge(p, "bottom", 8, 8, self.accent)

    def _contents(self, depth, own_page):
        self.doc.add_paragraph("Contents", style="Contents Heading")
        self.toc = (self.doc.add_paragraph(), min(3, depth), own_page)

    def _fill(self, pages):
        """Writes the lines of the contents in place of the empty paragraph."""
        holder, depth, own_page = self.toc
        shown = [(o, page) for o, page in zip(self.outline, pages or [None] * len(self.outline)) if o[0] <= depth]
        for old in self.lines:
            old._p.getparent().remove(old._p)
        self.lines = []
        for i, ((level, number, title, name), page) in enumerate(shown):
            p = holder.insert_paragraph_before(style=f"TOC {level}")
            self.lines.append(p)
            if i == 0:
                for part in ("begin", "code", "separate"):
                    r = p.add_run()._r
                    if part == "code":
                        said = element("w:instrText")
                        said.text = f' TOC \\o "1-{depth}" \\h \\z \\u '
                        said.set("{http://www.w3.org/XML/1998/namespace}space", "preserve")
                        r.append(said)
                    else:
                        r.append(element("w:fldChar", fldCharType=part))
            if number:
                p.paragraph_format.tab_stops.add_tab_stop(Pt((0, 24, 44, 66)[level]))
            link = element("w:hyperlink", anchor=name, history=1)
            here = len(p._p)
            p.add_run((number + "\t" if number else "") + title + "\t")
            field(p, f"PAGEREF {name} \\h", str(page or ""))
            inside = list(p._p)[here:]
            p._p.append(link)
            for r in inside:
                link.append(r)
            if i == len(shown) - 1:
                p.add_run()._r.append(element("w:fldChar", fldCharType="end"))
        if not holder.runs and own_page:
            holder.add_run().add_break(WD_BREAK.PAGE)

    def save(self):
        for run, name in self.refs:
            if name not in self.named:
                self.faults.append(f"[#{name}] points to nothing: give the table or figure id=\"{name}\"")
            run.text = self.named.get(name, name)
        self.faults += [f"[@{n}] has no entry in sources()" for n in sorted(self.cited) if n > self.listed]
        self.faults += [f"source {n} is never used in the text as [@{n}]" for n in range(1, self.listed + 1) if n not in self.cited]
        words = " ".join(self.said)
        if re.search(r"lorem ipsum|\bTODO\b|\bXXX+\b", words, re.I):
            self.faults.append("there is still filler text: write the real words")
        os.makedirs(os.path.dirname(os.path.abspath(self.path)), exist_ok=True)
        self.lines, found = [], None
        if self.toc:
            self._fill(None)
        self.doc.save(self.path)
        found = parts.places(self.path, self.outline, 1 + bool(self.toc and self.toc[2])) if self.outline else None
        if self.toc:
            if found:
                self._fill(found[0])
            else:
                self.doc.settings.element.append(element("w:updateFields", val="true"))
            self.doc.save(self.path)
        print(f"Saved {self.path}: {f'{found[1]} pages, ' if found else ''}{len(words.split())} words, {len(self.outline)} headings, "
              f"{self.count['Figure']} figures and {self.count['Table']} tables with captions, {self.listed} sources")
        if self.toc and not found:
            print("The page numbers of the contents are missing here; Word asks when it opens the file and puts them in. "
                  "To have them in the file: aureo add viewer, then run this again.")
        for hole in dict.fromkeys(re.findall(r"\[[A-Z][^\]\[@#]{1,40}\]", words)):
            print(f"Still open: {hole}")
        for fault in dict.fromkeys(self.faults):
            print(f"FIX: {fault}")
        if self.toc:  # A report, not a letter.
            ends = [*self.begins[1:], len(self.said)]
            words_ = [sum(len(str(t).split()) for t in self.said[a:b]) for a, b in zip(self.begins, ends)]
            chapters = [(o[2], n) for o, n in zip([o for o in self.outline if o[0] == 1], words_)]
            thin = thin_of(chapters, self.count["Figure"] + self.count["Table"], self.listed, found[1] if found else 0, "example" in words.lower())
            if thin:
                print("Not good enough to hand over yet:\n- " + "\n- ".join(thin))
        print(f'Now look at every page: <aureo:look path="{self.path}" pages="1-{min(found[1], 8) if found else 6}"/>')
