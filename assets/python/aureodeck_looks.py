"""What aureodeck draws with: looks, colours, the width of words, icons, drawn art and free photos.

    from aureodeck import photo
    photo("electric bus city street", "photos/bus.jpg")          # the best free photo, with its credit
    photo("electric bus city street", "photos/bus.jpg", pick=3)  # another one from the sheet of choices
On the command line: python3 -m aureodeck photo "electric bus city street" photos/bus.jpg [3]
"""

import colorsys
import io
import json
import math
import random
import re
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont, ImageOps

HERE = Path(__file__).resolve().parent
WIDE, HIGH = 13.333, 7.5

# The looks. head, body, label: fonts that PowerPoint has on Windows, Mac and phones, or replaces well.
# cover: split (words beside the art), full (words over it) or band (art above, words below).
# title: top, side (a column at the left) or middle. card: fill, line, solid or paper.
LOOKS = {
    "studio": dict(head="Century Gothic", heavy=True, body="Calibri", label="Century Gothic", track=-0.4,
                   paper="FFFFFF", card="F1F5F4", text="10262B", soft="55676B", accent="0E7C74", second="F2A541",
                   third="E4572E", deep="0B2B33", round=0.14, cover="split", ground="deep", title="top", form="fill"),
    "editorial": dict(head="Georgia", heavy=False, body="Calibri", label="Georgia", track=-0.5,
                      paper="FAF6EE", card="F0E8DA", text="1F1B17", soft="6B6156", accent="B23A26", second="2E4C4B",
                      third="D2A24C", deep="25201C", round=0, cover="split", ground="paper", title="top", form="line"),
    "bold": dict(head="Arial Black", heavy=True, body="Arial", label="Arial Black", track=-0.8,
                 paper="FFF6E5", card="FFE7B8", text="141414", soft="55504A", accent="D92B17", second="1B3FAB",
                 third="FFBF1F", deep="1B3FAB", round=0, cover="split", ground="accent", title="top", form="solid"),
    "tech": dict(head="Franklin Gothic Medium", heavy=True, body="Calibri", label="Consolas", track=0,
                 paper="0B1018", card="151D2A", text="EEF3FA", soft="9AA8BD", accent="4CC9F0", second="FF9F45",
                 third="8EE3A1", deep="070B12", round=0.06, cover="full", ground="deep", title="top", form="line"),
    "organic": dict(head="Palatino Linotype", heavy=True, body="Gill Sans MT", label="Gill Sans MT", track=0,
                    paper="F8F3E7", card="ECE5D1", text="2A2C20", soft="636552", accent="4F6F3A", second="C66B3D",
                    third="E2B04A", deep="2C4128", round=0.32, cover="split", ground="paper", title="top", form="fill"),
    "swiss": dict(head="Arial", heavy=True, body="Arial", label="Arial", track=-1.0,
                  paper="FFFFFF", card="F2F2F0", text="111111", soft="626262", accent="E30613", second="111111",
                  third="9A9A9A", deep="E30613", round=0, cover="band", ground="paper", title="side", form="paper"),
    "playful": dict(head="Arial Rounded MT Bold", heavy=True, body="Trebuchet MS", label="Arial Rounded MT Bold", track=0,
                    paper="FFFAF0", card="FFFFFF", text="2B1D52", soft="665C85", accent="FF5D5D", second="22B8A9",
                    third="FFC532", deep="4A2FBD", round=0.35, cover="split", ground="deep", title="top", form="solid"),
    "luxe": dict(head="Garamond", heavy=False, body="Garamond", label="Garamond", track=0,
                 paper="14171C", card="1D2128", text="F4ECDD", soft="B9AF9D", accent="CDA751", second="8FA08A",
                 third="B8705A", deep="0E1014", round=0, cover="full", ground="deep", title="middle", form="line"),
}
SAME = {"light": "studio", "dark": "tech"}
# How wide a font runs beside the one that measures. Narrow ones get some air for what replaces them.
RUNS = {"Calibri": (0.89, 0.91), "Arial": (0.96, 1.02), "Arial Black": (1.16, 1.17), "Georgia": (0.96, 1.1), "Century Gothic": (1.0, 1.01),
        "Garamond": (0.88, 0.95), "Palatino Linotype": (0.96, 1.0), "Gill Sans MT": (0.9, 1.01), "Franklin Gothic Medium": (0.91, 0.94),
        "Trebuchet MS": (0.95, 0.99), "Arial Rounded MT Bold": (1.03, 1.04), "Cambria": (0.91, 0.95), "Verdana": (1.09, 1.22), "Impact": (0.86, 0.88)}

# How high a line of a font is beside its size.
TALL = {"Arial Black": 1.41, "Palatino Linotype": 1.35, "Calibri": 1.22, "Arial": 1.15, "Georgia": 1.14, "Garamond": 1.13}


# Colours, as three numbers

def rgb(text):
    digits = str(text).strip().lstrip("#")
    if not re.fullmatch(r"[0-9a-fA-F]{6}", digits):
        raise SystemExit(f"aureodeck: {text} must be a colour like #1f6f54")
    return tuple(int(digits[i:i + 2], 16) for i in (0, 2, 4))


