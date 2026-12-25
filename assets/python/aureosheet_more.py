"""The larger parts of aureosheet: a dashboard, a plan over months, checks, notes, and the charts."""

import re

from aureoease import easy

from openpyxl.chart import AreaChart, BarChart, DoughnutChart, LineChart, PieChart, Reference
from openpyxl.chart.label import DataLabelList
from openpyxl.chart.series import DataPoint
from openpyxl.chart.shapes import GraphicalProperties
from openpyxl.chart.text import RichText
from openpyxl.drawing.line import LineProperties
from openpyxl.drawing.text import CharacterProperties, Font as Face, Paragraph, ParagraphProperties
from openpyxl.formatting.rule import FormulaRule
from openpyxl.styles import Alignment, Border, Font, PatternFill, Side
from openpyxl.utils import get_column_letter as letter

WIDEST, NARROWEST = 46, 9
TONES = {
    "red": ("FDE8E8", "9B1C1C"),
    "green": ("E3F6EA", "17663A"),
    "yellow": ("FFF4D6", "7A5200"),
    "blue": ("E5F0FD", "1C4E8A"),
    "gray": ("EEF0F2", "4B5563"),
}


def _stop(words):
    raise SystemExit("aureosheet: " + words)


def _key(name):
    return re.sub(r"[\W_]+", "", str(name)).lower()


def _colour(value):
    value = str(value).strip().lstrip("#").upper()
    if len(value) == 3:
        value = "".join(c * 2 for c in value)
    if not re.fullmatch(r"[0-9A-F]{6}", value):
        _stop(f"{value} is not a colour like 1F6F54")
    return value


def _tint(colour, part):
    """The colour mixed with white; `part` of 1 is the colour itself."""
    mixed = (round(255 - (255 - int(colour[i:i + 2], 16)) * part) for i in (0, 2, 4))
    return "".join(f"{c:02X}" for c in mixed)


def _fill(colour):
    return PatternFill("solid", start_color=colour, end_color=colour)


def _face(size, colour="4B5563", bold=False):
    how = CharacterProperties(sz=size * 100, b=bold, solidFill=colour, latin=Face(typeface="Calibri"))
    return RichText(p=[Paragraph(pPr=ParagraphProperties(defRPr=how), endParaRPr=how)])


