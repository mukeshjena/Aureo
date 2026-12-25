"""What aureodoc adds to a page before it is drawn: charts, contents, numbers of figures, sources, covers."""

import html
import math
import random
import re

import aureochart

ARTS = ("waves", "arcs", "bars", "rings", "dots", "grid", "none")
# Left as they are.
KEPT = re.compile(r"(<pre\b.*?</pre>|<code\b.*?</code>|<style\b.*?</style>|<script\b.*?</script>|<svg\b.*?</svg>)", re.S | re.I)
NUMBER = re.compile(r"^[\s(+\-\u2212–~≈<>$€£₹¥]*[A-Z]{0,3}[$€£₹¥\s]*\d[\d,.\s\u00a0]*\)?\s*(%|x|×|pp|bn|m|k|[A-Za-z$€£₹/°²³]{1,8})?\)?$")

POSTER = ("A poster is one page, and this one is longer. Do not patch its style: write the content into the app's own poster "
          "layout, without any <style>. It fills exactly one page: <body data-accent=\"#1f7a45\"><section class=\"poster\">"
          "<img class=\"photo\" src=\"photos/x.jpg\"><header><p class=\"kicker\">Subject</p><h1>Two to five words</h1>"
          "<p class=\"lead\">One sentence.</p></header><ul class=\"tips\"><li><b>Name</b>One or two sentences.</li> (four or six)</ul>"
          "<p class=\"by\">Photo: name</p></section></body>")


def attributes(tag):
    """The attributes in the opening of a tag."""
    return {k.lower(): html.unescape(a or b or c) for k, a, b, c in
            re.findall(r"([\w-]+)\s*=\s*(?:\"([^\"]*)\"|'([^']*)'|([^\s>\"']+))", tag)}


def bare(text):
    return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", "", text))).strip()


def _outside(text, change):
    """Changes only what is not code or a drawing."""
    return "".join(p if i % 2 else change(p) for i, p in enumerate(KEPT.split(text)))


def _with(tag, **more):
    """The opening of a tag with attributes added; classes are joined."""
    for name, value in more.items():
        had = re.search(rf"\s{name}\s*=\s*([\"'])(.*?)\1", tag)
        if had and name == "class":
            tag = tag[:had.start()] + f' class="{had[2]} {value}"' + tag[had.end():]
        elif not had:
            tag = re.sub(r"\s*/?>$", "", tag) + f' {name}="{value}">'
    return tag


# Charts

def _charts(page, accent, faults):
    def one(found):
        said = attributes(found[1])
        kind = said.pop("type", said.pop("kind", "column"))
        try:
            return aureochart.svg(kind, found[2], said.pop("accent", accent), **said)
        except (ValueError, IndexError, TypeError, ZeroDivisionError) as wrong:
            faults.append(f"a chart ({bare(found[2])[:40]}…) could not be drawn: {wrong}")
            return ""
    return re.sub(r"<chart\b([^>]*)>(.*?)</chart>", one, page, flags=re.S | re.I)


# Sources and links in the text

def _sources(page, faults):
    listed = 0
    found = re.search(r"<ol\b[^>]*class=[\"'][^\"']*\bsources\b[^>]*>.*?</ol>", page, re.S | re.I)
    if found:
        def item(m):
            nonlocal listed
            listed += 1
            return _with(m[0], id=f"source-{listed}")
        page = page[:found.start()] + re.sub(r"<li\b[^>]*>", item, found[0]) + page[found.end():]
    used = set()

    def cite(m):
        numbers = [int(n) for n in re.findall(r"\d+", m[1])]
        used.update(numbers)
        return '<sup class="cite">' + ",".join(f'<a href="#source-{n}">{n}</a>' for n in numbers) + "</sup>"
    page = _outside(page, lambda t: re.sub(r"\s?\[@([\d,;\s@]+)\]", cite, t))
    lost = sorted(n for n in used if n > listed)
    if lost:
        faults.append(f"the text names source {', '.join(map(str, lost))}, but <ol class=\"sources\"> has {listed}")
    idle = sorted(set(range(1, listed + 1)) - used)
    if idle and used:
        faults.append(f"source {', '.join(map(str, idle))} is listed but named nowhere in the text as [@{idle[0]}]")
    return page, listed