def mix(a, b, part):
    return tuple(round(x * (1 - part) + y * part) for x, y in zip(a, b))


def light(colour):
    parts = [c / 255 for c in colour]
    parts = [c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4 for c in parts]
    return 0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2]


def apart(a, b):
    """The contrast of two colours, from 1 to 21."""
    a, b = sorted((light(a), light(b)))
    return (b + 0.05) / (a + 0.05)


def until(colour, paper, least):
    """The colour, moved away from the paper until it can be read on it."""
    towards = (0, 0, 0) if light(paper) > 0.18 else (255, 255, 255)
    for _ in range(40):
        if apart(colour, paper) >= least:
            break
        colour = mix(colour, towards, 0.07)
    return colour


def turned(colour, by, more=1.0):
    """The same strength of colour, elsewhere on the wheel."""
    h, l, s = colorsys.rgb_to_hls(*(c / 255 for c in colour))
    return tuple(round(c * 255) for c in colorsys.hls_to_rgb((h + by) % 1, min(0.62, max(0.4, l * more)), min(0.8, max(0.45, s))))


# How much room words take

_ruler = {}


def runs(text, size, font="Calibri", bold=False, track=0):
    """Inches a line of these words takes."""
    if "ruler" not in _ruler:
        file = HERE / "fonts" / "AureoSans-400.ttf"
        _ruler["ruler"] = ImageFont.truetype(str(file), 100) if file.is_file() else None
    text, ruler = str(text), _ruler["ruler"]
    if font in ("Consolas", "Courier New"):
        units = len(text) * 56
    else:
        units = (ruler.getlength(text) if ruler else len(text) * 55) * RUNS.get(font, (1.0, 1.07))[bool(bold)]
    return units / 100 * size / 72 + len(text) * track / 72


def lines(text, size, wide, font="Calibri", bold=False, track=0):
    """How many lines the words take in that width."""
    count = 0
    for part in str(text).split("\n"):
        line, count = "", count + 1
        for word in part.split():
            longer = f"{line} {word}".strip()
            if line and runs(longer, size, font, bold, track) > wide:
                count, line = count + 1, word
            else:
                line = longer
    return count


# Drawings: a path of SVG becomes a list of moves with plain numbers

def _arc(x1, y1, rx, ry, turn, large, sweep, x2, y2):
    """An arc of SVG as curves."""
    if not rx or not ry or (x1, y1) == (x2, y2):
        return [("L", [(x2, y2)])]
    rx, ry, phi = abs(rx), abs(ry), math.radians(turn)
    c, s = math.cos(phi), math.sin(phi)
    dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
    a, b = c * dx + s * dy, -s * dx + c * dy
    grow = math.sqrt(max(1, a * a / rx / rx + b * b / ry / ry))
    rx, ry = rx * grow, ry * grow
    below = rx * rx * b * b + ry * ry * a * a
    root = math.sqrt(max(0, (rx * rx * ry * ry - below) / below)) * (-1 if large == sweep else 1)
    u, v = root * rx * b / ry, -root * ry * a / rx
    cx, cy = c * u - s * v + (x1 + x2) / 2, s * u + c * v + (y1 + y2) / 2
    first = math.atan2((b - v) / ry, (a - u) / rx)
    sweep_by = math.atan2((-b - v) / ry, (-a - u) / rx) - first
    if sweep and sweep_by < 0:
        sweep_by += 2 * math.pi
    if not sweep and sweep_by > 0:
        sweep_by -= 2 * math.pi
    count = max(1, math.ceil(abs(sweep_by) / (math.pi / 2) - 1e-6))
    step, out = sweep_by / count, []
    k = 4 / 3 * math.tan(step / 4)
    at = lambda x, y: (c * rx * x - s * ry * y + cx, s * rx * x + c * ry * y + cy)
    for n in range(count):
        p, q = first + n * step, first + (n + 1) * step
        out.append(("C", [at(math.cos(p) - k * math.sin(p), math.sin(p) + k * math.cos(p)),
                          at(math.cos(q) + k * math.sin(q), math.sin(q) - k * math.cos(q)), at(math.cos(q), math.sin(q))]))
    return out


NEEDS = dict(M=2, L=2, H=1, V=1, C=6, S=4, Q=4, T=2, A=7, Z=0)


