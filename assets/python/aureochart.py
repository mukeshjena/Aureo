"""Charts as clean SVG from a few lines of numbers, in the colours and type of the document.

In a page for aureodoc:
    <chart type="column" unit="GW" highlight="2025">
    Year, Added
    2023, 42
    2024, 77
    2025, 108
    </chart>
In Python: aureochart.svg("line", "Year, Plan, Real\\n2024, 3, 4\\n2025, 5, 7", accent="#0f6e6e")

type: column, bar (lying), stack, stackbar, line, area, donut, waterfall, range (from, to).
Options: unit, highlight="A, B", labels="no", width="half" or points, height, min, max, dashed="Plan",
colors="#123456, #abcdef", decimals, base="0" (a line across), title (words for screen readers).
"""

import colorsys
import csv
import html
import io
import math
import re

# The width of the letters from space to ~, 60 to the size of the type.
WIDE = [ord(c) - 35 for c in "44?II^J599AK4?49I;HHJGHEHH45KKKB]LJONGFPP3EKEYPQIQJIJPL^LLI999?>6EHEHF9HF22D2XFGHH:C7FETDED=7=K"]
FULL, HALF = 493, 221
INK, SOFT, LINE = "#1c2128", "#6a727d", "#dfe3e8"
KINDS = ("column", "bar", "stack", "stackbar", "line", "area", "donut", "waterfall", "range")
# Taken when their hue is far enough from the accent.
MORE = ("#d98a1f", "#1f6fb2", "#b8443c", "#2f8f6b", "#7a5bb0", "#4b5563")


def wide(text, size):
    """How wide the words are in points."""
    return sum(WIDE[ord(c) - 32] if 32 <= ord(c) < 127 else 36 for c in str(text)) / 60 * size


def _rgb(c):
    c = c.strip().lstrip("#")
    c = "".join(x * 2 for x in c) if len(c) == 3 else c
    return tuple(int(c[i:i + 2], 16) for i in (0, 2, 4))


def _mix(c, part, other="#ffffff"):
    return "#%02x%02x%02x" % tuple(round(a * (1 - part) + b * part) for a, b in zip(_rgb(c), _rgb(other)))


def _hue(c):
    return colorsys.rgb_to_hls(*(v / 255 for v in _rgb(c)))[0] * 360


def _dark(c):
    r, g, b = _rgb(c)
    return 0.299 * r + 0.587 * g + 0.114 * b < 150


def palette(accent):
    far = lambda c: min(abs(_hue(c) - _hue(accent)), 360 - abs(_hue(c) - _hue(accent)))
    others = [c for c in MORE if far(c) > 42 or c == MORE[-1]]
    return [accent, others[0], _mix(accent, .5), others[1], others[-1]] + others[2:-1] + [_mix(others[0], .5)]


def _number(text):
    text = str(text).strip().replace("\u2212", "-").replace("\u00a0", "")
    if text in ("", "-", "–", "—"):
        return None
    try:
        return float(re.sub(r"[^\d.eE+-]", "", text))
    except ValueError:
        return None


def read(text):
    """The names of the series and the rows: (label, [numbers])."""
    text = html.unescape(re.sub(r"<!--.*?-->", "", str(text), flags=re.S)).strip()
    mark = "|" if "|" in text else "\t" if "\t" in text else ";" if ";" in text else ","
    rows = [[c.strip() for c in r] for r in csv.reader(io.StringIO(text), delimiter=mark, skipinitialspace=True)
            if any(c.strip() for c in r)]
    if len(rows) < 2:
        raise ValueError("a chart needs a head line and at least one line of numbers")
    head, body = rows[0], rows[1:]
    width = len(head)
    for r in body:
        if len(r) != width:
            raise ValueError(f"the chart line \"{', '.join(r)}\" has {len(r)} parts, the head has {width}: "
                             "write 1200, not 1,200, or part them with |")
    return head[1:], [(r[0], [_number(c) for c in r[1:]]) for r in body]


