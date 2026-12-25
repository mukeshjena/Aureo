"""Reads a real website, so that it can be rebuilt closely.

    python3 -m aureosite https://example.com [folder] [name]

Writes into the folder (original/ by default):
    spec.md     the page in order: sections, words, links, measured styles at 1280 and 390 px,
                pictures, colours, breakpoints, fonts, motion
    drawn/      the logos and icons that stand in the page as SVG
    pictures/   the pictures and videos of the page, in the size for wide screens and for phones
    page.html, style.css   the sources, to look things up
and next to the folder a first version of the page, complete and in clean code:
    index.html, site.css, site.js   (NAME.html and so on when a third word gives a NAME for an inner page;
                                     start.html in the folder when there is a page of that name already)
Only the standard library is needed.
"""
import html, os, re, sys, time, urllib.error, urllib.parse, urllib.request
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from html.parser import HTMLParser

from aureosite_css import PHONE, WIDE, Sheet, holds
from aureosite_page import Page, windows

AGENT = "Mozilla/5.0 (compatible; aureosite/1.0; reads one page)"
VOID = set("area base br col embed hr img input link meta param source track wbr".split())
SKIP = {"script", "style", "template", "svg", "iframe", "object"}
HEAVY = 30_000_000
FREE = [("sf pro", "Inter (tracking about -0.02em on large sizes); put -apple-system first"),
        ("helvetica now", "Inter Tight"), ("helvetica", "Inter Tight, or Arimo for the same widths"),
        ("sohne", "Hanken Grotesk"), ("s\u00f6hne", "Hanken Grotesk"), ("graphik", "Inter Tight"),
        ("circular", "Figtree"), ("cereal", "Figtree"), ("spotify mix", "Figtree"), ("google sans", "Outfit or Figtree"),
        ("product sans", "Outfit"), ("proxima", "Figtree"), ("gotham", "Montserrat"), ("avenir", "Nunito Sans"),
        ("futura", "Jost"), ("walsheim", "Outfit"), ("netflix", "Inter Tight"), ("ember", "Open Sans"),
        ("segoe", "Open Sans"), ("tiempos", "Source Serif 4"), ("canela", "Cormorant or Fraunces"),
        ("didot", "Bodoni Moda"), ("bodoni", "Bodoni Moda"), ("georgia", "Gelasio"), ("times", "Tinos"),
        ("suisse", "Inter Tight"), ("aeonik", "Manrope"), ("euclid", "Figtree"), ("apercu", "DM Sans"),
        ("national", "Work Sans"), ("din", "Barlow"), ("nike", "Bebas Neue or Anton"), ("trade gothic", "Oswald")]


def get(url, most=HEAVY, again=3):
    """What lies at an address. A server that is busy is asked again a little later."""
    try:
        return get_once(url, most)
    except urllib.error.HTTPError as e:
        if e.code not in (429, 500, 502, 503, 504) or not again:
            raise
        time.sleep(min(float(e.headers.get("Retry-After") or 2) if (e.headers.get("Retry-After") or "2").isdigit() else 2, 8))
    except OSError:
        if not again:
            raise
        time.sleep(5 - again)
    return get(url, most, again - 1)


def get_once(url, most):
    ask = urllib.request.Request(url, headers={"User-Agent": AGENT, "Accept": "*/*", "Accept-Language": "en-US,en"})
    with urllib.request.urlopen(ask, timeout=25) as r:
        body = r.read(most + 1)
        if len(body) > most:
            raise OSError("larger than 30 MB")
        return body, r.geturl(), r.headers


class Node:
    def __init__(self, tag, attrs, up):
        self.tag, self.up, self.kids = tag, up, []
        self.at = {k: (v or "") for k, v in attrs}
        self.classes = set(self.at.get("class", "").split())
        self.css, self.own, self.nth = {}, {}, {}

    def text(self):
        out = [k if isinstance(k, str) else " " if k.tag == "br" else k.text() for k in self.kids
               if isinstance(k, str) or (k.tag not in SKIP and k.tag != "noscript")]
        return re.sub(r"\s+", " ", "".join(out)).strip()

    def walk(self):
        yield self
        for k in self.kids:
            if isinstance(k, Node):
                yield from k.walk()

    def name(self):
        return self.tag + "".join("." + c for c in list(self.at.get("class", "").split())[:3])