def moves(path):
    """The d of an SVG path as M, L, C and Z with absolute places."""
    out, x, y, sx, sy, last, sign = [], 0.0, 0.0, 0.0, 0.0, None, ""
    number = re.compile(r"[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")
    at = 0
    while at < len(path):
        if path[at] in " ,\n\t\r":
            at += 1
            continue
        if path[at].isalpha():
            sign, at = path[at], at + 1
        elif sign in "mM":
            sign = "l" if sign == "m" else "L"
        kind, own, values = sign.upper(), sign.islower(), []
        while len(values) < NEEDS[kind]:
            while path[at] in " ,\n\t\r":
                at += 1
            if kind == "A" and len(values) in (3, 4):  # The two flags may stand without a gap.
                values.append(float(path[at]))
                at += 1
                continue
            found = number.match(path, at)
            values.append(float(found.group()))
            at = found.end()
        ox, oy = (x, y) if own else (0, 0)
        if kind == "Z":
            out.append(("Z", []))
            x, y, last = sx, sy, None
            continue
        if kind == "A":
            tx, ty = values[5] + ox, values[6] + oy
            out += _arc(x, y, values[0], values[1], values[2], bool(values[3]), bool(values[4]), tx, ty)
            x, y, last = tx, ty, None
            continue
        if kind == "H":
            pts = [(values[0] + ox, y)]
        elif kind == "V":
            pts = [(x, values[0] + oy)]
        else:
            pts = [(values[i] + ox, values[i + 1] + oy) for i in range(0, len(values), 2)]
        if kind in "ST":
            pts.insert(0, (2 * x - last[1][0], 2 * y - last[1][1]) if last and last[0] == ("C" if kind == "S" else "Q") else (x, y))
            kind = "C" if kind == "S" else "Q"
        near = pts[-2] if len(pts) > 1 else None
        if kind == "Q":
            q, e = pts
            curve = [(x + 2 / 3 * (q[0] - x), y + 2 / 3 * (q[1] - y)), (e[0] + 2 / 3 * (q[0] - e[0]), e[1] + 2 / 3 * (q[1] - e[1])), e]
            out.append(("C", curve))
        else:
            out.append((kind if kind in "MC" else "L", pts))
        last = (kind, near) if near else None
        x, y = pts[-1]
        if kind == "M":
            sx, sy = x, y
    return out


SIGNS = {"check": '<path d="M20 6 9 17l-5-5"/>', "x": '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>', "minus": '<path d="M5 12h14"/>'}  # Always there.


def icon(name):
    """The moves of an icon on a field of 24 by 24, or None when there is none of that name."""
    if "icons" not in _ruler:
        files = [HERE / "icons.json", HERE.parent / "kit" / "icons.json"]
        file = next((f for f in files if f.is_file()), None)
        _ruler["icons"] = json.loads(file.read_text("utf8")) if file else SIGNS
    found = _ruler["icons"].get(str(name))
    if not found:
        return None
    out = []
    for tag, inside in re.findall(r"<(\w+)([^>]*)", found):
        has = dict(re.findall(r'([\w-]+)="([^"]*)"', inside))
        n = lambda key, usual=0: float(has.get(key, usual))
        if tag == "path":
            out += moves(has["d"])
        elif tag in ("circle", "ellipse"):
            rx, ry = n("rx", has.get("r", 0)), n("ry", has.get("r", 0))
            out += moves(f"M{n('cx') - rx} {n('cy')}a{rx} {ry} 0 1 0 {2 * rx} 0a{rx} {ry} 0 1 0 {-2 * rx} 0z")
        elif tag == "rect":
            x, y, w, h, r = n("x"), n("y"), n("width"), n("height"), n("rx", has.get("ry", 0))
            out += moves(f"M{x + r} {y}h{w - 2 * r}a{r} {r} 0 0 1 {r} {r}v{h - 2 * r}a{r} {r} 0 0 1 {-r} {r}h{2 * r - w}a{r} {r} 0 0 1 {-r} {-r}v{2 * r - h}a{r} {r} 0 0 1 {r} {-r}z")
        elif tag == "line":
            out += moves(f"M{n('x1')} {n('y1')}L{n('x2')} {n('y2')}")
        elif tag in ("polyline", "polygon"):
            out += moves("M" + has["points"] + ("z" if tag == "polygon" else ""))
    return out


# Art: many-sided figures, cut at the edges of their field, in the colours of the deck

def cut(points, x, y, w, h):
    """The part of a figure that lies in the field."""
    for axis, edge, keep in ((0, x, 1), (0, x + w, -1), (1, y, 1), (1, y + h, -1)):
        out = []
        for n, b in enumerate(points):
            a = points[n - 1]
            ia, ib = (a[axis] - edge) * keep >= 0, (b[axis] - edge) * keep >= 0
            if ia != ib:
                t = (edge - a[axis]) / (b[axis] - a[axis])
                out.append((a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])))
            if ib:
                out.append(b)
        points = out
        if not points:
            break
    return points


def ring(cx, cy, r, inner=0, start=0, end=360, ry=None):
    """A disc, a ring, or a piece of one."""
    count = max(12, int(abs(end - start) / 3))
    at = lambda q, n: (cx + q * math.cos(math.radians(start + (end - start) * n / count)),
                       cy + q * (ry / r if ry else 1) * math.sin(math.radians(start + (end - start) * n / count)))
    out = [at(r, n) for n in range(count + 1)]
    return out + ([at(inner, n) for n in range(count, -1, -1)] if inner else [(cx, cy)] if end - start < 360 else [])


