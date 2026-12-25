"""Good looking PDFs from a plain HTML page: the app brings fonts, looks, charts and page numbers.

    python3 -m aureodoc page.html out.pdf

The page holds only content, with classes: head, facts, two, cols, cards, numbers, note, tip, warn, key,
pull, steps, checks, crosses, totals, lead, kicker, muted, entry, tags, cover, toc, chapter, side, source,
sources, break, keep, poster. <chart type="column">…</chart> draws numbers (see aureochart), [@1] names source 1 and
[#id] a figure or table. On the body: class="editorial", "bold", "classic" or "technical" for another look,
data-accent="#1f6f54" for the colour, data-paper="Letter", data-numbers="yes" for numbered headings,
data-pages="1" for as many pages at most: sizes and gaps shrink a little until it fits. A <style> of the page
itself comes last and wins. What is printed at the end says what to repair.
"""

import contextlib
import io
import logging
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import aureodoc_parts as parts  # noqa: E402
from aureoease import thin as thin_of  # noqa: E402

HERE = Path(__file__).resolve().parent
FONTS = (("AureoSans", 400), ("AureoSans", 600), ("AureoSansItalic", 400), ("AureoSerif", 400), ("AureoSerif", 600),
         ("AureoSerifItalic", 400), ("AureoDisplay", 400), ("AureoGrotesk", 700), ("AureoMono", 400))
LOOKS = ("editorial", "bold", "classic", "technical")
PAPERS = {"a4": (210, 297), "letter": (215.9, 279.4), "legal": (215.9, 355.6), "a5": (148, 210), "a3": (297, 420)}
FOOT = "font: 8pt AureoSans, sans-serif; color: #7b838d;"
NUMBERS = f"""@page {{ @bottom-left {{ content: string(title); {FOOT} }}
@bottom-right {{ content: counter(page) " / " counter(pages); {FOOT} }} }}
@page :first {{ @bottom-left {{ content: none; }} }}
@page long {{ @top-left {{ content: string(chapter); margin-left: -18mm; white-space: nowrap; {FOOT} }} @top-right {{ content: none; }}
@bottom-left {{ content: string(title); margin-left: -18mm; {FOOT} }} @bottom-right {{ content: counter(page); {FOOT} color: #1c2128; }} }}
@page cover {{ @top-left {{ content: none; }} @bottom-left {{ content: none; }} @bottom-right {{ content: none; }} }}"""


# Colours

def _rgb(text):
    digits = text.strip().lstrip("#")
    if len(digits) == 3:
        digits = "".join(c * 2 for c in digits)
    if not re.fullmatch(r"[0-9a-fA-F]{6}", digits):
        sys.exit(f"aureodoc: data-accent is {text}, but must be a colour like #1f6f54")
    return tuple(int(digits[i:i + 2], 16) for i in (0, 2, 4))


def _mix(a, b, part):
    return tuple(round(x * (1 - part) + y * part) for x, y in zip(a, b))


def _light(rgb):
    parts = [c / 255 for c in rgb]
    parts = [c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4 for c in parts]
    return 0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2]


def _colours(accent):
    accent = _rgb(accent)
    white, ink = (255, 255, 255), accent
    # As words on white it has to be dark enough.
    while 1.05 / (_light(ink) + 0.05) < 4.6:
        ink = _mix(ink, (0, 0, 0), 0.08)
    over = white if 1.05 / (_light(accent) + 0.05) >= 3.6 else (20, 24, 29)
    deep = _mix(accent, (8, 14, 24), 0.5)
    while 1.05 / (_light(deep) + 0.05) < 8:
        deep = _mix(deep, (8, 14, 24), 0.1)
    if _light(accent) > .38:  # A light colour made darker is only muddy.
        deep = (31, 32, 36)
    named = {"ACCENT": accent, "INK": ink, "OVER": over, "TINT": _mix(accent, white, 0.92),
             "PALE": _mix(accent, white, 0.84), "HALF": _mix(accent, white, 0.5), "DEEP": deep}
    return {name: "#%02x%02x%02x" % rgb for name, rgb in named.items()}


# The page

def _said(page, name, usual, before="data-"):
    """The value of data-… on the html or body tag."""
    for tag in re.findall(r"<(?:html|body)\b[^>]*>", page, re.I):
        found = re.search(rf"\s{before}{name}\s*=\s*[\"']([^\"']+)", tag, re.I)
        if found:
            return found.group(1).strip()
    return usual