@easy
class More:
    """What Book can do besides tables and facts."""

    def dashboard(self, name, title, subtitle="", tiles=(), points=(), charts=()):
        """One page that answers the question. `tiles`: (label, value or formula, format[, small text or formula[, tone]]),
        four in a row. `points`: sentences, also as formulas such as ="Rent is "&TEXT([Rent share],"0%")&" of all costs".
        `charts`: (kind, table, labels, values, title), two in a row."""
        part = self._part(name)
        ws, part.board = part.ws, True
        ws.sheet_view.showGridLines = False
        for col, wide in zip("ABCDEFGHI", (3, 29, 2, 29, 2, 29, 2, 29, 3)):
            ws.column_dimensions[col].width = wide
        for row, high in ((1, 12), (2, 34), (3, 20), (4, 12), (5, 14)):
            ws.row_dimensions[row].height = high
            for col in range(1, 10) if row < 5 else ():
                ws.cell(row, col).fill = _fill(self.accent)
        ws["B2"], ws["B3"] = title, subtitle or None
        ws["B2"].font = Font(name=self.font, size=22, bold=True, color="FFFFFF")
        ws["B3"].font = Font(name=self.font, size=11, color=_tint(self.accent, .22))
        row = 6
        for i, tile in enumerate(tiles):
            col = "BDFH"[i % 4]
            if i % 4 == 0 and i:
                row += 4
            for k, high in enumerate((20, 32, 20, 10)):
                ws.row_dimensions[row + k].height = high
            label, value, kind, small, tone = (tuple(tile) + (None,) * 5)[:5]
            top, mid, low = (ws[f"{col}{row + k}"] for k in range(3))
            for cell in (top, mid, low):
                cell.fill = _fill(_tint(self.accent, .08))
            top.border = Border(top=Side("thick", color=self.accent))
            top.value, top.font = label, Font(name=self.font, size=10, color="4B5563")
            self._put(part, mid, value)
            mid.number_format = self._pattern(kind, [value], isinstance(value, str)).replace(".00", "" if kind == "money" else ".00")
            mid.font = Font(name=self.font, size=22, bold=True, color=TONES[tone][1] if tone in TONES else self.accent)
            self._put(part, low, small)
            low.font = Font(name=self.font, size=9, color="6B7280")
            for cell in (top, mid, low):
                cell.alignment = Alignment(horizontal="left", vertical="center", indent=1)
            part.places[_key(label)], part.shown[_key(label)] = (col, row + 1, row + 1), str(label)
        row += 4 if tiles else 0
        for i, text in enumerate(points):
            if i == 0:
                self._head(ws, row, "What stands out")
                row += 1
            ws.merge_cells(f"B{row}:H{row}")
            cell = ws[f"B{row}"]
            self._put(part, cell, text)
            cell.font = Font(name=self.font, size=11, color="1F2937")
            cell.alignment = Alignment(vertical="center", wrap_text=True, indent=1)
            cell.border = Border(left=Side("thick", color=_tint(self.accent, .5)))
            ws.row_dimensions[row].height = 19 * (1 + len(str(text)) // (320 if str(text)[:1] == "=" else 150))
            row += 1
        row += 1 if points else 0
        for i in range(0, len(charts), 2):
            for spec, col in zip(charts[i:i + 2], "BF"):
                self.charts.append((name, *spec[:4], spec[4] if len(spec) > 4 else "", f"{col}{row}"))
            for k in range(16):
                ws.row_dimensions[row + k].height = 15
            row += 16
        part.right, part.bottom = 9, row
        return self

    def _head(self, ws, row, text, col="B"):
        cell = ws[f"{col}{row}"]
        cell.value, cell.font = text, Font(name=self.font, size=13, bold=True, color=self.accent)
        cell.alignment = Alignment(vertical="center")
        ws.row_dimensions[row].height = 26

    def plan(self, name, periods, lines, title="", year="Year"):
        """Lines over periods: a budget, a forecast, a cash plan. A line is a word (a heading) or
        (label, values, format[, style[, year]]). `values`: a list, one number, a formula, or {"first": ..., "then": ...}.
        In formulas [Label] is that line in the same period, [Label:before] in the one before.
        `style`: total or result. `year`: sum, last, first, average, same (the formula itself) or none.
        Elsewhere Name[Label] is all periods, Name[Label:year] the last column, Name[Label:last] the last period,
        Name[Label:Jan-Jun] some of them. [Period] is the head of the column."""
        part = self._part(name)
        ws, count = part.ws, len(periods)
        ws.sheet_view.showGridLines = False
        top = 3 if title else 1
        if title:
            ws["A1"], ws.row_dimensions[1].height = title, 32
            ws["A1"].font = Font(name=self.font, size=18, bold=True, color=self.accent)
        heads = ["", *periods] + ([year] if year else [])
        for i, head in enumerate(heads, 1):
            cell = ws.cell(top, i, head)
            cell.font, cell.fill = Font(name=self.font, bold=True, color="FFFFFF"), _fill(self.accent)
            cell.alignment = Alignment(horizontal="right" if i > 1 else "left", vertical="center")
        ws.row_dimensions[top].height = 24
        part.places["period"], part.shown["period"] = ("B", top, top), "Period"
        part.lines = {"periods": [str(p) for p in periods], "head": (top, count), "first": "B", "last": letter(count + 1), "year": letter(count + 2) if year else None}
        lines = [(line,) if isinstance(line, str) else tuple(line) for line in lines]
        for i, line in enumerate(lines):
            if len(line) > 1:
                if _key(line[0]) in part.places:
                    _stop(f"two lines of {name} have the name {line[0]}")
                row = top + 1 + i
                part.places[_key(line[0])], part.shown[_key(line[0])] = ("B", row, row), str(line[0])
        widest = 12
        for i, line in enumerate(lines):
            row, label = top + 1 + i, ws.cell(top + 1 + i, 1, line[0])
            if len(line) == 1:
                label.font = Font(name=self.font, bold=True, size=12, color=self.accent)
                label.alignment = Alignment(vertical="bottom")
                ws.row_dimensions[row].height = 26
                continue
            values, kind, style, whole = (line[1:] + (None,) * 4)[:4]
            strong = style in ("total", "result")
            if isinstance(values, (list, tuple)) and len(values) != count:
                _stop(f"{line[0]} of {name} has {len(values)} values for {count} periods")
            each = (list(values) if isinstance(values, (list, tuple))
                    else [values["first"]] + [values["then"]] * (count - 1) if isinstance(values, dict) else [values] * count)
            pattern = self._pattern(kind, [v for v in each if self._is_number(v)] or [0], False)
            whole = whole or ("first" if isinstance(values, dict) else "same" if kind == "percent" else "sum")
            if year:
                here = f"B{row}:{part.lines['last']}{row}"
                ends = {"sum": f"=SUM({here})", "average": f"=AVERAGE({here})", "first": f"=B{row}", "last": f"={part.lines['last']}{row}",
                        "same": each[-1], "none": None}
                if whole not in ends:
                    _stop(f"year can be {', '.join(ends)}, not {whole}")
                each.append(ends[whole])
            label.font = Font(name=self.font, bold=strong, color="1F2937")
            label.alignment = Alignment(vertical="center", indent=0 if strong else 1)
            for k, value in enumerate(each):
                cell = ws.cell(row, k + 2)
                self._put(part, cell, value)
                typed = self._is_number(value) and k < count
                cell.number_format = pattern
                cell.font = Font(name=self.font, bold=strong or k == count, color="1D4ED8" if typed else "1F2937")
                widest = max(widest, len(f"{value:,.0f}") + 5) if typed else widest
            for cell in ws[row][:len(heads)]:
                cell.border = (Border(top=Side("thin", color=self.accent), bottom=Side("double" if style == "result" else "thin", color=self.accent))
                               if strong else Border(bottom=Side("hair", color="D1D5DB")))
                if strong:
                    cell.fill = _fill(_tint(self.accent, .16 if style == "result" else .08))
                elif cell.column == count + 2:
                    cell.fill = _fill("F5F6F7")
            ws.row_dimensions[row].height = 22 if strong else 18
        ws.column_dimensions["A"].width = min(WIDEST, max(len(str(line[0])) for line in lines) + 5)
        for i in range(2, len(heads) + 1):
            ws.column_dimensions[letter(i)].width = widest + (2 if i > count + 1 else 0)
        ws.freeze_panes = f"B{top + 1}"
        ws.print_title_cols = "A:A"
        part.right, part.bottom = len(heads), top + len(lines)
        return self

    def checks(self, name, tests, title="Checks"):
        """Tests of the workbook itself: (what should be true, formula that is TRUE when it is[, what to do if not]).
        The fact [All checks] says OK or how many need a look."""
        part = self._part(name)
        ws = part.ws
        ws.sheet_view.showGridLines = False
        self._head(ws, 1, title, "A")
        first, last = 5, 4 + len(tests)
        ws["A3"], ws["B3"] = "All checks", f'=IF(COUNTIF(B{first}:B{last},"OK")={len(tests)},"OK",{len(tests)}-COUNTIF(B{first}:B{last},"OK")&" to look at")'
        part.places["allchecks"], part.shown["allchecks"] = ("B", 3, 3), "All checks"
        for i, test in enumerate(tests):
            row = first + i
            ws.cell(row, 1, test[0])
            self._put(part, ws.cell(row, 2), f'=IF({test[1].lstrip("=")},"OK","Look")')
            ws.cell(row, 3, test[2] if len(test) > 2 else None)
        for row in (3, *range(first, last + 1)):
            ws.row_dimensions[row].height = 22
            for col in (1, 2, 3):
                cell = ws.cell(row, col)
                cell.font = Font(name=self.font, bold=row == 3 or col == 2, color="6B7280" if col == 3 else "1F2937")
                cell.alignment = Alignment(horizontal="center" if col == 2 else "left", vertical="center", wrap_text=col != 2)
                cell.border = Border(bottom=Side("thin", color="E3E6E8"))
        for test, tone in ((f'B3="OK"', "green"), (f'B3<>"OK"', "red")):
            ws.conditional_formatting.add(f"B3:B{last}", FormulaRule(formula=[f'AND(B3<>"",{test})'], fill=_fill(TONES[tone][0]),
                                                                     font=Font(bold=True, color=TONES[tone][1])))
        for col, wide in zip("ABC", (58, 18, 60)):
            ws.column_dimensions[col].width = wide
        part.right, part.bottom = 3, last
        return self

    def notes(self, name, title, blocks):
        """A sheet of words: what the file is for, how to use it, where numbers come from. `blocks`: (heading, text or list)."""
        part = self._part(name)
        ws, row = part.ws, 3
        ws.sheet_view.showGridLines = False
        ws.column_dimensions["A"].width, ws.column_dimensions["B"].width = 3, 100
        self._head(ws, 1, title)
        ws["B1"].font = Font(name=self.font, size=18, bold=True, color=self.accent)
        for heading, text in blocks:
            self._head(ws, row, heading)
            row += 1
            for line in [text] if isinstance(text, str) else text:
                cell = ws.cell(row, 2, line if isinstance(text, str) else f"•  {line}")
                cell.font = Font(name=self.font, color="1F2937")
                cell.alignment = Alignment(wrap_text=True, vertical="top")
                ws.row_dimensions[row].height = 16 * (1 + len(str(line)) // 105) + 2
                row += 1
            row += 1
        part.right, part.bottom = 2, row
        return self

    # Charts

    def _chart(self, sheet, kind, table, labels, values, title, at=None):
        kinds = {"bar": BarChart, "column": BarChart, "stack": BarChart, "line": LineChart, "area": AreaChart, "pie": PieChart,
                 "doughnut": DoughnutChart, "donut": DoughnutChart}
        if kind not in kinds:
            _stop(f"a chart can be {', '.join(kinds)}, not {kind}")
        on, source, chart = self._find(sheet), self._find(table), kinds[kind]()
        values = [values] if isinstance(values, str) else list(values)
        round_ = kind in ("pie", "doughnut", "donut")
        if source.lines:  # A plan: the series are rows.
            row, count = source.lines["head"]
            for name in values:
                line = self._place(source, name)[1]
                chart.add_data(Reference(source.ws, min_col=1, max_col=count + 1, min_row=line), from_rows=True, titles_from_data=True)
            chart.set_categories(Reference(source.ws, min_col=2, max_col=count + 1, min_row=row))
            shown = source.ws.cell(self._place(source, values[0])[1], 2).number_format
        else:
            def area(name, top):
                col, first, last = self._place(source, name)
                return Reference(source.ws, min_col=source.ws[f"{col}1"].column, min_row=first - top, max_row=last)

            for name in values:
                chart.add_data(area(name, 1), titles_from_data=True)
            chart.set_categories(area(labels, 0))
            col, first, last = self._place(source, values[0])
            count, shown = source.places[_key(labels)][2] - 1, source.ws[f"{col}{first}"].number_format
        if title:
            chart.title = title
            chart.title.overlay = False
            for p in chart.title.tx.rich.p:
                p.pPr = ParagraphProperties(defRPr=CharacterProperties(sz=1200, b=True, solidFill="1F2937"))
        chart.roundedCorners = False
        chart.graphical_properties = GraphicalProperties(solidFill="FFFFFF", ln=LineProperties(solidFill="E3E6E8"))
        chart.width, chart.height = (11.95, 8.2) if at else (17, 8.5)
        tones = [self.accent, "E0A030", _tint(self.accent, 0.5), "7A8794", _tint(self.accent, 0.25), "C0603F", "4F7CAC", "A88BC0"]
        pattern = shown.split(";")[0].replace(".00", "")
        if round_:
            tones[1:3] = tones[2], tones[1]
            chart.dataLabels = DataLabelList()
            chart.dataLabels.showPercent = True
            for off in ("showSerName", "showCatName", "showVal", "showLegendKey", "showLeaderLines"):
                setattr(chart.dataLabels, off, False)
            chart.dataLabels.txPr = _face(10, "FFFFFF" if kind != "pie" else "1F2937", True)
            chart.legend.position, chart.legend.overlay, chart.legend.txPr = "r", False, _face(10)
            if kind != "pie":
                chart.holeSize = 55
            for i in range(count):
                point = DataPoint(idx=i)
                point.graphicalProperties.solidFill = tones[i % len(tones)]
                point.graphicalProperties.line.solidFill = "FFFFFF"
                chart.series[0].data_points.append(point)
        else:
            alone = len(values) == 1
            if kind == "bar":
                chart.type = "bar"
                chart.y_axis.crosses = "max"
                chart.x_axis.scaling.orientation = "maxMin"
                if not at:
                    chart.height = max(8.5, 2.5 + 0.65 * count)
            if kind == "stack":
                chart.grouping, chart.overlap = "stacked", 100
            if kind == "area":
                chart.grouping = "stacked"
            if kind not in ("line", "area"):
                chart.gapWidth = 55
            chart.x_axis.delete = chart.y_axis.delete = False
            chart.x_axis.tickLblPos = "low"
            chart.x_axis.txPr = chart.y_axis.txPr = _face(9)
            chart.x_axis.graphicalProperties = GraphicalProperties(ln=LineProperties(solidFill="B9C0C9"))
            chart.y_axis.graphicalProperties = GraphicalProperties(ln=LineProperties(noFill=True))
            chart.y_axis.majorGridlines.spPr = GraphicalProperties(ln=LineProperties(solidFill="E9EBEE"))
            chart.y_axis.number_format, chart.y_axis.title, chart.x_axis.title = pattern, None, None
            if alone:
                chart.legend = None
                if count <= 12 and kind in ("bar", "column"):  # The bars carry their numbers.
                    labels_ = chart.dataLabels = DataLabelList()
                    labels_.showVal, labels_.numFmt, labels_.txPr, labels_.position = True, pattern, _face(9), "outEnd"
                    for off in ("showSerName", "showCatName", "showLegendKey", "showPercent"):
                        setattr(labels_, off, False)
                    chart.y_axis.majorGridlines, chart.y_axis.delete = None, True
            else:
                chart.legend.position, chart.legend.overlay, chart.legend.txPr = "t", False, _face(10)
            for series, tone in zip(chart.series, tones):
                if kind == "line":
                    series.graphicalProperties.line.solidFill = tone
                    series.graphicalProperties.line.width = 28000
                    series.smooth = False
                    series.marker.symbol = "none"
                else:
                    series.graphicalProperties.solidFill = tone
        if at:
            on.ws.add_chart(chart, at)
            return
        # Facts leave little room beside them on a phone, so a chart goes below them.
        beside = on.ws.freeze_panes is not None and not on.lines
        at = f"{letter(on.right + 2)}{2 + on.charts}" if beside else f"A{on.bottom + 2}"
        rows = int(chart.height / 0.53) + 2
        if beside:
            on.charts += rows
        else:
            on.bottom += rows
        on.ws.add_chart(chart, at)