def blob(cx, cy, r, luck, wild=0.16):
    a, b = luck.uniform(0, 6.3), luck.uniform(0, 6.3)
    at = lambda t: r * (1 + wild * math.sin(2 * t + a) + wild * 0.6 * math.sin(3 * t + b))
    return [(cx + at(t) * math.cos(t), cy + at(t) * math.sin(t)) for t in (n * math.pi / 48 for n in range(96))]


def leaf(x, y, long, angle, fat=0.34):
    c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    side = [(long * t, long * fat * 0.5 * math.sin(math.pi * t ** 0.8)) for t in (n / 16 for n in range(17))]
    pts = side + [(u, -v) for u, v in side[::-1]]
    return [(x + u * c - v * s, y + u * s + v * c) for u, v in pts]


def art(look, x, y, w, h, tone, seed=0):
    """Figures for a field as (colour, points or several lists of points), the lowest first."""
    luck, out = random.Random(seed * 7 + 3), []
    deep, accent, second, third, paper = (tone[k] for k in ("deep", "fill", "second", "third", "paper"))
    big = max(w, h)
    put = lambda colour, *figures: out.append((colour, [f for f in (cut(list(p), x, y, w, h) for p in figures) if len(f) > 2]))
    whole = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
    if look == "studio":
        put(mix(deep, accent, 0.35), whole)
        cx, cy = [(x + w, y + h), (x, y + h), (x + w, y)][seed % 3]
        steps = [mix(deep, accent, 0.62), accent, mix(accent, (255, 255, 255), 0.35), second, third]
        for n, colour in enumerate(steps):
            put(colour, ring(cx, cy, big * (0.98 - n * 0.18)))
        put(deep, ring(cx, cy, big * 0.11))
    elif look == "editorial":
        put(mix(third, paper, 0.45), whole)
        r = min(w, h) * 0.36
        put(accent, ring(x + w * 0.56, y + h * 0.36, r))
        ground = y + h * (0.62 if seed % 2 else 0.68)
        for n, (colour, tall) in enumerate(((mix(second, paper, 0.45), 0.2), (second, 0.1), (deep, -0.06))):
            hill = [(x + w * t / 40, ground - h * tall * math.sin(math.pi * (t / 40 * 0.9 + 0.35 * n + 0.1 * seed)) + n * h * 0.07) for t in range(41)]
            put(colour, hill + [(x + w, y + h), (x, y + h)])
    elif look == "bold":
        across = max(2, round(w / 1.55))
        size = w / across
        down = math.ceil(h / size - 0.05)
        tones = [accent, second, third, tone["text"], paper]
        before = None
        for n in range(across * down):
            a, b = x + n % across * size, y + n // across * size
            ground = luck.choice([c for c in tones if c != before])
            top, before = luck.choice([c for c in tones if c != ground]), ground
            box, kind = [(a, b), (a + size, b), (a + size, b + size), (a, b + size)], luck.randrange(7)
            put(ground, box)
            corner = luck.randrange(4)
            ax, ay = a + size * (corner in (1, 2)), b + size * (corner in (2, 3))
            if kind in (0, 1):
                put(top, ring(ax, ay, size, 0, corner * 90, corner * 90 + 90))
            elif kind == 2:
                put(top, ring(a + size / 2, b + size / 2, size * 0.36))
            elif kind == 3:
                put(top, ring(a + size / 2, b, size / 2, 0, 0, 180), ring(a + size / 2, b + size / 2, size / 2, 0, 0, 180))
            elif kind == 4:
                put(top, [box[corner], box[(corner + 1) % 4], box[(corner + 2) % 4]])
            elif kind == 5:
                put(top, *([(a, b + size * k / 6), (a + size, b + size * k / 6), (a + size, b + size * (k + 1) / 6), (a, b + size * (k + 1) / 6)] for k in (0, 2, 4)))
            else:
                put(top, ring(ax, ay, size, 0, corner * 90, corner * 90 + 90))
                put(ground, ring(ax, ay, size * 0.62, 0, corner * 90, corner * 90 + 90))
                put(luck.choice([c for c in tones if c not in (ground, top)]), ring(ax, ay, size * 0.3, 0, corner * 90, corner * 90 + 90))
    elif look == "tech":
        put(deep, whole)
        near, far, step = [], [], 0.27
        for i in range(int(w / step) + 1):
            for j in range(int(h / step) + 1):
                u, v = i * step / w, j * step / h
                wave = math.sin(u * 5.2 + seed) * 0.16 + 0.62 - 0.22 * u
                power = math.exp(-((v - wave) / 0.2) ** 2) * (0.25 + 0.75 * u)
                r = 0.012 + 0.092 * power
                (near if power > 0.34 else far).append([(x + i * step + r * math.cos(k * math.pi / 5), y + j * step + r * math.sin(k * math.pi / 5)) for k in range(10)])
        put(mix(deep, accent, 0.28), *far)
        put(accent, *near)
        put(second, *[near[k] for k in luck.sample(range(len(near)), min(7, len(near)))])
    elif look == "organic":
        put(mix(third, paper, 0.62), whole)
        put(third, ring(x + w * (0.68 if seed % 2 else 0.4), y + h * 0.27, min(w, h) * 0.17))
        for n, colour in enumerate((mix(accent, paper, 0.55), mix(accent, paper, 0.2), accent, deep)):
            hill = [(x + w * t / 40, y + h * (0.5 + n * 0.12) - h * 0.07 * math.sin(t / 40 * (3.2 + n) + n * 2.1 + seed)) for t in range(41)]
            put(colour, hill + [(x + w, y + h), (x, y + h)])
        for foot, tall, colour in ((0.2, 0.52, second), (0.82, 0.4, mix(accent, paper, 0.35))):
            a, b, long = x + w * foot, y + h, h * tall
            stem = [(a, b), (a + 0.05, b), (a + 0.05, b - long), (a, b - long)]
            twigs = [leaf(a + 0.02, b - long * (0.3 + 0.14 * k), long * (0.34 - 0.03 * k), -28 if k % 2 else -152) for k in range(5)]
            put(colour, stem, leaf(a + 0.02, b - long * 0.96, long * 0.24, -90), *twigs)
    elif look == "swiss":
        put(accent, whole)
        put((255, 255, 255), ring(x + w * 0.8, y + h * 0.52, min(w, h) * 0.34))
        put(second, ring(x + w * 0.8, y + h * 0.52, min(w, h) * 0.34, 0, 90, 270))
        thick, at = h * 0.035, x + w * 0.03
        while at < x + w * 0.6:
            put((255, 255, 255), [(at, y + h), (at + h * 0.6, y), (at + h * 0.6 + thick, y), (at + thick, y + h)])
            at, thick = at + thick + h * 0.16, thick * 1.45
    elif look == "playful":
        put(mix(third, (255, 255, 255), 0.1), whole)
        put(accent, blob(x + w * 0.2, y + h * 0.2, min(w, h) * 0.36, luck))
        put(second, blob(x + w * 0.85, y + h * 0.78, min(w, h) * 0.42, luck))
        put(deep, blob(x + w * 0.52, y + h * 0.5, min(w, h) * 0.27, luck, 0.08))
        for n in range(16):
            a, b, r = x + luck.random() * w, y + luck.random() * h, luck.uniform(0.06, 0.15)
            put([(255, 255, 255), deep, accent][n % 3], ring(a, b, r, r * 0.55 if n % 2 else 0) if n % 4 else leaf(a, b, r * 4, luck.uniform(0, 180), 0.24))
    else:
        put(deep, whole)
        cx, cy, fine = x + w * 0.72, y + h * (1.02 if h < w else 0.9), 0.016
        rays = [[(cx + fine * math.sin(t), cy - fine * math.cos(t)), (cx + big * math.cos(t), cy + big * math.sin(t)), (cx - fine * math.sin(t), cy + fine * math.cos(t))]
                for t in (math.radians(-180 + 5 * n) for n in range(37))]
        put(mix(deep, accent, 0.42), *rays)
        for n, r in enumerate((0.2, 0.33, 0.46, 0.6)):
            put(deep, ring(cx, cy, big * r, 0, -180, 0)) if n == 0 else None
            put(accent if n in (0, 2) else mix(deep, accent, 0.6), ring(cx, cy, big * r, big * r - (0.045 if n in (0, 2) else 0.02), -180, 0))
        put(accent, ring(cx, cy, big * 0.1, 0, -180, 0))
    return [(c, f) for c, f in out if f]