def _numbered(page, long, faults):
    """Figure 1, Table 1 in front of the captions; [#id] in the text becomes a link to them."""
    names, counts = {}, {"Figure": 0, "Table": 0}

    def block(m):
        whole = m[0]
        word = "Figure" if whole[:4].lower() == "<fig" else "Table"
        tag = "figcaption" if word == "Figure" else "caption"
        cap = re.search(rf"<{tag}\b[^>]*>", whole, re.I)
        # A table in a figure is a table.
        if word == "Figure" and cap and re.search(r"<table\b", whole, re.I):
            word = "Table"
        own = re.match(r"<[^>]+>", whole)[0]
        if not cap or "data-plain" in own:
            return whole
        counts[word] += 1
        ident = attributes(own).get("id")
        if ident:
            names[ident] = f"{word} {counts[word]}"
        if not long:
            return whole
        return whole[:cap.end()] + f'<span class="no">{word} {counts[word]}</span> ' + whole[cap.end():]
    page = re.sub(r"<figure\b.*?</figure>|<table\b.*?</table>", block, page, flags=re.S | re.I)

    def link(m):
        if m[1] in names:
            return f'<a href="#{m[1]}">{names[m[1]]}</a>'
        faults.append(f"[#{m[1]}] points to no figure or table with a caption and that id")
        return m[1]
    return _outside(page, lambda t: re.sub(r"\[#([\w-]+)\]", link, t)), counts


# Headings and contents

def _headings(page, numbers, faults):
    """Gives headings a place to jump to, numbers them when wished, and fills the contents."""
    found, main, sub, seen = [], 0, 0, set()
    nav = re.search(r"<nav\b[^>]*class=[\"'][^\"']*\btoc\b[^>]*>(.*?)</nav>", page, re.S | re.I)

    def one(m):
        nonlocal main, sub
        level, tag, inside = int(m[1]), m[0][:m[0].index(">") + 1], m[2]
        said = attributes(tag)
        if "data-skip" in tag or nav and nav.start() <= m.start() < nav.end():
            return m[0]
        # The title of a box or of a line with a date is no part of the outline.
        if level == 3 and re.search(r"<(div|aside|td|li|article)\b[^>]*>\s*$", page[max(0, m.start() - 200):m.start()], re.I):
            return m[0]
        no = ""
        if level == 2:
            main, sub = main + 1, 0
            no = f"{main}"
        else:
            sub += 1
            no = f"{main}.{sub}"
        ident = said.get("id") or "part-" + (re.sub(r"[^a-z0-9]+", "-", bare(inside).lower()).strip("-")[:40] or no.replace(".", "-"))
        while ident in seen:
            ident += "-2"
        seen.add(ident)
        plain = not numbers or "data-plain" in tag or level == 3 and not main
        if plain and level == 2 and numbers:
            main -= 1
        found.append((level, ident, bare(inside), "" if plain else no))
        shown = "" if plain else f'<span class="no">{no}</span> '
        return f"{_with(tag, id=ident)}{shown}{inside}</h{level}>"
    page = re.sub(r"<h([23])\b[^>]*>(.*?)</h\1>", one, page, flags=re.S | re.I)
    nav = re.search(r"(<nav\b[^>]*class=[\"'][^\"']*\btoc\b[^>]*>)(.*?)</nav>", page, re.S | re.I)
    if nav and "<a" not in nav[2]:
        deep = int(attributes(nav[1]).get("data-depth", "3" if len(found) <= 26 else "2"))
        rows = "".join(
            f'<tr class="level-{level}"><td class="toc-no">{no}</td><td><a href="#{ident}">{html.escape(words)}</a></td>'
            f'<td class="toc-page"><a href="#{ident}"></a></td></tr>'
            for level, ident, words, no in found if level <= deep)
        if not rows:
            faults.append("the contents are empty: the page has no h2")
        title = nav[2].strip() or "<p class=\"toc-title\">Contents</p>"
        numbered = "" if any(no for *_, no in found) else " plain"
        page = page[:nav.start()] + nav[1] + title + f'<table class="toc-list{numbered}">{rows}</table></nav>' + page[nav.end():]
    return page, found