def _ticks(low, high, about=5):
    if high <= low:
        high = low + 1
    raw = (high - low) / about
    power = 10 ** math.floor(math.log10(raw))
    step = next(s * power for s in (1, 2, 2.5, 5, 10) if s * power >= raw * .999)
    first, out = math.floor(low / step + 1e-9) * step, []
    while first < high + step * .999:
        out.append(round(first, 10))
        first += step
        if out[-1] >= high - 1e-9:
            break
    return out


class _Pen:
    def __init__(self, w, h, title):
        self.w, self.h = w, h
        self.out = [f'<title>{html.escape(title)}</title>'] if title else []

    def text(self, x, y, words, size=8, fill=SOFT, at="start", bold=False):
        weight = ' font-weight="600"' if bold else ""
        # The place is worked out here: WeasyPrint cuts the tails off letters that are set to the middle or the end.
        x -= wide(words, size) * (1.035 if bold else 1) * {"start": 0, "middle": .5, "end": 1}[at]
        self.out.append(f'<text x="{x:.2f}" y="{y:.1f}" font-size="{size}" fill="{fill}"{weight}>'
                        f'{html.escape(str(words))}</text>')

    def line(self, x, y, a, b, stroke=LINE, width=.6, dash=""):
        dash = f' stroke-dasharray="{dash}"' if dash else ""
        self.out.append(f'<line x1="{x:.1f}" y1="{y:.1f}" x2="{a:.1f}" y2="{b:.1f}" stroke="{stroke}" stroke-width="{width}"{dash}/>')

    def box(self, x, y, w, h, fill, r=0):
        self.out.append(f'<rect x="{x:.2f}" y="{y:.2f}" width="{max(w, 0):.2f}" height="{max(h, 0):.2f}" rx="{r}" fill="{fill}"/>')

    def path(self, d, fill="none", stroke="none", width=0, dash="", see=1):
        dash = f' stroke-dasharray="{dash}"' if dash else ""
        self.out.append(f'<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{width}" stroke-linejoin="round" '
                        f'stroke-linecap="round" fill-opacity="{see}"{dash}/>')

    def dot(self, x, y, r, fill, ring="#ffffff"):
        self.out.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r}" fill="{fill}" stroke="{ring}" stroke-width="1.2"/>')

    def done(self):
        self.h += 4  # Room for the tails of letters.
        return (f'<svg xmlns="http://www.w3.org/2000/svg" class="chart" viewBox="0 0 {self.w} {self.h:.0f}" width="{self.w}pt" '
                f'height="{self.h:.0f}pt" font-family="AureoSans, Inter, Helvetica, Arial, sans-serif">{"".join(self.out)}</svg>')