def _paper(page):
    name = re.sub(r"[^\w. ]", "", _said(page, "paper", "A4")).strip()
    return name, PAPERS.get(name.lower(), PAPERS["a4"])


def _prepared(page):
    """The page with charts, contents, numbers and cover, and with what the styles go by on its body."""
    classes = _said(page, "class", "", "").split()
    look = next((c for c in classes if c in LOOKS), "")
    holds = lambda name: re.search(rf"<\w+\b[^>]*class=[\"'][^\"']*\b{name}\b", page, re.I)
    long = bool(holds("cover") or holds("toc")) and _said(page, "layout", "") != "full"
    colours = _colours(_said(page, "accent", "#1f6f54"))
    numbers = _said(page, "numbers", "yes" if look == "technical" and long else "no") != "no"
    tones = {"": "#ffffff", "editorial": colours["INK"], "bold": colours["OVER"], "technical": colours["INK"]}
    page, faults, held = parts.prepare(page, colours["INK"], look, tones, long, numbers)
    if long:
        body = re.search(r"<body\b[^>]*>", page, re.I)
        if body:
            page = page[:body.start()] + parts._with(body[0], **{"class": "long"}) + page[body.end():]
        else:
            # Behind the head, or the styles in it would be taken for content.
            at = page.lower().find("</head>")
            at = at + 7 if at >= 0 else 0
            page = page[:at] + '<body class="long">' + page[at:]
    held["long"] = long
    return page, faults, held


def _poster(page):
    """The words of the title when the page is a poster."""
    if not re.search(r"<\w+\b[^>]*class=[\"'][^\"']*\bposter\b", page, re.I):
        return None
    title = re.search(r"<h1\b[^>]*>(.*?)</h1>", page, re.I | re.S)
    return re.sub(r"<[^>]+>", " ", title[1]).split() if title else ["Poster"]


def _big(words, wide):
    """The size of a poster's title: at most three lines, and its longest word fits."""
    longest, whole = max(map(len, words)), len(" ".join(words))
    # A letter of the title is about 0.6 of its size wide, a point 0.353 mm.
    fits = lambda letters: (wide - 30) / (letters * 0.6 * 0.353)
    return min(104, fits(longest), fits(whole / 2.4))


def _dressed(page, more="", size=1.0, browser=False):
    css = "\n".join((HERE / name).read_text(encoding="utf-8") for name in ("aureodoc.css", "aureodoc_looks.css"))
    if not browser:
        css = css.split("/*BROWSER*/")[0]
    paper, (wide, high) = _paper(page)
    if size != 1:
        css = re.sub(r"(?<![\w#])(\d*\.?\d+)(pt|mm)\b", lambda m: f"{float(m[1]) * size:.3f}{m[2]}", css)
    named = _colours(_said(page, "accent", "#1f6f54"))
    named |= {"PAPER": paper, "PAGEW": f"{wide}mm", "PAGEH": f"{high}mm", "BROAD": f"{wide - 46}mm"}
    if words := _poster(page):
        named["BIG"] = f"{_big(words, wide) * min(size, 1):.1f}pt"
    for name, value in named.items():
        css = re.sub(rf"\b{name}\b", value, css)
    faces = "".join(
        f"@font-face {{ font-family: {family.removesuffix('Italic')}; font-weight: {weight}; "
        f"font-style: {'italic' if family.endswith('Italic') else 'normal'}; "
        f"src: url('{(HERE / 'fonts' / f'{family}-{weight}.ttf').as_uri()}'); }}\n"
        for family, weight in FONTS)
    style = f"<style>\n{faces}{css}\n{more}\n</style>"
    if "charset" not in page[:2000].lower():
        style = '<meta charset="utf-8">' + style
    for place in (r"<head\b[^>]*>", r"<html\b[^>]*>", r"<!doctype[^>]*>"):
        found = re.search(place, page, re.I)
        if found:
            return page[:found.end()] + style + page[found.end():]
    return "<!doctype html>" + style + page


def _fitted(page, draw):
    """Draws smaller and smaller until there are no more pages than wished; tells the size and what came out."""
    said = _said(page, "pages", "")
    most = int(said) if said.isdigit() and int(said) > 0 else None
    sizes = (1.0, 0.95, 0.9, 0.85, 0.8)
    if _poster(page):
        most, sizes = most or 1, (1.4, 1.35, 1.3, 1.25, 1.2, 1.15, 1.1, 1.05, *sizes, 0.75, 0.7)
    for size in sizes:
        count, made = draw(size)
        if not most or count <= most:
            return size, count, made, []
    return size, count, made, [f"{count} pages, but at most {most} are wished: shorten the text"]