# Free photos: Wikimedia Commons and Openverse need no key; only the words are sent

def _get(url, most=25_000_000):
    call = urllib.request.Request(url, headers={"User-Agent": "aureodeck/2 (slides; python)"})
    with urllib.request.urlopen(call, timeout=25) as answer:
        return answer.read(most)


# Words for a mood. A search takes them as things and finds something else.
MOOD = set("vibrant beautiful stunning amazing modern professional cinematic dramatic aesthetic elegant premium quality high hd 4k best "
           "colorful colourful majestic breathtaking photo picture image background closeup detailed realistic ecosystem concept".split())


def _offers(words, tall):
    """Photos that may be used and changed: (small, large, title, who, licence, page)."""
    words = " ".join(w for w in words.split() if w.lower() not in MOOD) or words
    out, plain = [], lambda t: " ".join(re.sub(r"<[^>]+>", " ", str(t or "")).split())[:80]
    # Every word must fit, so fewer words find more. The thing itself mostly stands last.
    short, first = " ".join(words.split()[-2:]), " ".join(words.split()[:2])
    searches = list(dict.fromkeys((f'{words} incategory:"Quality images"', words, f'{short} incategory:"Quality images"', short, first)))

    def ask_for(search):
        ask = dict(action="query", format="json", generator="search", gsrnamespace=6, gsrlimit=20, gsrsearch=f"{search} filetype:bitmap",
                   prop="imageinfo", iiprop="url|size|extmetadata", iiurlwidth=1920)
        for wait in (0, 2):  # A busy search answers with an error at first; then others are asked.
            time.sleep(wait)
            try:
                answer = json.loads(_get("https://commons.wikimedia.org/w/api.php?" + urllib.parse.urlencode(ask)))
            except (OSError, ValueError):
                continue
            if "error" not in answer:
                return answer.get("query", {}).get("pages", {})
        return None

    busy = 0
    for search in searches:
        pages = ask_for(search)
        busy += pages is None
        if pages is None:
            if busy > 1:
                break
            continue
        for p in sorted(pages.values(), key=lambda p: p["index"]):
            i = p["imageinfo"][0]
            about, shape = i.get("extmetadata", {}), i["width"] / max(1, i["height"])
            title, free = plain(p["title"][5:].rsplit(".", 1)[0]), about.get("LicenseShortName", {}).get("value", "")
            fits = i["width"] >= 1200 and (0.5 < shape < 1 if tall else 1.2 < shape < 2.4) and re.match(r"CC|Public domain|No restr", free)
            if fits and title[:24] not in [o[2][:24] for o in out]:
                big = i.get("thumburl") or i["url"]
                out.append((big.replace("/1920px-", "/330px-"), big, title, plain(about.get("Artist", {}).get("value")), free, i["descriptionurl"]))
        if len(out) >= 8:
            break
    if len(out) < 6:  # Openverse gives a few answers a day.
        try:
            ask = dict(q=words, page_size=8, source="stocksnap,rawpixel,flickr", license="cc0,pdm,by", aspect_ratio="tall" if tall else "wide")
            for p in json.loads(_get("https://api.openverse.org/v1/images/?" + urllib.parse.urlencode(ask)))["results"]:
                if (p.get("width") or 0) >= 1000:
                    out.append((p["thumbnail"], p["url"], plain(p["title"]), plain(p.get("creator")), "CC " + p["license"].upper(), p["foreign_landing_url"]))
        except (OSError, ValueError, KeyError, TypeError):
            pass
    return out[:12]