class _Chart:
    def __init__(self, kind, data, accent, said):
        self.kind, self.said, self.accent = kind, said, accent
        self.names, self.rows = read(data)
        self.unit = said.get("unit", "")
        own = [c.strip() for c in said.get("colors", "").split(",") if c.strip()]
        self.tones = own + palette(accent)
        self.lit = [w.strip().lower() for w in said.get("highlight", "").split(",") if w.strip()]
        w = said.get("width", "")
        self.w = HALF if w == "half" else int(float(w)) if re.fullmatch(r"[\d.]+", w) else FULL
        self.high = float(said["height"]) if re.fullmatch(r"[\d.]+", said.get("height", "")) else 0
        self.labels = said.get("labels", "yes") != "no"
        values = [v for _, r in self.rows for v in r if v is not None]
        if not values:
            raise ValueError("the chart has no numbers")
        self.values = values
        if re.fullmatch(r"\d", said.get("decimals", "")):
            self.places = int(said["decimals"])
        else:
            parts = [len(f"{v:.3f}".rstrip("0").split(".")[1]) for v in values]
            self.places = min(max(parts), 1 if max(map(abs, values)) >= 10 else 2)

    def say(self, v, unit=True, places=None):
        if places is None:
            places = 0 if float(round(v, 6)).is_integer() else self.places
        words = f"{abs(v):,.{places}f}"
        sign = "\u2212" if v < 0 and float(words.replace(",", "")) else ""
        if not unit or not self.unit:
            return sign + words
        if self.unit in "$€£₹¥":
            return sign + self.unit + words
        return sign + words + ("" if self.unit[0] in "%°×" else " ") + self.unit

    def tone(self, row, series=0, single=True):
        if single and self.lit:
            return self.accent if self.rows[row][0].lower() in self.lit else _mix(self.accent, .68, "#d3d8de")
        return self.tones[series % len(self.tones)]

    def legend(self, pen, names, tones, x=0, y=8, dots=None):
        """Coloured marks with their names; gives the height it took."""
        at = x
        for name, tone in zip(names, tones):
            need = 11 + wide(name, 8) + 14
            if at > x and at + need - 14 > self.w:
                at, y = x, y + 13
            pen.box(at, y - 6.5, 7, 7, tone, 1.5)
            pen.text(at + 11, y, name, 8, INK)
            at += need
        return y + 11

    def span(self, stacked=False, zero=True):
        if stacked:
            tops = [sum(v for v in r if v and v > 0) for _, r in self.rows]
            lows = [sum(v for v in r if v and v < 0) for _, r in self.rows]
        else:
            tops = lows = self.values
        low, high = min(lows), max(tops)
        if zero:
            low, high = min(low, 0), max(high, 0)
        elif low > 0 and (high - low) > high * .35:
            low = 0
        for name in ("min", "max"):
            if re.fullmatch(r"-?[\d.]+", self.said.get(name, "")):
                low, high = (float(self.said[name]), high) if name == "min" else (low, float(self.said[name]))
        return _ticks(low, high)

    def grid(self, pen, ticks, left, right, y):
        places = 0 if all(float(t).is_integer() for t in ticks) else 2 if ticks[1] - ticks[0] < .1 else 1
        for t in ticks:
            pen.line(left, y(t), right, y(t), "#aab2bc" if t == 0 else LINE, .8 if t == 0 else .6)
            pen.text(left - 6, y(t) + 2.8, self.say(t, t == ticks[-1] and len(self.unit) < 2, places), 7.5, SOFT, "end")
        base = self.said.get("base", "")
        if re.fullmatch(r"-?[\d.]+", base) and float(base):
            pen.line(left, y(float(base)), right, y(float(base)), INK, .8, "3 2.5")
        return places

    def edge(self, ticks):
        places = 0 if all(float(t).is_integer() for t in ticks) else 2
        return max(wide(self.say(t, len(self.unit) < 2, places), 7.5) for t in ticks) + 8

    # Standing columns, side by side or on each other; also from step to step.
    def columns(self, stacked=False, falls=False):
        n, series = len(self.rows), 1 if falls else len(self.names)
        single = series == 1
        top = 6
        h = self.high or (190 if self.w == FULL else 165)
        pen = _Pen(self.w, h, self.said.get("title", ""))
        if not single:
            top = self.legend(pen, self.names, self.tones)
        elif len(self.unit) > 1 and not falls:
            pen.text(0, 8, self.unit, 7.5)
            top = 14
        steps, total = [], 0
        if falls:
            for name, (v, *_) in self.rows:
                whole = name.startswith("=")
                steps.append((0, v if v is not None else total, True) if whole else (total, total + (v or 0), False))
                total = steps[-1][1]
            all_ = [v for s in steps for v in s[:2]]
            ticks = _ticks(min(all_ + [0]), max(all_ + [0]))
        else:
            ticks = self.span(stacked)
        left = self.edge(ticks)
        room = (self.w - left) / n
        names = [r[0].lstrip("= ") for r in self.rows]
        lines = [self.wrap(name, room - 4, 7.8) for name in names]
        if max(map(len, lines)) > 3:
            raise ValueError("the names under the columns are too long: use type=\"bar\"")
        bottom = h - 6 - 9.5 * max(map(len, lines))
        top += 10 if self.labels else 2
        y = lambda v: bottom - (v - ticks[0]) / (ticks[-1] - ticks[0]) * (bottom - top)
        self.grid(pen, ticks, left, self.w, y)
        many = 1 if stacked or falls else series
        fill = min(room * (.62 if many == 1 else .78), 62 * many)
        each = fill / many
        for i, (name, values) in enumerate(self.rows):
            x0 = left + room * i + (room - fill) / 2
            if falls:
                a, b, whole = steps[i]
                tone = self.accent if whole else self.tones[2] if b >= a else self.tones[1]
                pen.box(x0, y(max(a, b)), fill, abs(y(a) - y(b)), tone, 1.2)
                if i + 1 < n:
                    pen.line(x0 + fill, y(b), x0 + fill + room - fill, y(b), "#aab2bc", .7)
                pen.text(x0 + fill / 2, y(max(a, b)) - 4, ("+" if not whole and b > a else "") + self.say(b if whole else b - a, False), 7.8, INK, "middle", True)
            elif stacked:
                up = down = 0
                for s, v in enumerate(values):
                    if not v:
                        continue
                    a = up if v > 0 else down
                    pen.box(x0, y(max(a, a + v)), fill, abs(y(a) - y(a + v)), self.tone(i, s, False))
                    if self.labels and abs(y(a) - y(a + v)) > 11 and wide(self.say(v, False), 7.2) < fill - 2:
                        tone = self.tone(i, s, False)
                        pen.text(x0 + fill / 2, (y(a) + y(a + v)) / 2 + 2.6, self.say(v, False), 7.2, "#ffffff" if _dark(tone) else INK, "middle")
                    up, down = (up + v, down) if v > 0 else (up, down + v)
                if self.labels and series > 1:
                    pen.text(x0 + fill / 2, y(up) - 4, self.say(up + down, False), 7.8, INK, "middle", True)
            else:
                for s, v in enumerate(values):
                    if v is None:
                        continue
                    x = x0 + each * s
                    gap = 0 if many == 1 else min(1.5, each * .08)
                    pen.box(x + gap, y(max(v, 0)), each - 2 * gap, abs(y(0) - y(v)) if ticks[0] <= 0 else bottom - y(v), self.tone(i, s, single), 1.2)
                    if self.labels and wide(self.say(v, False), 7.6) < each + (room - fill if single else 3):
                        pen.text(x + each / 2, y(v) + (10 if v < 0 else -4), self.say(v, False), 7.6, INK, "middle", single)
            for k, line in enumerate(lines[i]):
                pen.text(left + room * (i + .5), bottom + 12 + 9.5 * k, line, 7.8, INK, "middle")
        return pen.done()

    @staticmethod
    def wrap(words, room, size):
        lines = [""]
        for word in str(words).split():
            longer = (lines[-1] + " " + word).strip()
            if lines[-1] and wide(longer, size) > room:
                lines.append(word)
            else:
                lines[-1] = longer
        return lines

    # Lying bars: the best for long names.
    def bars(self, stacked=False, between=False):
        series = len(self.names)
        single = series == 1 or between
        pen = _Pen(self.w, 0, self.said.get("title", ""))
        top = 2
        if not single:
            top = self.legend(pen, self.names, self.tones) + 1
        elif between:
            top = self.legend(pen, self.names[:2], [self.tones[2], self.accent]) + 2
        names = min(max(wide(r[0], 8.2) for r in self.rows) + 10, self.w * .4)
        lines = [self.wrap(r[0], names - 8, 8.2) for r in self.rows]
        many = 1 if stacked or between else series
        thick = 13 if many == 1 else max(7, 12 - many)
        room = max(thick * many + 9, 10 * max(map(len, lines)) + 5)
        most = [sum(v for v in r if v) if stacked else max(v for v in r if v is not None) for _, r in self.rows]
        low = min(0, min(self.values))
        high = max(max(most), 0)
        if re.fullmatch(r"[\d.]+", self.said.get("max", "")):
            high = float(self.said["max"])
        beside = max(wide(self.say(v), 8) for v in most) + 8
        less = max(wide(self.say(low), 8) + 8, 0) if low < 0 else 0
        size = (self.w - names - beside - less) / ((high - low) or 1)
        x = lambda v: names + less + (v - low) * size
        for i, (_, values) in enumerate(self.rows):
            y0 = top + room * i
            mid = y0 + room / 2
            for k, line in enumerate(lines[i]):
                pen.text(names - 8, mid + 3 + 10 * (k - (len(lines[i]) - 1) / 2), line, 8.2, INK, "end")
            if between:
                a, b = values[0], values[1]
                pen.line(x(0), mid, x(high), mid, "#eceff2", .8)
                pen.line(x(a), mid, x(b), mid, _mix(self.accent, .6), 3.4)
                pen.dot(x(a), mid, 4.2, self.tones[2])
                pen.dot(x(b), mid, 4.2, self.accent)
                right, left = (b, a) if b >= a else (a, b)
                pen.text(x(right) + 8, mid + 2.8, self.say(right), 7.8, INK, "start", True)
                if x(left) - 8 - wide(self.say(left, False), 7.6) > names:
                    pen.text(x(left) - 8, mid + 2.8, self.say(left, False), 7.6, SOFT, "end")
            elif stacked:
                at = 0
                for s, v in enumerate(values):
                    if not v:
                        continue
                    tone = self.tone(i, s, False)
                    pen.box(x(at), mid - thick / 2 - 1, v * size, thick + 2, tone)
                    if self.labels and wide(self.say(v, False), 7.4) < v * size - 4:
                        pen.text(x(at + v / 2), mid + 2.7, self.say(v, False), 7.4, "#ffffff" if _dark(tone) else INK, "middle")
                    at += v
                if self.labels and not self.said.get("max"):
                    pen.text(x(at) + 5, mid + 2.8, self.say(at), 8, INK, "start", True)
            else:
                for s, v in enumerate(values):
                    if v is None:
                        continue
                    y = mid - thick * many / 2 + thick * s
                    pen.box(x(min(v, 0)), y, abs(v) * size, thick - (many > 1), self.tone(i, s, single), 1.2)
                    if self.labels:
                        at, side = (x(v) + 5, "start") if v >= 0 else (x(v) - 5, "end")
                        pen.text(at, y + thick / 2 + 2.6, self.say(v), 8 if single else 7.2, INK, side, single)
        pen.h = top + room * len(self.rows) + 2
        if low < 0 or not between:
            pen.line(x(0), top, x(0), pen.h - 2, "#aab2bc", .8)
        return pen.done()

    def lines(self, area=False):
        h = self.high or (195 if self.w == FULL else 165)
        pen = _Pen(self.w, h, self.said.get("title", ""))
        n = len(self.rows)
        ends = max(wide(s, 8) for s in self.names) + 10
        direct = len(self.names) > 1 and ends < self.w * .3
        top = 12
        if len(self.names) > 1 and not direct:
            top = self.legend(pen, self.names, self.tones) + 6
        elif len(self.unit) > 1:
            pen.text(0, 8, self.unit, 7.5)
            top = 20
        ticks = self.span(area and len(self.names) > 1, zero=area)
        left, right = self.edge(ticks), self.w - (ends if direct else 16)
        bottom = h - 18
        x = lambda i: left + 6 + (right - left - 12) * (i / (n - 1) if n > 1 else .5)
        y = lambda v: bottom - (v - ticks[0]) / (ticks[-1] - ticks[0]) * (bottom - top)
        self.grid(pen, ticks, left, right, y)
        widest = max(wide(r[0], 7.8) for r in self.rows) + 8
        every = max(1, math.ceil(widest * n / (right - left)))
        for i, (name, _) in enumerate(self.rows):
            if (n - 1 - i) % every == 0:
                pen.text(x(i), bottom + 12, name, 7.8, INK, "middle")
        dashed = [d.strip().lower() for d in self.said.get("dashed", "").split(",")]
        below, last = [0] * n, []
        for s, name in enumerate(self.names):
            points = [(i, r[1][s]) for i, r in enumerate(self.rows) if r[1][s] is not None]
            if not points:
                continue
            tone = self.tones[s % len(self.tones)]
            if self.lit and name.lower() not in self.lit:
                tone = "#b3bac3"
            if area:
                up = [(i, v + (below[i] if len(self.names) > 1 else 0)) for i, v in points]
                road = " L".join(f"{x(i):.1f} {y(v):.1f}" for i, v in up)
                back = " L".join(f"{x(i):.1f} {y(max(below[i], ticks[0])):.1f}" for i, _ in reversed(points))
                pen.path(f"M{road} L{back} Z", tone, see=.9 if len(self.names) > 1 else .18)
                if len(self.names) > 1:
                    for i, v in points:
                        below[i] += v
                    last.append([(y(up[-1][1]) + y(up[-1][1] - points[-1][1])) / 2, name, tone, None])
                    continue
            else:
                up = points
            road = " L".join(f"{x(i):.1f} {y(v):.1f}" for i, v in up)
            pen.path("M" + road, stroke=tone, width=2, dash="4 3.5" if name.lower() in dashed else "")
            if n <= 12:
                for i, v in up:
                    pen.dot(x(i), y(v), 2.6, tone)
            last.append([y(up[-1][1]), name, tone, up[-1]])
            if self.labels and len(self.names) == 1:
                for i, v in (up if n <= 9 else [up[0], max(up, key=lambda p: p[1]), up[-1]]):
                    pen.text(x(i), y(v) - 7, self.say(v, False), 7.8, INK, "middle", True)
        if direct:
            last.sort(key=lambda e: e[0])
            for i in range(1, len(last)):
                last[i][0] = max(last[i][0], last[i - 1][0] + 10)
            for at, name, tone, _ in last:
                pen.text(right + 4, at + 2.8, name, 8, _mix(tone, .25, "#000000"), "start", True)
        return pen.done()

    def donut(self):
        parts = [(n, v[0]) for n, v in self.rows if v[0] and v[0] > 0]
        if len(parts) > 7:
            raise ValueError("a donut shows at most 7 parts: use type=\"bar\"")
        total = sum(v for _, v in parts)
        size = 150 if self.w == FULL else 96
        room = self.w - size - 22 - 14
        numbers = [self.say(v) if self.unit else f"{v / total:.0%}" for _, v in parts]
        lines = [self.wrap(name, room - wide(words, 9.2) - 5, 8.4) for (name, _), words in zip(parts, numbers)]
        tall = [7 + 10.5 * len(n) for n in lines]
        h = max(size + 6, sum(tall) + 8)
        pen = _Pen(self.w, h, self.said.get("title", ""))
        begin = (self.w - size - 190) / 2 if self.w == FULL else 0
        cx, cy, r, inner = begin + size / 2, h / 2, size / 2, size * .31
        tones = [self.accent, _mix(self.accent, .32), _mix(self.accent, .58), _mix(self.accent, .78), self.tones[1], self.tones[4], "#b3bac3"]
        if self.said.get("colors"):
            tones = self.tones
        turn = -math.pi / 2
        for i, (name, v) in enumerate(parts):
            end = turn + 2 * math.pi * min(v / total, .9999)
            big = int(end - turn > math.pi)
            p = lambda rad, a: f"{cx + rad * math.cos(a):.2f} {cy + rad * math.sin(a):.2f}"
            pen.path(f"M{p(r, turn)} A{r} {r} 0 {big} 1 {p(r, end)} L{p(inner, end)} A{inner} {inner} 0 {big} 0 {p(inner, turn)} Z",
                     tones[i], "#ffffff", 1.4)
            turn = end
            y = cy - sum(tall) / 2 + sum(tall[:i]) + 11
            x = begin + size + 22
            pen.box(x, y - 7, 8, 8, tones[i], 2)
            words = numbers[i]
            pen.text(x + 14, y, words, 8.6, INK, "start", True)
            for k, line in enumerate(lines[i]):
                pen.text(x + 14 + wide(words, 9.2) + 5, y + 10.5 * k, line, 8.4, SOFT)
        middle = self.said.get("middle", "")
        if middle:
            pen.text(cx, cy + 5, middle, 15, INK, "middle", True)
        return pen.done()


def svg(kind, data, accent="#1f6f54", **said):
    """The chart as the text of an SVG picture."""
    kind = {"doughnut": "donut", "pie": "donut", "stacked": "stack", "columns": "column", "bars": "bar"}.get(kind, kind)
    if kind not in KINDS:
        raise ValueError(f"a chart can be {', '.join(KINDS)}, not {kind}")
    c = _Chart(kind, data, accent, {k: str(v) for k, v in said.items()})
    return {"column": c.columns, "stack": lambda: c.columns(True), "waterfall": lambda: c.columns(falls=True),
            "bar": c.bars, "stackbar": lambda: c.bars(True), "range": lambda: c.bars(between=True),
            "line": c.lines, "area": lambda: c.lines(True), "donut": c.donut}[kind]()