def _columns(page):
    """Columns of numbers stand at the right, also when nobody said so."""
    def table(m):
        whole = m[0]
        if re.search(r"(col|row)span|class=[\"'][^\"']*\b(toc-list|facts|totals|plain)\b", whole, re.I):
            return whole
        rows = re.findall(r"<tr\b.*?</tr>", whole, re.S | re.I)
        cells = [re.findall(r"<(t[dh])\b[^>]*>(.*?)</t[dh]>", r, re.S | re.I) for r in rows]
        body = [r for r in cells if r and any(k.lower() == "td" for k, _ in r)]
        if len(body) < 2 or len({len(r) for r in cells if r}) != 1:
            return whole
        right = set()
        for i in range(1, len(body[0])):
            texts = [bare(r[i][1]) for r in body]
            full = [t for t in texts if t not in ("", "–", "—", "-", "n/a")]
            if full and all(NUMBER.match(t) and len(t) < 16 for t in full):
                right.add(i)

        def row(r):
            at = -1

            def cell(c):
                nonlocal at
                at += 1
                return _with(c[0], **{"class": "num"}) if at in right and "num" not in c[0] else c[0]
            return re.sub(r"<t[dh]\b[^>]*>", cell, r[0], flags=re.I)
        return re.sub(r"<tr\b.*?</tr>", row, whole, flags=re.S | re.I) if right else whole
    return re.sub(r"<table\b.*?</table>", table, page, flags=re.S | re.I)


# Covers

def art(kind, tone, seed, w=210, h=297):
    """A drawing for the whole cover; the same title always gets the same one."""
    dice, out = random.Random(seed), []
    if kind == "waves":
        a, b, c = (dice.uniform(0, 6.3) for _ in range(3))
        for i in range(34):
            y0 = h * .50 + i * h * .0165
            swell = 5 + i * .75
            points = " ".join(f"{x},{y0 + swell * (math.sin(x / 34 + a + i * .07) + .6 * math.sin(x / 15 + b - i * .05) * math.sin(x / 80 + c)):.1f}"
                              for x in range(-4, w + 6, 3))
            out.append(f'<polyline points="{points}" fill="none" stroke="{tone}" stroke-width=".45" stroke-opacity="{.25 + .55 * (i / 34):.2f}"/>')
    elif kind == "arcs":
        side = w / 5
        for row in range(4):
            for col in range(5):
                x, y, turn, see = col * side, h - (4 - row) * side, dice.randrange(6), dice.choice((.10, .18, .3, .55, .9))
                if row == 0 and dice.random() < .5 or row == 1 and dice.random() < .2:
                    continue
                corner = ((x, y), (x + side, y), (x + side, y + side), (x, y + side))
                if turn < 4:
                    (px, py), (ax, ay), (bx, by) = corner[turn], corner[(turn + 1) % 4], corner[(turn + 3) % 4]
                    out.append(f'<path d="M{px:.1f} {py:.1f} L{ax:.1f} {ay:.1f} A{side} {side} 0 0 1 {bx:.1f} {by:.1f} Z" fill="{tone}" fill-opacity="{see}"/>')
                elif turn == 4:
                    out.append(f'<circle cx="{x + side / 2:.1f}" cy="{y + side / 2:.1f}" r="{side / 2}" fill="{tone}" fill-opacity="{see}"/>')
                else:
                    out.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{side}" height="{side}" fill="{tone}" fill-opacity="{see * .6:.2f}"/>')
    elif kind == "bars":
        n, last = 21, .2
        for i in range(n):
            last = min(.95, max(.12, last + dice.uniform(-.09, .15)))
            tall, wide_ = h * .52 * last, w / n
            out.append(f'<rect x="{i * wide_ + .8:.1f}" y="{h - tall:.1f}" width="{wide_ - 1.6:.1f}" height="{tall:.1f}" fill="{tone}" fill-opacity="{.14 + .6 * i / n:.2f}"/>')
    elif kind == "rings":
        x, y = w * dice.uniform(.7, .95), h * dice.uniform(.76, .82)
        for i in range(19):
            out.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{8 + i * 6.2:.1f}" fill="none" stroke="{tone}" stroke-width="{.35 if i % 5 else 1.3}" stroke-opacity="{.85 - i * .036:.2f}"/>')
        out.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="5" fill="{tone}"/>')
    elif kind == "dots":
        a, b = dice.uniform(0, 6.3), dice.uniform(0, 6.3)
        for row in range(27):
            for col in range(35):
                x, y = 3 + col * 6, h - 3 - row * 6
                r = 2.5 * (1 - row / 27) * (.55 + .45 * math.sin(x / 26 + a) * math.cos(y / 31 + b))
                if r > .22:
                    out.append(f'<circle cx="{x}" cy="{y}" r="{r:.2f}" fill="{tone}" fill-opacity=".75"/>')
    elif kind == "grid":
        for x in range(0, w + 1, 7):
            out.append(f'<line x1="{x}" y1="{h * .42:.0f}" x2="{x}" y2="{h}" stroke="{tone}" stroke-width="{.5 if x % 35 == 0 else .2}" stroke-opacity=".5"/>')
        for i in range(0, int(h * .58) + 1, 7):
            out.append(f'<line x1="0" y1="{h - i}" x2="{w}" y2="{h - i}" stroke="{tone}" stroke-width="{.5 if i % 35 == 0 else .2}" stroke-opacity=".5"/>')
        y, road = h * .79, []
        for x in range(0, w + 1, 14):
            road.append((x, y))
            y = max(h * .5, min(h * .83, y + dice.uniform(-20, 11)))
        out.append(f'<polyline points="{" ".join(f"{x},{y:.0f}" for x, y in road)}" fill="none" stroke="{tone}" stroke-width="1.5"/>')
        out += [f'<circle cx="{x}" cy="{y:.0f}" r="1.9" fill="{tone}"/>' for x, y in road[1:-1:2]]
    return (f'<svg class="art" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" preserveAspectRatio="xMidYMax slice">{"".join(out)}</svg>')


