"""Excel files that look finished, in a few lines. The app supplies this module.

    from aureosheet import Book
    b = Book("shop.xlsx", currency="$")
    b.facts("Summary", [("Budget", 500, "money"), ("Spent", "=SUM(Items[Cost])", "money"),
                        ("Left", "=[Budget]-[Spent]", "money")], title="Shop")
    b.table("Items", ["Item", "Price", "Qty", "Cost"], [["Pen", 2.5, 4], ["Pad", 3, 2]],
            formulas={"Cost": "=[Price]*[Qty]"}, formats={"Price": "money", "Cost": "money"},
            total=["Qty", "Cost"])
    b.sums("By item", "Items", "Item", "Cost")
    b.chart("Summary", "bar", "By item", "Item", "Cost", title="Cost by item")
    b.save()

In formulas [Column] is the cell in the same row, Table[Column] the whole column, and [Label] or
Sheet[Label] the value of a fact. The order of the calls is the order of the sheets.
"""

import datetime
import re

try:
    from openpyxl import Workbook
    from openpyxl.formatting.rule import CellIsRule, ColorScaleRule, DataBarRule, FormulaRule
    from openpyxl.styles import Alignment, Border, Font, Side
    from openpyxl.utils import get_column_letter as letter
    from openpyxl.workbook.defined_name import DefinedName
    from openpyxl.worksheet.datavalidation import DataValidation
    from openpyxl.worksheet.table import Table
except ImportError:
    raise SystemExit("aureosheet needs openpyxl. In the app: aureo add office. Elsewhere: pip install openpyxl")

from aureoease import easy
from aureosheet_more import NARROWEST, TONES, WIDEST, More, _colour, _fill, _key, _stop, _tint

REFERENCE = re.compile(r"('[^']+'|[^\W\d]\w*)?!?\[@?\[?([^\[\]#]+)\]?\]")
FUNCTIONS = {
    "sum": 109, "average": 101, "avg": 101, "count": 103, "max": 104, "min": 105,
}
TOTALS = {109: "sum", 101: "average", 103: "count", 104: "max", 105: "min"}


class _Part:
    """One sheet: a table or a list of facts."""

    def __init__(self, name, ws):
        self.name, self.ws = name, ws
        self.places = {}  # The key of a column or label: its cells.
        self.shown = {}  # The same key: the name as written.
        self.right, self.bottom, self.charts = 1, 1, 0
        self.values, self.kinds = {}, {}  # What a table was given, by column.
        self.lines, self.board = None, False  # Set for a plan and for a dashboard.