class Tree(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.top = self.now = Node("root", [], None)
        self.styles, self.quiet = [], None

    def handle_starttag(self, tag, attrs):
        n = Node(tag, attrs, self.now)
        self.now.kids.append(n)
        if tag == "p" and self.now.tag == "p":
            self.now.kids.pop(); self.now = self.now.up; n.up = self.now; self.now.kids.append(n)
        if tag not in VOID:
            self.now = n

    def handle_startendtag(self, tag, attrs):
        self.now.kids.append(Node(tag, attrs, self.now))

    def handle_endtag(self, tag):
        n = self.now
        while n and n.tag != tag:
            n = n.up
        if n and n.up:
            self.now = n.up

    def handle_data(self, data):
        if self.now.tag == "style":
            self.styles.append(data)
        else:
            self.now.kids.append(data)


# ---------- pictures ----------
def srcset(text):
    out = []
    for part in re.split(r",\s+|,(?=https?:|/)", text or ""):
        bits = part.strip().split()
        if bits and not bits[0].startswith("data:"):
            m = re.match(r"([\d.]+)([wx])", bits[1]) if len(bits) > 1 else None
            out.append((bits[0], float(m[1]) if m else 1.0, m[2] if m else "x"))
    return out


def best(options, wanted):
    if not options:
        return None
    if options[0][2] == "w":
        big = [o for o in options if o[1] >= wanted]
        return min(big, key=lambda o: o[1])[0] if big else max(options, key=lambda o: o[1])[0]
    return max((o for o in options if o[1] <= 2), key=lambda o: o[1], default=options[0])[0]


def eager(node):
    """The same picture in the <noscript> behind one that is loaded later, where there is one."""
    late = any(s.at.get("srcset", "").startswith("data:") for s in node.walk()) or node.at.get("src", "").startswith("data:")
    kids = node.up.kids if late and node.up else []
    here = [k for k in kids if isinstance(k, Node)]
    for k in here[here.index(node) + 1:][:1] if node in here else []:
        if k.tag == "noscript":
            return next((x for x in k.walk() if x.tag == node.tag), node)
    return node


def picture(node):
    """The addresses for a wide screen and for a phone."""
    node, out = eager(node), []
    for size, wanted in ((WIDE, 1600), (PHONE, 780)):
        found = None
        if node.tag == "picture":
            for s in node.walk():
                a = s.at
                if s.tag == "source" and (not a.get("media") or holds(a["media"], size)) and "avif" not in a.get("type", ""):
                    found = best(srcset(a.get("srcset") or a.get("data-srcset", "")), wanted)
                    if found:
                        break
        img = node if node.tag == "img" else next((k for k in node.walk() if k.tag == "img"), None)
        if not found and img:
            a = img.at
            found = best(srcset(a.get("srcset") or a.get("data-srcset", "")), wanted) or a.get("data-src") or a.get("src")
        out.append(found if found and not found.startswith("data:") else None)
    return out


class Store:
    def __init__(self, base, folder):
        self.base, self.folder, self.jobs = base, os.path.join(folder, "pictures"), {}

    def name(self, link):
        if not link:
            return None
        url = urllib.parse.urljoin(self.base, html.unescape(link))
        if not url.startswith("http"):
            return None
        if url not in self.jobs:
            path = urllib.parse.urlparse(url).path
            stem, dot, ext = os.path.basename(path).rpartition(".")
            if not dot or len(ext) > 5:
                stem, ext = os.path.basename(path) or "picture", "jpg"
            stem = re.sub(r"[^\w.-]+", "-", urllib.parse.unquote(stem))[-70:].strip("-_.") or "picture"
            name, n = f"{stem}.{ext}", 2
            while name in self.jobs.values():
                name, n = f"{stem}-{n}.{ext}", n + 1
            self.jobs[url] = name
        return "pictures/" + self.jobs[url]

    def load(self):
        os.makedirs(self.folder, exist_ok=True)
        def one(job):
            url, name = job
            try:
                body, _, _ = get(url)
                with open(os.path.join(self.folder, name), "wb") as f:
                    f.write(body)
                return None
            except Exception as e:
                return f"{name}: {e} ({url})"
        with ThreadPoolExecutor(8) as pool:
            return [x for x in pool.map(one, list(self.jobs.items())[:160]) if x]


def drawings(page, folder):
    """Saves the drawings in the page, each once, and notes in the page where they lie."""
    os.makedirs(os.path.join(folder, "drawn"), exist_ok=True)
    names, shapes = {}, {}
    for m in re.finditer(r"<symbol\b([^>]*)>(.*?)</symbol>", page, flags=re.S):
        ident = re.search(r"\bid=[\"']([^\"']+)", m[1])
        if ident:
            shapes[ident[1]] = (re.search(r"viewBox=[\"']([^\"']+)", m[1]), m[2])

    def whole_shape(text):
        """A drawing that only points to one in the page, with that one inside."""
        use = re.search(r"<use\b[^>]*?href=[\"']#([^\"']+)[\"'][^>]*?(?:/>|>\s*</use>)", text)
        if not use or use[1] not in shapes:
            return text
        box, inner = shapes[use[1]]
        text = text.replace(use[0], inner)
        return text.replace("<svg", f'<svg viewBox="{box[1]}"', 1) if box and "viewBox" not in text else text

    def one(whole):
        whole = whole_shape(whole) if "<use" in whole else whole
        if whole not in names and len(names) < 400 and 60 < len(whole) < 80_000 and "<use" not in whole and "<symbol" not in whole:
            names[whole] = f"drawn/{len(names) + 1:02}.svg"
            text = whole if "xmlns=" in whole else whole.replace("<svg", '<svg xmlns="http://www.w3.org/2000/svg"', 1)
            open(os.path.join(folder, names[whole]), "w", encoding="utf-8").write(text)
        return whole.replace("<svg", f'<svg data-file="{names[whole]}"', 1) if whole in names else ""
    out, at, deep, start = [], 0, 0, 0
    for m in re.finditer(r"<svg\b(?:[^>\"']|\"[^\"]*\"|'[^']*')*?(/?)>|</svg\s*>", page):  # one may stand inside another
        if m[0].startswith("</"):
            if deep:
                deep -= 1
                if not deep:
                    out.append(one(page[start:m.end()])); at = m.end()
        elif not m[1]:
            if not deep:
                out.append(page[at:m.start()]); start = m.start()
            deep += 1
    return "".join(out) + (page[start:] if deep else page[at:])


# ---------- the words ----------
SHOWN = ["font-size", "line-height", "font-weight", "letter-spacing", "color", "text-transform", "text-align"]
BOX = ["display", "flex-direction", "justify-content", "align-items", "position", "z-index", "top", "height", "min-height", "width", "max-width", "margin", "padding", "padding-top", "padding-bottom",
       "background", "background-color", "background-image", "border-radius", "gap", "grid-template-columns", "backdrop-filter", "aspect-ratio"]


PLACE = ["position", "inset", "top", "right", "bottom", "left", "inset-inline-start", "inset-block-end", "width", "height", "min-height", "max-width", "max-height",
         "margin", "transform", "object-fit", "object-position", "aspect-ratio", "z-index", "order"]


def look(sheet, node, keys):
    a, b = sheet.of(node, WIDE), sheet.of(node, PHONE)
    out = []
    for k in keys:
        x, y = a.get(k), b.get(k)
        if (x or y) and x not in ("auto", "none", "0", "transparent", "static") and "var(" not in (x or ""):
            out.append(f"{k} {x}" if x == y else f"{k} {x or '-'} (phone {y or '-'})")
    return "; ".join(o[:150] for o in out)


def place(sheet, img):
    """Where a picture stands in its part of the page: over it, below the words, how wide and high."""
    out, x = [], img
    for _ in range(4):
        if x is None or x.tag in ("section", "main", "body", "header", "footer", "article"):
            break
        facts = look(sheet, x, PLACE)
        if facts:
            out.append(f"{x.name()}: {facts}")
        x = x.up
    return "  {" + " | ".join(out)[:700] + "}" if out else ""


def size(file):
    """Pixels of a picture, read from its first bytes."""
    try:
        b = open(file, "rb").read(200_000)
    except OSError:
        return ""
    if b[:8] == b"\x89PNG\r\n\x1a\n":
        return f"{int.from_bytes(b[16:20], 'big')}x{int.from_bytes(b[20:24], 'big')}"
    at = 2
    while b[:2] == b"\xff\xd8" and at + 9 < len(b) and b[at] == 0xFF:
        if 0xC0 <= b[at + 1] <= 0xCF and b[at + 1] not in (0xC4, 0xC8, 0xCC):
            return f"{int.from_bytes(b[at + 7:at + 9], 'big')}x{int.from_bytes(b[at + 5:at + 7], 'big')}"
        at += 2 + int.from_bytes(b[at + 2:at + 4], "big")
    return ""


def outline(root, sheet, store):
    """The page from top to bottom, one line for each thing."""
    lines, seen = [], set()

    def add(line):
        if line.startswith("\n##"):
            seen.clear()
        if line.lstrip().startswith(("#", "box:")) or line not in seen:
            seen.add(line); lines.append(line)

    def signs(n):
        found = [x.at["data-file"] for x in n.walk() if x.tag == "svg" and x.at.get("data-file")]
        return f" (drawing {', '.join(dict.fromkeys(found[:3]))})" if found else ""

    def go(n, inside):
        for k in n.kids:
            if isinstance(k, Node) and k.tag == "svg" and k.at.get("data-file"):
                name = n.at.get("aria-label") or n.at.get("title") or n.name()
                add(f"- drawing: {k.at['data-file']} in {name[:60]}")
            if not isinstance(k, Node) or k.tag in SKIP:
                continue
            if k.tag == "noscript" and not inside.get("lazy"):
                continue
            hidden = re.search(r"visuallyhidden|visually-hidden|sr-only|screen-reader", k.at.get("class", ""))
            if hidden and k.tag not in ("h1", "h2", "h3"):
                continue
            big = k.tag in ("section", "header", "footer", "nav", "article", "main", "aside", "form")
            if big or len(k.classes & inside["row"]) == 0 and re.search(r"(^|[-_ ])(tile|card|slide|banner|hero|module)([-_ ]|\d|$)", k.at.get("class", "")) and len(k.text()) > 12 and inside["deep"] < 4:
                mark = "##" if big else "###"
                add(f"\n{mark} {k.name()}" + (f" #{k.at['id']}" if k.at.get("id") else ""))
                facts = look(sheet, k, BOX)
                if facts:
                    add("   box: " + facts)
                go(k, {**inside, "deep": inside["deep"] + 1})
                continue
            if re.fullmatch(r"h[1-6]", k.tag):
                if k.text():
                    add(f"- {k.tag}: \"{k.text()}\"  [{look(sheet, k, SHOWN)}]")
                go(k, inside)
            elif k.tag in ("p", "li", "blockquote", "figcaption", "summary", "dt", "dd", "label") and k.text() and not any(
                    x.tag in ("ul", "ol", "p", "h2", "h3", "h4", "picture", "img", "section") for x in k.walk() if x is not k):
                links = [x for x in k.walk() if x.tag == "a" and x.at.get("href")]
                end = f" -> {links[0].at['href'][:90]}" if len(links) == 1 else ""
                facts = "" if k.tag == "li" else f"  [{look(sheet, k, SHOWN)}]"
                add(f"- {k.tag}: \"{k.text()[:600]}\"{end}{signs(k)}{facts}")
            elif k.tag in ("a", "button") and k.text():
                add(f"- {k.tag}: \"{k.text()[:160]}\" -> {k.at.get('href', '')[:90]}  [{look(sheet, k, SHOWN[:5] + ['background', 'background-color', 'border-radius', 'padding'])}]")
                go(k, inside)
            elif k.tag in ("picture", "img"):
                wide, phone = picture(k)
                if not wide and not phone:
                    inside["lazy"] = True
                    continue
                inside["lazy"] = False
                img = k if k.tag == "img" else next((x for x in k.walk() if x.tag == "img"), k)
                w, p = store.name(wide), store.name(phone)
                add(f"- picture: {w}" + (f" (phone {p})" if p and p != w else "") + f"  alt \"{img.at.get('alt', '')[:160]}\"" + place(sheet, img))
            elif k.tag == "video":
                links = [x.at.get("src") or x.at.get("data-src") for x in k.walk() if x.at.get("src") or x.at.get("data-src")]
                stem = next((v for a, v in k.at.items() if a.endswith("basepath")), "")
                links += [stem + "large.mp4", stem + "small.mp4"] if stem and not links else []
                more = " ".join(f"{a}={v[:120]}" for a, v in k.at.items() if a.startswith("data-") or a == "poster")
                add(f"- video: {', '.join(filter(None, map(store.name, links))) or 'no plain address'} {more}")
            elif k.tag in ("input", "select", "textarea"):
                add(f"- field: {k.at.get('type', k.tag)} \"{k.at.get('placeholder') or k.at.get('aria-label') or k.at.get('name', '')}\"")
            else:
                own = re.sub(r"\s+", " ", "".join(x for x in k.kids if isinstance(x, str))).strip()
                if len(own) > 2 and own != n.text():
                    add(f"- text: \"{own[:400]}\"  [{look(sheet, k, SHOWN)}]")
                for size in (WIDE, PHONE):
                    back = sheet.of(k, size).get("background-image", "") + sheet.of(k, size).get("background", "")
                    for u in re.findall(r"url\([\"']?([^\"')]+)", back):
                        if not u.startswith("data:"):
                            add(f"- background: {store.name(u)}")
                go(k, inside)

    go(root, {"row": set(), "deep": 0})
    return lines


def first_page(page, name, title, about, lang, points, css, url):
    """Writes the page with its styles and script, into the folder where there is one of that name already."""
    names = [f"{name}.html", f"{name}.css", f"{name}.js"] if name else ["index.html", "site.css", "site.js"]
    if any(map(os.path.exists, names)):
        names, page.at = ["start.html", "start.css", "start.js"], ""
    texts = page.build(title, about, lang, points, css, names, picture, eager, lambda link: urllib.parse.urljoin(url, link))
    if not page.at:
        names = [os.path.join(page.folder, n) for n in names]
    for name, text in zip(names, texts):
        open(name, "w", encoding="utf-8", newline="\n").write(text)
    return names


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    url = sys.argv[1] if "://" in sys.argv[1] else "https://" + sys.argv[1]
    folder = sys.argv[2] if len(sys.argv) > 2 else "original"
    os.makedirs(folder, exist_ok=True)
    try:
        body, url, head = get(url)
    except urllib.error.HTTPError as e:
        raise SystemExit(f"{url} answered {e.code}. " + ("It does not want to be read by programs; respect that and work from <aureo:look url> "
                         "and from what the person gives you." if e.code in (401, 403, 429, 451) else "Check the address."))
    except OSError as e:
        raise SystemExit(f"{url} could not be reached: {e}")
    page = body.decode(head.get_content_charset() or "utf-8", "replace")
    open(os.path.join(folder, "page.html"), "w", encoding="utf-8").write(page)
    tree = Tree()
    tree.feed(drawings(page, folder))
    links = [(n.at["href"], n.at.get("media", "")) for n in tree.top.walk() if n.tag == "link" and "stylesheet" in n.at.get("rel", "") and n.at.get("href")
             and not re.match(r"\s*(only\s+)?print\b", n.at.get("media", ""))]

    def style(link, media=""):
        full = urllib.parse.urljoin(url, html.unescape(link))
        try:
            css = get(full)[0].decode("utf-8", "replace")
            more = "".join(style(urllib.parse.urljoin(full, m)) for m in re.findall(r"@import\s+(?:url\()?[\"']?([^\"');]+)", css)[:5])
            css = more + re.sub(r"url\(\s*([\"']?)(?!data:|https?:|#)([^\"')]+)\1\s*\)",
                                 lambda m: f"url({urllib.parse.urljoin(full, m[2])})", css) + "\n"
            return f"@media {media} {{\n{css}}}\n" if "width" in media else css
        except Exception as e:
            print("style sheet not loaded:", full, e)
            bare.append(full)
            return ""
    bare = []  # the style sheets that are missing
    with ThreadPoolExecutor(6) as pool:
        css = "".join(pool.map(lambda x: style(*x), links)) + "\n".join(tree.styles)
    open(os.path.join(folder, "style.css"), "w", encoding="utf-8").write(css)
    sheet, store = Sheet(css), Store(url, folder)
    root = next((n for n in tree.top.walk() if n.tag == "body"), tree.top)
    lines = outline(root, sheet, store)

    used = Counter()
    for _, _, _, _, d in sheet.list:
        for k, v in d.items():
            if re.search(r"color|background|border|fill|shadow|^--", k):
                used.update(c.lower().replace(" ", "") for c in re.findall(r"#[0-9a-fA-F]{3,8}\b|rgba?\([^)]*\)|hsla?\([^)]*\)", v))
    points = Counter(re.sub(r"\s", "", m) for media, *_ in sheet.list for q in media for m in re.findall(r"\((?:min|max)-width\s*:\s*[\d.]+(?:px|em|rem)\s*\)", q))
    families = Counter(re.split(r",", d["font-family"])[0].strip("\"' ") for *_, d in sheet.list if "font-family" in d and "var(" not in d["font-family"])
    title = next((n.text() for n in tree.top.walk() if n.tag == "title"), "")
    about = next((n.at.get("content", "") for n in tree.top.walk() if n.tag == "meta" and n.at.get("name", "").lower() == "description"), "")
    out = [f"# {title}", url, about, "", "## Whole page", "body: " + look(sheet, root, SHOWN + ["background", "background-color", "font-family"]),
           "colours by use: " + ", ".join(f"{c} x{n}" for c, n in used.most_common(24)),
           "breakpoints: " + ", ".join(f"{m} x{n}" for m, n in points.most_common(12)),
           "fonts: " + ", ".join(f"{f} x{n}" for f, n in families.most_common(8))]
    for f, _ in families.most_common(8):
        near = next((free for name, free in FREE if name in f.lower()), None)
        if near:
            out.append(f"  closest free font to {f}: {near}")
    moves = re.findall(r"@keyframes\s+([\w-]+)", css)
    if moves:
        out.append("keyframes: " + ", ".join(dict.fromkeys(moves[:40])))
    ease = Counter(re.findall(r"cubic-bezier\([^)]*\)", css)).most_common(4)
    if ease:
        out.append("easing: " + ", ".join(e for e, _ in ease))
    counted = Counter()
    css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    for m, n in points.items():
        kind, v, unit = re.match(r"\((min|max)-width:\s*([\d.]+)(\w+)", m).groups()
        counted[int(float(v) * (1 if unit == "px" else 16)) - (kind == "min")] += n
    top = next((n for n in tree.top.walk() if n.tag == "html"), root)
    made = first_page(Page(root, sheet, store, folder, FREE), sys.argv[3] if len(sys.argv) > 3 else "", title, about, top.at.get("lang"), windows(counted), css, url)
    failed = store.load()

    def sized(m):
        pixels = size(os.path.join(folder, m[0]))
        return f"{m[0]} {pixels}" if pixels else m[0]
    lines = [re.sub(r"pictures/[\w.-]+\.(?:jpe?g|png)", sized, x, flags=re.I) if x.startswith("- picture") else x for x in lines]
    out += [""] + lines
    if failed:
        out += ["", "## Not loaded"] + failed
    text = "\n".join(out)
    open(os.path.join(folder, "spec.md"), "w", encoding="utf-8").write(text + "\n")
    words = len(root.text())
    print(f"{folder}/spec.md: {len(text)} characters, {sum(l.strip().startswith('#') for l in lines)} parts, "
          f"{len(store.jobs) - len(failed)} pictures and videos in {folder}/pictures")
    if words >= 200:
        print(f"{', '.join(made)}: a first version with every part, word and picture of the page and its measured styles. "
              "Go on from it: look at it beside the original, repair what differs, and add what moves. Do not write it anew.")
        if any("start." in n for n in made):
            print("There was a page of that name already, so this one lies in the folder. Is the old one poorer? "
                  "Remove its html, css and js file and run this again: then it becomes the page itself.")
    if bare:
        print(f"{len(bare)} of {len(links)} style sheets are missing, so the page looks bare. That is mostly the connection: "
              f"remove {', '.join(made)} and run this again before you go on.")
    if words < 600:
        print("The page holds few words: it is drawn by scripts. Go by the pictures of the page, and look for its data in page.html.")
    if failed:
        print(f"{len(failed)} files did not load; they are named at the end of spec.md.")


if __name__ == "__main__":
    main()