def _sheet(offers, file):
    """All choices side by side with their numbers, to look at."""
    sheet = Image.new("RGB", (1240, 250 * math.ceil(len(offers) / 4) + 10), "white")

    def small(offer):
        try:
            return _get(offer[0])
        except (OSError, ValueError):
            return b""

    with ThreadPoolExecutor(4) as pool:
        loaded = list(pool.map(small, offers))
    for n, offer in enumerate(offers):
        x, y = 10 + n % 4 * 308, 10 + n // 4 * 250
        try:
            sheet.paste(ImageOps.fit(Image.open(io.BytesIO(loaded[n])).convert("RGB"), (298, 210)), (x, y))
        except (OSError, ValueError):
            pass
        ImageDraw.Draw(sheet).text((x, y + 214), f"{n + 1}  {offer[2][:40]}".encode("ascii", "replace").decode(), fill="black")
    sheet.save(file)


def unstamped(picture):
    """The picture without the strip where a camera printed its orange date."""
    small = picture.resize((640, max(1, round(640 * picture.height / picture.width))))
    wide, high = small.size
    pixels, rows = small.load(), []
    for y in range(high):
        rows.append([x for x in range(wide) if pixels[x, y][0] > 165 and pixels[x, y][0] - pixels[x, y][2] > 85 and pixels[x, y][0] - pixels[x, y][1] > 25])
    for edge in (range(int(high * 0.8), high), range(int(high * 0.2))):
        lit = [y for y in edge if len(rows[y]) >= 8]
        if not 7 <= len(lit) <= high * 0.09 or lit[-1] - lit[0] > high * 0.09:
            continue
        across = sorted(x for y in lit for x in rows[y])
        left, right = across[len(across) // 50], across[-1 - len(across) // 50]
        strokes = sum(sum(b - a > 1 for a, b in zip(rows[y], rows[y][1:])) + 1 for y in lit) / len(lit)
        others = sum(map(len, rows)) - len(across)
        if 60 <= right - left <= 330 and strokes >= 6 and others < len(across) * 0.35 and (left > wide * 0.45 or right < wide * 0.55):
            scale, bottom = picture.height / high, edge.start > 0
            return picture.crop((0, 0, picture.width, int((lit[0] - 6) * scale))) if bottom else picture.crop((0, int((lit[-1] + 6) * scale), picture.width, picture.height))
    return picture


def photo(words, file, pick=1, tall=False):
    """Finds a free photo and saves it with its credit; beside it a sheet of all choices to look at."""
    file = Path(file)
    file.parent.mkdir(parents=True, exist_ok=True)
    name = "choices-" + (re.sub(r"\W+", "-", words.lower()).strip("-") or "photo") + ("-tall" if tall else "")
    choices, found = file.with_name(name + ".png"), file.with_name(name + ".json")  # Kept: more photos of one search.
    kept = json.loads(found.read_text("utf8")) if found.is_file() else {}
    offers = kept.get("offers") if kept.get("words") == [words, tall] else None
    if not offers:
        offers = _offers(words, tall)
        if not offers:
            print(f"No free photo for \"{words}\". Try one or two plain words for a thing that can be seen, or wait a minute.")
            return None
        _sheet(offers, choices)
        found.write_text(json.dumps({"words": [words, tall], "offers": offers}), "utf8")
    for n in [pick - 1] + [n for n in range(len(offers)) if n != pick - 1]:
        try:
            picture = ImageOps.exif_transpose(Image.open(io.BytesIO(_get(offers[n][1])))).convert("RGB")
        except (OSError, ValueError, IndexError):
            continue
        picture = unstamped(picture)
        picture.thumbnail((2400, 2400))
        picture.save(file, quality=90)
        _, _, title, who, free, page = offers[n]
        kept = file.with_name("credits.json")
        credits = json.loads(kept.read_text("utf8")) if kept.is_file() else {}
        credits[file.name] = f"{title}, {who or 'unknown'}, {free}, {page}"
        kept.write_text(json.dumps(credits, ensure_ascii=False, indent=1), "utf8")
        print(f"{file.as_posix()}: no. {n + 1} of {len(offers)}, \"{title}\" ({free}). Look at {choices.as_posix()}; pick=NUMBER takes another.".encode("ascii", "replace").decode())
        return str(file)
    print(f"The photos for \"{words}\" could not be loaded.")
    return None


def credit(file):
    kept = Path(file).with_name("credits.json")
    return json.loads(kept.read_text("utf8")).get(Path(file).name, "") if kept.is_file() else ""


# The check of a finished file: every text is measured, and the colour behind it is looked up

NS = "{http://schemas.openxmlformats.org/drawingml/2006/main}"


def _paint(node, at=0.5):
    """The colour and strength of a fill, of a gradient at this share of its way."""
    kid = node.find(f"{NS}solidFill/{NS}srgbClr") if node is not None else None
    strong = lambda c: int(c.find(f"{NS}alpha").get("val")) / 100000 if c.find(f"{NS}alpha") is not None else 1.0
    if kid is not None:
        return rgb(kid.get("val")), strong(kid)
    stops = [(int(s.get("pos")) / 100000, s.find(f"{NS}srgbClr")) for s in node.iterfind(f"{NS}gradFill/{NS}gsLst/{NS}gs")] if node is not None else []
    stops = sorted((p, rgb(c.get("val")), strong(c)) for p, c in stops if c is not None)
    if not stops:
        return None
    low = max((s for s in stops if s[0] <= at), default=stops[0])
    top = min((s for s in stops if s[0] >= at), default=stops[-1])
    part = (at - low[0]) / (top[0] - low[0]) if top[0] > low[0] else 0
    return mix(low[1], top[1], part), low[2] + (top[2] - low[2]) * part


def _inside(rings, x, y):
    odd = False
    for ring_ in rings:
        for (ax, ay), (bx, by) in zip(ring_, ring_[1:] + ring_[:1]):
            if (ay > y) != (by > y) and x < (bx - ax) * (y - ay) / (by - ay) + ax:
                odd = not odd
    return odd


def _layer(shape, place):
    """What a shape shows at a point of the slide: a function that gives colour and strength, or None."""
    x, y, w, h = place
    if shape.shape_type == 13:
        try:
            small = Image.open(io.BytesIO(shape.image.blob)).convert("RGB").resize((64, 64))
        except (OSError, ValueError):
            return None
        return lambda a, b: (small.getpixel((min(63, int((a - x) / w * 64)), min(63, int((b - y) / h * 64)))), 1.0)
    about = getattr(shape._element, "spPr", None)
    if about is None or _paint(about) is None:
        return None
    turn = about.find(f"{NS}gradFill/{NS}lin")
    down = turn is not None and int(turn.get("ang", 0)) == 5400000
    form = about.find(f"{NS}prstGeom")
    rings = []
    for path in about.iterfind(f"{NS}custGeom/{NS}pathLst/{NS}path"):
        for step in path:
            pts = [(int(p.get("x")) / int(path.get("w")), int(p.get("y")) / int(path.get("h"))) for p in step.iterfind(f"{NS}pt")]
            if step.tag.endswith("moveTo"):
                rings.append([])
            rings[-1] += pts[-1:]
    def seen(a, b):
        u, v = (a - x) / w, (b - y) / h
        if rings and not _inside(rings, u, v) or form is not None and form.get("prst") == "ellipse" and (u - 0.5) ** 2 + (v - 0.5) ** 2 > 0.25:
            return None
        return _paint(about, v if down else u)
    return seen


def _words(shape, w):
    """Height and width that the text of a shape takes, its smallest size, its colours with their sizes, and a word that is too wide."""
    high = wide = last = 0
    small, tones, long = 99, {}, ""
    for p in shape.text_frame.paragraphs:
        used = [r for r in p.runs if r.text.strip()]
        first = used[0].font if used else None
        size = max((r.font.size.pt for r in used if r.font.size), default=18)
        font, bold = (first.name or "Calibri", bool(first.bold)) if first else ("Calibri", False)
        track = int((used[0]._r.rPr.get("spc") if used and used[0]._r.rPr is not None else 0) or 0) / 100
        text = p.text.replace("\x0b", "\n")
        line = p.line_spacing if isinstance(p.line_spacing, float) else 1.0
        high += lines(text, size, w + 0.02, font, bold, track) * size * max(1.17, TALL.get(font, 1.17)) * line / 72
        last = (p.space_after.pt if p.space_after else 0) / 72
        high += last
        wide = max([wide, *(min(w, runs(t, size, font, bold, track)) for t in text.split("\n"))])
        long = next((t for t in text.split() if runs(t, size, font, bold, track) > w * 1.03), long)
        if used:
            small = min(small, *(r.font.size.pt if r.font.size else 18 for r in used))
            for r in used:
                if r.font.color is not None and r.font.color.type == 1:
                    tone = tuple(r.font.color.rgb)
                    tones[tone] = min(tones.get(tone, 99), size)
    return high - last, wide, small, tones, long


def inspect(show):
    """Everything on the slides that cannot be read, runs over, or covers something else."""
    out, inch = [], 914400
    across, down = show.slide_width / inch, show.slide_height / inch
    for n, slide in enumerate(show.slides, 1):
        fault = lambda words: out.append(f"slide {n}: {words}")
        ground = _paint(slide._element.find(".//{*}bgPr")) or ((255, 255, 255), 1)
        layers, texts, solid = [], [], []
        for shape in slide.shapes:
            if shape.width is None or not shape.width and not shape.height:
                continue
            x, y, w, h = place = tuple(v / inch for v in (shape.left, shape.top, shape.width, shape.height))
            if shape.has_text_frame and shape.text_frame.text.strip():
                f = shape.text_frame
                room = w - (f.margin_left + f.margin_right) / inch
                high, wide, small, tones, long = _words(shape, max(0.1, room))
                name = " ".join(shape.text_frame.text.split())[:36]
                spare = h - high
                top = y + (spare / 2 if str(f.vertical_anchor).startswith("MIDDLE") else spare if str(f.vertical_anchor).startswith("BOTTOM") else f.margin_top / inch)
                how = str(f.paragraphs[0].alignment)
                left = x + (w - wide) / 2 if how.startswith("CENTER") else x + w - wide if how.startswith("RIGHT") else x + f.margin_left / inch
                if spare < -0.09:
                    fault(f"\"{name}\" needs {-spare:.1f} inch more height than its box has")
                if long:
                    fault(f"the word \"{long[:24]}\" is wider than its box")
                if left < -0.02 or top < -0.05 or left + wide > across + 0.02 or top + high > down + 0.02:
                    fault(f"\"{name}\" runs off the slide")
                if small < 11:
                    fault(f"\"{name}\" is only {small:g} points large")
                own = _layer(shape, place)
                texts.append((name, (left, top, wide, high), tones, [*layers, (place, own)] if own else list(layers)))
            elif shape.is_placeholder and not (shape.has_text_frame and shape.text_frame.text.strip()):
                fault("an empty place for a title or text is left, fill or remove it")
            if getattr(shape, "has_chart", False) or getattr(shape, "has_table", False):
                solid.append(("the chart" if shape.has_chart else "the table", place))
            if shape.shape_type == 1 and not shape.name.startswith(("Art", "Shade", "Drawing")) and w > 0.1 and h > 0.1 and (x + w > across + 0.06 or y + h > down + 0.06 or x < -0.06 or y < -0.06):
                fault(f"a box runs off the slide: it reaches from {x:.1f} to {x + w:.1f} of {across:.1f} inch across and to {y + h:.1f} of {down:.1f} down. Draw inside d.area")
            seen = _layer(shape, place) if w > 0 and h > 0 else None
            if seen:
                if shape.shape_type == 13:
                    for name, (a, b, c, d), *_ in texts:
                        if a + c > x + 0.1 and a < x + w - 0.1 and b + d > y + 0.1 and b < y + h - 0.1:
                            fault(f"a picture covers \"{name}\"")
                layers.append((place, seen))
        for k, (name, (a, b, c, d), tones, below) in enumerate(texts):
            for other, (e, f_, g, i) in [(t[0], t[1]) for t in texts[k + 1:]] + solid:
                if min(a + c, e + g) - max(a, e) > 0.08 and min(b + d, f_ + i) - max(b, f_) > 0.1:
                    fault(f"\"{name}\" and {other if other.startswith('the ') else chr(34) + other + chr(34)} lie over each other")
            for colour, small in tones.items():
                found = []
                for u in range(6):
                    for v in range(3):
                        px, py, now = a + c * (u + 0.5) / 6, b + d * (v + 0.5) / 3, ground[0]
                        for (x, y, w, h), seen in below:
                            if x <= px <= x + w and y <= py <= y + h and (got := seen(px, py)):
                                now = mix(now, got[0], got[1])
                        found.append(apart(colour, now))
                worst = sorted(found)[3]
                if worst < (2.9 if small >= 18 else 4.2):
                    fault(f"\"{name}\" is hard to read on its ground, contrast {worst:.1f}")
    return out