@easy
class Book(More):
    def __init__(self, path, accent="1F6F54", currency="", font="Calibri"):
        self.path, self.accent, self.currency = str(path), _colour(accent), currency
        self.font = font
        self.book = Workbook()
        self.book.remove(self.book.active)
        self.parts, self.waiting, self.charts, self.names, self.named = {}, [], [], set(), {}

    # What a model calls.

    def table(self, name, head, rows, formulas=None, formats=None, total=None,
              choices=None, flags=None):
        """A sheet with one table. `rows` are lists or dicts, without the formula columns or with
        None there. `formats`: money, percent, number, whole, date, text or an Excel pattern.
        `total`: columns to add up, or {"Price": "average"}. `choices`: {"Status": ["Open",
        "Done"]}. `flags`: {"Left": ("<0", "red"), "Status": ("Open", "yellow"), "Share": "bar", "Margin": "scale"}."""
        head = [str(h) for h in head]
        keys = [_key(h) for h in head]
        if len(set(keys)) != len(keys):
            _stop(f"two columns of {name} have the same name")
        part = self._part(name)
        ws, rows = part.ws, list(rows)
        formulas = self._by_column(formulas, keys, name, "formulas")
        formats = self._by_column(formats, keys, name, "formats")
        last = 1 + max(len(rows), 1)
        for i, key in enumerate(keys):
            col = letter(i + 1)
            part.places[key] = (col, 2, last)
            part.shown[key] = head[i]
        given = [i for i, k in enumerate(keys) if k not in formulas]
        cells = [self._row(name, head, keys, given, r) for r in rows]
        for i, key in enumerate(keys):
            values = [r[i] for r in cells]
            worked = key in formulas or any(isinstance(v, str) and v[:1] == "=" for v in values)
            pattern = self._pattern(formats.get(key), values, worked)
            numbers = pattern != "@" and (
                key in formulas or any(self._is_number(v) for v in values)
                or formats.get(key) in ("money", "percent", "number", "whole"))
            if key in formulas and formats.get(key) == "text":
                numbers = False
            side = "right" if numbers else "left"
            top = ws.cell(1, i + 1, head[i])
            top.font = Font(name=self.font, bold=True, color=_tint(self.accent, 1))
            top.fill = _fill(_tint(self.accent, 0.14))
            inset = 0 if numbers else 1
            top.alignment = Alignment(horizontal=side, vertical="center", wrap_text=True,
                                      indent=inset)
            top.border = Border(bottom=Side("medium", color=self.accent))
            for n, value in enumerate(values):
                if value in (None, "") and key in formulas:
                    value = formulas[key]
                cell = ws.cell(n + 2, i + 1)
                self._put(part, cell, value)
                cell.number_format = pattern
                cell.font = Font(name=self.font)
                long = isinstance(value, str) and len(value) > WIDEST and value[:1] != "="
                cell.alignment = Alignment(horizontal=side, vertical="center", wrap_text=long,
                                           indent=inset)
                cell.border = Border(bottom=Side("thin", color="E3E6E8"))
            self._width(ws, i + 1, head[i], values, pattern, key in formulas)
        part.right, part.bottom = len(head), last
        part.values = dict(zip(keys, zip(*cells))) if cells else {}
        part.kinds = formats
        self._totals(part, name, head, keys, total, last)
        self._choices(part, self._by_column(choices, keys, name, "choices"))
        self._flags(part, self._by_column(flags, keys, name, "flags"))
        ws.row_dimensions[1].height = 24
        ws.freeze_panes = "B2" if len(head) > 5 else "A2"
        ws.print_title_rows = "1:1"
        return self

    def sums(self, name, table, by, values, formats=None):
        """A sheet with one row for each different value in the column `by` of a table that is
        there already, and the sum of one or more of its columns."""
        source = self._find(table)
        self._place(source, by)
        kinds = dict.fromkeys(v for v in source.values.get(_key(by), ()) if v not in (None, ""))
        if any(isinstance(k, str) and k.startswith("=") for k in kinds) or not kinds:
            _stop(f"{by} of {source.name} has no plain values to group by")
        values = [values] if isinstance(values, str) else list(values)
        shown = [source.shown[_key(v)] for v in values if self._place(source, v)]
        of = f"'{source.name}'"
        by = source.shown[_key(by)]
        return self.table(
            name, [by] + shown, [[k] for k in kinds], total=shown,
            formulas={v: f"=SUMIFS({of}[{v}],{of}[{by}],[{by}])" for v in shown},
            formats={v: source.kinds[_key(v)] for v in shown if _key(v) in source.kinds}
            | (formats or {}),
        )

    def facts(self, name, items, title=None):
        """A sheet of figures with their names: (label, value or formula, format[, remark]).
        A label alone is a heading."""
        part = self._part(name)
        ws, row = part.ws, 1
        ws.sheet_view.showGridLines = False
        if title:
            ws.cell(1, 1, title).font = Font(name=self.font, bold=True, size=18, color=self.accent)
            ws.row_dimensions[1].height = 32
            row = 3
        widest, value_width, remarks = 16, 14, 0
        for item in items:
            item = (item,) if isinstance(item, str) else tuple(item)
            label = ws.cell(row, 1, str(item[0]))
            if len(item) == 1:
                label.font = Font(name=self.font, bold=True, size=12, color=self.accent)
                ws.row_dimensions[row].height = 26
                label.alignment = Alignment(vertical="bottom")
                row += 1
                continue
            key, value = _key(item[0]), item[1]
            kind = item[2] if len(item) > 2 else None
            cell = ws.cell(row, 2)
            part.places[key] = ("B", row, row)
            part.shown[key] = str(item[0])
            self._put(part, cell, value)
            formula = isinstance(value, str) and value.startswith("=")
            cell.number_format = self._pattern(kind, [value], formula)
            words = isinstance(value, str) and not formula
            label.font = Font(name=self.font, color="4B5563")
            cell.font = Font(name=self.font, bold=True, size=12)
            cell.alignment = Alignment(horizontal="left" if words and len(value) > 30 else "right", vertical="center",
                                       wrap_text=words and len(value) > WIDEST)
            label.alignment = Alignment(vertical="center", wrap_text=True)
            if self._is_number(value):
                cell.fill = _fill("FFF9E5")  # Meant to be changed.
            for c in (label, cell):
                c.border = Border(bottom=Side("thin", color="E3E6E8"))
            ws.row_dimensions[row].height = 22
            widest = max(widest, len(str(item[0])) + 2)
            if words:
                value_width = max(value_width, len(value) + 2)
            if len(item) > 3 and item[3]:
                note = ws.cell(row, 3, str(item[3]))
                note.font = Font(name=self.font, italic=True, color="6B7280")
                note.alignment = Alignment(vertical="center", indent=1)
                remarks = max(remarks, len(str(item[3])) + 3)
            row += 1
        ws.column_dimensions["A"].width = min(widest, WIDEST)
        ws.column_dimensions["B"].width = min(value_width, WIDEST)
        if remarks:
            ws.column_dimensions["C"].width = min(remarks, WIDEST)
        part.right, part.bottom = 3 if remarks else 2, row - 1
        return self

    def chart(self, sheet, kind, table, labels, values, title=""):
        """`kind`: bar, column, line, pie or doughnut. `values`: one column or a list of them."""
        self.charts.append((sheet, kind, table, labels, values, title))
        return self

    def save(self):
        if not self.parts:
            _stop("the file has no sheet yet")
        for part in self.parts.values():
            self._name_facts(part)
        for part, cell, text in self.waiting:
            cell.value = self._resolved(part, cell.row, text, cell.column)
        for chart in self.charts:
            self._chart(*chart)
        for part in self.parts.values():
            ws = part.ws
            ws.page_setup.orientation = "landscape" if part.right > 4 and not (part.board and part.bottom > 45) else "portrait"
            ws.page_setup.paperSize = 9
            # A summary is one page, a table as many as it needs.
            ws.page_setup.fitToWidth = 1
            ws.page_setup.fitToHeight = 0 if ws.freeze_panes and not part.lines else 1
            ws.page_margins.left = ws.page_margins.right = 0.4
            ws.oddFooter.left.text, ws.oddFooter.right.text = part.name, "Page &P of &N"
            ws.sheet_properties.pageSetUpPr.fitToPage = True
            ws.print_options.horizontalCentered = True
        self.book.save(self.path)
        print(f"Saved {self.path}: {', '.join(p.name for p in self.parts.values())}")

    def __getattr__(self, name):
        if name.startswith("_"):
            raise AttributeError(name)
        _stop(f"a book has no {name}. It has: dashboard, facts, table, sums, plan, checks, notes, chart, save, and book, the "
              "workbook of openpyxl")

    # How it is done.

    def _part(self, name):
        title = re.sub(r"[\\/*?:\[\]]", " ", str(name)).strip()[:31] or "Sheet"
        if _key(title) in self.parts:
            _stop(f"there are two sheets with the name {title}")
        part = _Part(title, self.book.create_sheet(title))
        part.ws.sheet_properties.tabColor = self.accent
        self.parts[_key(title)] = part
        return part

    def _find(self, name):
        part = self.parts.get(_key(name))
        if part is None:
            there = ", ".join(p.name for p in self.parts.values())
            _stop(f"there is no sheet {name}. There are: {there}")
        return part

    @staticmethod
    def _place(part, name):
        place = part.places.get(_key(name))
        if place is None:
            _stop(f"{part.name} has no {name}. It has: {', '.join(part.shown.values())}")
        return place

    @staticmethod
    def _by_column(given, keys, name, what):
        out = {_key(k): v for k, v in (given or {}).items()}
        for k in out:
            if k not in keys:
                _stop(f"{what} of {name} name a column that is not in its head: {k}")
        return out

    @staticmethod
    def _is_number(value):
        return isinstance(value, (int, float)) and not isinstance(value, bool)

    @staticmethod
    def _row(name, head, keys, given, row):
        if isinstance(row, dict):
            by = {_key(k): v for k, v in row.items()}
            return [by.get(k) for k in keys]
        row = list(row)
        if len(row) == len(head):
            return row
        if len(row) != len(given):
            _stop(f"a row of {name} has {len(row)} values for {len(given)} columns: {row}")
        out = [None] * len(head)
        for i, value in zip(given, row):
            out[i] = value
        return out

    def _pattern(self, kind, values, formula):
        real = [v for v in values if v is not None]
        broken = any(isinstance(v, float) and v != int(v) for v in real)
        cents = "" if real and not broken and not formula else ".00"
        if kind is None:
            if any(isinstance(v, datetime.datetime) for v in real):
                return "yyyy-mm-dd hh:mm"
            if any(isinstance(v, datetime.date) for v in real):
                return "dd mmm yyyy"
            if any(isinstance(v, datetime.time) for v in real):
                return "hh:mm"
            if any(self._is_number(v) for v in real):
                return "#,##0" + (".00" if broken else "")
            return "General"
        if kind == "money":
            one = (f'"{self.currency}"' if self.currency else "") + "#,##0" + cents
            return f"{one};[Red]-{one}"
        named = {
            "percent": "0.0%", "number": "#,##0.##" if formula else "#,##0" + cents,
            "whole": "#,##0", "date": "dd mmm yyyy", "text": "@" if not formula else "General",
        }
        return named.get(kind, kind)

    def _put(self, part, cell, value):
        if isinstance(value, str) and value.startswith("=") and len(value) > 1:
            self.waiting.append((part, cell, value))
        elif isinstance(value, (list, tuple, set)):
            cell.value = ", ".join(map(str, value))
        else:
            cell.value = value

    def _resolved(self, part, row, text, column=2):
        def one(found):
            sheet, name = found.group(1), found.group(2).strip()
            other = self._find(sheet.strip("'")) if sheet else part
            if other.lines:
                here = self._in_plan(other, name, col=None if sheet else column)
                return here if other is part else f"'{other.name}'!{here}"
            col, first, last = self._place(other, name)
            if first == last and (_key(name), other.name) in self.named:
                return self.named[_key(name), other.name]
            if first == last and other.ws.freeze_panes is None:
                here = f"${col}${first}"  # A fact.
            elif sheet:
                here = f"${col}${first}:${col}${last}"
            else:
                return f"{col}{row}"
            return here if other is part else f"'{other.name}'!{here}"

        for name in (p.name for p in self.parts.values() if not p.name.isidentifier()):
            text = re.sub(rf"(?<!['\w]){re.escape(name)}!?(?=\[)", lambda _: f"'{name}'", text)
        # Words in quotes stay as they are.
        pieces = re.split(r'("(?:[^"]|"")*")', text)
        return "".join(p if i % 2 else REFERENCE.sub(one, p) for i, p in enumerate(pieces))

    def _in_plan(self, part, name, col):
        """A line of a plan: from the plan itself the cell of the same period, from elsewhere all periods."""
        name, _, which = (name, "", "") if _key(name) in part.places else name.rpartition(":")
        row, lines = self._place(part, name)[1], part.lines
        if which == "before":
            if not col or col < 3:
                _stop(f"[{name}:before] has no period before the first one: give the line as {{'first': ..., 'then': ...}}")
            return f"{letter(col - 1)}{row}"
        if which in ("first", "last", "year"):
            return f"${lines[which]}${row}"
        if which:  # One period, or some of them: Jan-Jun.
            ends = [e.strip() for e in ([which] if which in lines["periods"] else which.split("-"))]
            if not all(e in lines["periods"] for e in ends):
                _stop(f"after the colon stands before, first, last, year, a period or two like {lines['periods'][0]}-{lines['periods'][-1]}, not {which}")
            return ":".join(f"${letter(lines['periods'].index(e) + 2)}${row}" for e in ends)
        return f"{letter(col)}{row}" if col else f"$B${row}:${lines['last']}${row}"

    def _name_facts(self, part):
        """Facts get names Excel knows, so that a formula reads =Price*Tax_rate."""
        if part.board or part.lines or part.ws.freeze_panes:
            return
        for key, (col, row, _) in part.places.items():
            name = re.sub(r"\W+", "_", part.shown[key]).strip("_")
            if not name or name[0].isdigit() or name.lower() in self.names or not name.isascii() or re.fullmatch(r"(?i)[a-z]{1,3}\d+|r\d*c?\d*|c\d*|true|false", name):
                continue
            self.names.add(name.lower())
            self.book.defined_names[name] = DefinedName(name, attr_text=f"'{part.name}'!${col}${row}")
            self.named[key, part.name] = name

    def _width(self, ws, col, head, values, pattern, formula):
        def size(v):
            if v is None or (isinstance(v, str) and v.startswith("=")):
                return 0
            if self._is_number(v):
                return len(f"{v:,.2f}" if ".00" in pattern else f"{v:,.0f}") + len(self.currency)
            if isinstance(v, datetime.date):
                return 11
            return max((len(line) for line in str(v).splitlines()), default=0)

        most = max([len(head) + 5, 12 if formula else 0] + [size(v) + 3 for v in values])
        ws.column_dimensions[letter(col)].width = max(NARROWEST, min(most, WIDEST))

    def _totals(self, part, name, head, keys, total, last):
        ws, wide = part.ws, letter(len(head))
        ident = re.sub(r"\W+", "_", part.name).strip("_") or "Table"
        if ident[0].isdigit() or re.fullmatch(r"(?i)[a-z]{1,3}\d+|r\d*c?\d*|c\d*", ident):
            ident = "T_" + ident
        while ident.lower() in self.names:
            ident += "_"
        self.names.add(ident.lower())
        plain = all(not re.search(r"[\[\]#'@\n]", h) for h in head)
        if isinstance(total, dict):
            wanted = {_key(k): str(v).lower() for k, v in total.items()}
        else:
            wanted = {_key(k): "sum" for k in (total or [])}
        self._by_column(wanted, keys, name, "total")
        if plain:
            table = Table(displayName=ident, ref=f"A1:{wide}{last + (1 if wanted else 0)}")
            table._initialise_columns()
            for column, title in zip(table.tableColumns, head):
                column.name = title
            table.autoFilter.ref = f"A1:{wide}{last}"
        if wanted:
            row = last + 1
            for i, key in enumerate(keys):
                cell = ws.cell(row, i + 1)
                cell.font = Font(name=self.font, bold=True)
                cell.border = Border(top=Side("medium", color=self.accent))
                cell.fill = _fill(_tint(self.accent, 0.06))
                if key in wanted:
                    code = FUNCTIONS.get(wanted[key])
                    if code is None:
                        _stop(f"total can be {', '.join(FUNCTIONS)}, not {wanted[key]}")
                    col = letter(i + 1)
                    area = f"{ident}[{head[i]}]" if plain else f"{col}2:{col}{last}"
                    cell.value = f"=SUBTOTAL({code},{area})"
                    cell.number_format = ws.cell(2, i + 1).number_format
                    cell.alignment = Alignment(horizontal="right")
                    if plain:
                        table.tableColumns[i].totalsRowFunction = TOTALS[code]
                elif i == 0:
                    cell.value = "Total"
                    cell.alignment = Alignment(indent=ws.cell(1, 1).alignment.indent)
                    if plain:
                        table.tableColumns[0].totalsRowLabel = "Total"
            if plain:
                table.totalsRowCount = 1
            part.bottom = row
        if plain:
            ws.add_table(table)

    def _choices(self, part, choices):
        for key, options in choices.items():
            col, first, last = part.places[key]
            listed = ",".join(str(o) for o in options)
            if len(listed) > 250 or any("," in str(o) for o in options):
                continue
            rule = DataValidation(type="list", formula1=f'"{listed}"', allow_blank=True)
            part.ws.add_data_validation(rule)
            rule.add(f"{col}{first}:{col}{last}")

    def _flags(self, part, flags):
        for key, wanted in flags.items():
            col, first, last = part.places[key]
            if wanted == "bar":
                part.ws.conditional_formatting.add(f"{col}{first}:{col}{last}", DataBarRule("num", 0, "max", color=_tint(self.accent, .45)))
                continue
            if wanted == "scale":
                part.ws.conditional_formatting.add(f"{col}{first}:{col}{last}", ColorScaleRule(
                    start_type="min", start_color="FBE3DF", mid_type="percentile", mid_value=50, mid_color="FFFFFF", end_type="max", end_color="CDEBDA"))
                continue
            for test, tone in ([wanted] if isinstance(wanted, tuple) else wanted):
                back, front = TONES.get(tone, TONES["yellow"])
                look = {"fill": _fill(back), "font": Font(color=front, bold=True)}
                found = re.fullmatch(r"\s*(<=|>=|<>|<|>|=)\s*(.+)", str(test))
                area = f"{col}{first}:{col}{last}"
                if found:
                    sign, value = found.groups()
                    if "[" in value:
                        value = self._resolved(part, first, value)
                    elif not re.fullmatch(r"-?[\d.]+", value):
                        value = '"' + value.strip('"') + '"'
                    signs = {"<": "lessThan", ">": "greaterThan", "=": "equal", "<>": "notEqual",
                             "<=": "lessThanOrEqual", ">=": "greaterThanOrEqual"}
                    rule = CellIsRule(operator=signs[sign], formula=[value], **look)
                else:
                    words = str(test).replace('"', '""')
                    rule = FormulaRule(formula=[f'${col}{first}="{words}"'], **look)
                part.ws.conditional_formatting.add(area, rule)