# With WeasyPrint

def _children(box):
    return [c for c in box if isinstance(c.tag, str)]


def _in_rows(tree):
    """The boxes side by side in rows, with room between them."""
    for box in tree.iter():
        if not isinstance(box.tag, str) or "cards" not in (box.get("class") or "").split():
            continue
        cells = _children(box)
        if not cells:
            continue
        wide = int(box.get("data-columns") or 0) or (len(cells) if len(cells) <= 4 else 3)
        make = lambda name: box.makeelement("div", {"class": name})
        for cell in cells:
            box.remove(cell)
        for at in range(0, len(cells), wide):
            row = make("cards-row")
            for n in range(wide):
                if n:
                    row.append(make("gap"))
                row.append(cells[at + n] if at + n < len(cells) else make("none"))
            box.append(row)


def _free_tables(html):
    """A table right inside a flexible box is put in the wrong place, one in a box of its own not."""
    from weasyprint.css import get_all_computed_styles
    try:
        style = get_all_computed_styles(html)
        parents = [(p, c) for p in html.etree_element.iter() if isinstance(p.tag, str)
                   for c in _children(p) if c.tag == "table"]
        for parent, table in parents:
            if "flex" in style(parent)["display"]:
                place = list(parent).index(table)
                own = parent.makeelement("div", {})
                parent.remove(table)
                own.append(table)
                parent.insert(place, own)
    except Exception:  # Another version keeps its styles elsewhere; the page is made all the same.
        pass


def _has_weasyprint():
    # Without its libraries it prints a page of advice.
    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
        try:
            import weasyprint  # noqa: F401
            return True
        except (ImportError, OSError):
            return False


class _Heard(logging.Handler):
    def __init__(self):
        super().__init__(logging.WARNING)
        self.lines = []

    def emit(self, record):
        line = record.getMessage()
        if "grid" in line:
            self.lines.append("CSS grid is not known here: use the classes cards or two")
        elif record.levelno >= logging.ERROR:
            self.lines.append(line[:160])


def _drawn(page, base):
    from weasyprint import HTML
    html = HTML(string=page, base_url=str(base))
    _in_rows(html.etree_element)
    _free_tables(html)
    return html.render()


def _words(page):
    """Every piece of text on a page, with where it lies."""
    out = []
    for box in page._page_box.descendants(placeholders=True):
        if str(getattr(box, "element_tag", "")).endswith("::marker"):
            continue
        text = getattr(box, "text", None)
        if isinstance(text, str) and text.strip() and getattr(box, "width", 0):
            out.append((box.position_x, box.position_y, box.width, box.height, text.strip()))
    return out


def _faults(pages):
    out = []
    for number, page in enumerate(pages, 1):
        words = _words(page)
        if not words:
            out.append(f"page {number} is empty")
            continue
        for x, _, w, _, text in words:
            if x < -1 or x + w > page.width + 1:
                out.append(f"page {number}: \"{text[:40]}\" leaves the paper")
        # Lines may be close, so only the middle of each counts.
        for i, (x, y, w, h, text) in enumerate(words[:1500]):
            for a, b, c, d, other in words[i + 1:1500]:
                across = min(x + w, a + c) - max(x, a)
                down = min(y + h * .7, b + d * .7) - max(y + h * .3, b + d * .3)
                if across > 2 and down > 1:
                    out.append(f"page {number}: \"{text[:30]}\" and \"{other[:30]}\" lie on each other")
        full, contents = _filled(page)
        if number == len(pages) > 1 and full < .2:
            out.append(f"page {number}, the last, holds only a few lines: shorten the text, or give it more to say")
        elif 1 < number < len(pages) and full < .45 and not contents:
            out.append(f"page {number} is {1 - full:.0%} empty below \"{words[-1][4][:40] if len(words) == 1 else _last(page, words)}\": "
                       "fill it with what belongs there, move the figure that did not fit behind the next text, or take away the page break")
    return out


def _last(page, words):
    low = [w for w in words if w[1] + w[3] < page.height - 80] or words
    return max(low, key=lambda w: w[1])[4][:40]