def _cover(page, look, tones, faults):
    found = re.search(r"(<(\w+)\b[^>]*class=[\"'][^\"']*\bcover\b[^>]*>)", page, re.I)
    if not found:
        return page
    said, end = attributes(found[1]), page.find(f"</{found[2]}>", found.end())
    inside = page[found.end():end]
    usual = {"editorial": "rings", "bold": "arcs", "technical": "grid", "classic": "none"}.get(look, "waves")
    kind = said.get("data-art", usual)
    if kind not in ARTS:
        faults.append(f"data-art can be {', '.join(ARTS)}, not {kind}")
        kind = usual
    photo = re.search(r"<img\b[^>]*class=[\"'][^\"']*\bphoto\b", inside, re.I)
    if photo or kind == "none":
        return page
    title = re.search(r"<h1\b[^>]*>(.*?)</h1>", inside, re.S | re.I)
    drawn = art(kind, tones.get(look, tones[""]), bare(title[1]) if title else "cover")
    return page[:found.end()] + drawn + page[found.end():]


def prepare(page, accent, look, tones, long, numbers):
    """The page with everything put in, what is wrong with it, and what it holds."""
    faults = []
    page = _charts(page, accent, faults)
    page, sources = _sources(page, faults)
    page, counts = _numbered(page, long, faults)
    page = _columns(page)
    page, headings = _headings(page, numbers, faults)
    page = _cover(page, look, tones, faults)
    if look == "editorial":
        page = re.sub(r"(<section\b[^>]*\bchapter\b[^>]*>\s*<h2\b[^>]*>(?:(?!</h2>).)*</h2>\s*<p\b[^>]*\blead\b[^>]*>(?:(?!</p>).)*</p>\s*<p>)\s*(\w)",
                      r'\1<span class="drop">\2</span>', page, flags=re.S | re.I)
    words = bare(KEPT.sub(" ", page))
    if re.search(r"lorem ipsum|\bTODO\b|\bXXX+\b", words, re.I):
        faults.append("there is still filler text: write the real words")
    held = {"words": len(words.split()), "figures": counts["Figure"], "tables": counts["Table"], "sources": sources,
            "headings": headings, "open": list(dict.fromkeys(re.findall(r"\[[A-Z][^\]\[@#]{1,40}\]", words)))}
    return page, faults, held