def _filled(page):
    """How far down a page goes, from 0 to 1, and whether it is a cover or the contents, which may end early."""
    low, special = 0, False
    top, foot = 80, page.height - 80
    for box in page._page_box.descendants(placeholders=True):
        element = getattr(box, "element", None)
        classes = (element.get("class") or "").split() if element is not None and hasattr(element, "get") else []
        special = special or bool({"toc-list", "cover", "back"} & set(classes))
        words = isinstance(getattr(box, "text", None), str) and box.text.strip()
        if (words or "Replaced" in type(box).__name__) and isinstance(getattr(box, "height", None), (int, float)):
            if box.position_y + box.height < foot + 12:
                low = max(low, box.position_y + box.height)
    return max(0, (low - top) / (foot - top)), special


@contextlib.contextmanager
def _quiet():
    """The font library talks to the screen past Python."""
    sys.stderr.flush()
    kept, nothing = os.dup(2), os.open(os.devnull, os.O_WRONLY)
    os.dup2(nothing, 2)
    try:
        yield
    finally:
        os.dup2(kept, 2)
        os.close(kept)
        os.close(nothing)


def _joined(page, pages):
    """A chapter begins on the page before when that one would stay mostly empty. One at a time: it moves the rest."""
    for number, (before, sheet) in enumerate(zip(pages, pages[1:]), 1):
        full, special = _filled(before)
        if number == 1 or special or full >= .5:
            continue
        for m in re.finditer(r"<section\b[^>]*\bchapter\b[^>]*>(?=\s*<h2\b[^>]*\bid=\"([^\"]+)\")", page):
            if m[1] in sheet.anchors:
                return page[:m.start()] + m[0].replace("chapter", "follows") + page[m.end():]
    return page


def _with_weasyprint(page, base, out):
    heard, log = _Heard(), logging.getLogger("weasyprint")
    log.handlers, log.propagate = [heard], False

    def draw(size, more=""):
        heard.lines.clear()
        made = _drawn(_dressed(page, more, size), base)
        return len(made.pages), made
    size, count, made, long = _fitted(page, draw)
    if count > 1:
        count, made = draw(size, NUMBERS)
        for _ in range(4):
            joined = _joined(page, made.pages)
            if joined == page:
                break
            page = joined
            count, made = draw(size, NUMBERS)
    made.write_pdf(out)
    places = {name: n for n, sheet in reversed(list(enumerate(made.pages, 1))) for name in sheet.anchors}
    return count, long + _faults(made.pages) + heard.lines, places


# With a browser

def _browser():
    import shutil
    for name in ("msedge", "google-chrome", "chromium", "chromium-browser", "chrome", "microsoft-edge"):
        if shutil.which(name):
            return shutil.which(name)
    places = [os.environ.get(n, "") for n in ("ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA")]
    kinds = ("Microsoft/Edge/Application/msedge.exe", "Google/Chrome/Application/chrome.exe")
    all_ = [Path(p) / k for p in places if p for k in kinds]
    all_ += [Path("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
             Path("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge")]
    return next((str(p) for p in all_ if p.is_file()), None)


def _places(made):
    """The page of every place a link jumps to, as the browser wrote it down."""
    made = made.decode("latin-1")
    order, places = {}, {}
    kids = {n: re.findall(r"(\d+) 0 R", k) for n, k in re.findall(r"(\d+) 0 obj\s*<<[^>]*?/Type\s*/Pages\b.*?/Kids\s*\[(.*?)\]", made, re.S)}
    kids |= {n: re.findall(r"(\d+) 0 R", k) for n, k in re.findall(r"(\d+) 0 obj\s*<<[^>]*?/Kids\s*\[(.*?)\][^>]*?/Type\s*/Pages\b", made, re.S)}

    def walk(n):
        for kid in kids.get(n, ()):
            if kid in kids:
                walk(kid)
            else:
                order[kid] = len(order) + 1
    inner = {k for all_ in kids.values() for k in all_}
    for root in (n for n in kids if n not in inner):
        walk(root)
    for name, at in re.findall(r"/([^\s/<>\[\]()]+)\s*\[\s*(\d+) 0 R\s*/XYZ", made):
        if at in order:
            places[re.sub(r"#([0-9A-Fa-f]{2})", lambda m: chr(int(m[1], 16)), name)] = order[at]
    return places


def _with_browser(browser, page, base, out):
    def draw(text):
        # Next to the page, so that its pictures are found.
        with tempfile.NamedTemporaryFile("w", suffix=".html", dir=base, delete=False, encoding="utf-8") as f:
            f.write(text)
        try:
            with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as own:
                subprocess.run([browser, "--headless", "--disable-gpu", "--no-pdf-header-footer",
                                f"--user-data-dir={own}", f"--print-to-pdf={out}", Path(f.name).as_uri()],
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=90, check=False)
        finally:
            os.unlink(f.name)
        if not out.is_file():
            sys.exit("aureodoc: the browser made no file")
        return len(re.findall(rb"/Type\s*/Page\b(?!s)", out.read_bytes()))
    if out.is_file():
        out.unlink()
    title = re.search(r"<h1\b[^>]*>(.*?)</h1>", page, re.S | re.I)
    # A browser knows neither the names of chapters nor the pages of links: both are written in.
    words = parts.bare(title[1]).replace("\\", "").replace('"', "\\\"") if title else ""
    foot = NUMBERS.replace("string(title)", f'"{words}"').replace("string(chapter)", '""').replace("margin-left: -18mm; ", "")
    size, pages, _, long = _fitted(page, lambda size: (draw(_dressed(page, foot, size, True)), None))
    places = _places(out.read_bytes())
    if "toc-page" in page:
        page = re.sub(r'(<td class="toc-page"><a href="#([^"]+)">)', lambda m: m[1] + str(places.get(m[2], "")), page)
        pages = draw(_dressed(page, foot, size, True))
    elif pages == 1:
        draw(_dressed(page, "", size, True))
    return pages, long, places


def _chapters(page):
    """Title and number of words of every chapter."""
    found = re.split(r"<h2\b[^>]*>", re.sub(r"<(style|script|svg)\b.*?</\1>", " ", page, flags=re.S | re.I), flags=re.I)[1:]
    halves = [re.split(r"</h2>", c, maxsplit=1, flags=re.I) for c in found]
    return [(parts.bare(h[0]), len(re.sub(r"<[^>]+>", " ", h[1]).split())) for h in halves if len(h) == 2]


def _report(out, pages, faults, held, places, seen, thin=()):
    count = lambda n, word: f"{n:,} {word}{'' if n == 1 else 's'}"
    parts_ = [count(pages, "page"), count(held["words"], "word")]
    parts_ += [count(held[k], k[:-1]) for k in ("figures", "tables", "sources") if held[k]]
    print(f"Saved {out.name}: {', '.join(parts_)}")
    if held["long"]:
        print("Pages: " + "; ".join(f"{no + ' ' if no else ''}{words} {places.get(ident, '?')}"
                                    for level, ident, words, no in held["headings"] if level == 2))
    if held["open"]:
        print("Still open, tell the person: " + ", ".join(held["open"][:12]))
    if faults:
        print("To repair:\n- " + "\n- ".join(faults[:12]))
        if len(faults) > 12:
            print(f"- and {len(faults) - 12} more of these")
    if thin:
        print("Not good enough to hand over yet:\n- " + "\n- ".join(thin))
    elif seen and not faults:
        print("Checked: no text overlaps or leaves the paper, no page is empty.")
    here = Path.cwd().resolve()
    shown = (out.relative_to(here) if out.is_relative_to(here) else out).as_posix()
    print(f"Now look at every page yourself: <aureo:look path=\"{shown}\" pages=\"1-{min(pages, 8)}\"/>")


def pdf(source, out=None):
    """Makes the PDF, prints how it came out, and returns its path."""
    source = Path(source).resolve()
    if not source.is_file():
        sys.exit(f"aureodoc: there is no file {source}")
    out = Path(out).resolve() if out else source.with_suffix(".pdf")
    out.parent.mkdir(parents=True, exist_ok=True)
    page, wrong, held = _prepared(source.read_text(encoding="utf-8-sig"))
    seen = _has_weasyprint()
    if seen:
        with _quiet():
            pages, faults, places = _with_weasyprint(page, source.parent, out)
    elif _browser():
        pages, faults, places = _with_browser(_browser(), page, source.parent, out)
    else:
        sys.exit("aureodoc: WeasyPrint is missing. In the app: aureo add pdf. Elsewhere: pip install weasyprint")
    if pages > 1 and re.search(r"poster", source.stem + " " + out.stem, re.I):
        faults = [parts.POSTER, *faults]
    thin = thin_of(_chapters(page), held["figures"] + held["tables"], held["sources"], pages, "example" in page.lower()) if held["long"] else []
    _report(out, pages, list(dict.fromkeys(wrong + faults)), held, places, seen, thin)
    return str(out)


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] in ("-h", "--help"):
        sys.exit(__doc__)
    pdf(*sys.argv[1:3])
