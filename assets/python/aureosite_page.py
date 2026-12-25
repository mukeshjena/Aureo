"""Writes the first page of a rebuilt site for aureosite: the parts, words and pictures of the
original in clean code, with styles worked out for each width at which it changes."""
import html, os, re
from collections import Counter

from aureosite_css import PHONE, WIDE, fill

VOID = set("br hr img input source wbr track col".split())
GONE = set("script style template iframe object embed link meta base head title param noscript canvas audio map".split())
KEEP = set("alt aria-label aria-hidden aria-labelledby role title type placeholder width height lang dir colspan rowspan for "
           "name value start datetime viewbox".split())
FLAGS = {"checked", "disabled", "open", "hidden", "selected"}
# Words that say what something does to the eye, not what it is: poor names for a class.
PLAIN = re.compile(r"^(-?(m|p|w|h|z|gap|top|left|right|bottom|inset|size|min|max|col|row|grid|flex|order|basis|grow|shrink|text|font|leading|"
                   r"tracking|bg|border|rounded|shadow|opacity|overflow|object|items|justify|content|self|place|space|divide|ring|"
                   r"transition|duration|ease|delay|animate|translate|scale|rotate|origin|cursor|select|pointer|sr|aspect|line|"
                   r"underline|decoration|whitespace|break|truncate|align|float|clear|m[xytrbl]|p[xytrbl]|d|g|fs|fw|lh|css|sc|style|is|has|js|no)"
                   r"(-.*)?|flex|grid|block|inline|hidden|relative|absolute|fixed|sticky|static|container|isolate|uppercase|italic|group|peer|"
                   r"css-\w+|sc-\w+|\w{5,8}\d\w*)$")
DROP = re.compile(r"^(-(moz|ms|o|khtml)-|-webkit-(?!backdrop-filter|line-clamp|box-orient|font-smoothing|text-fill-color|background-clip|"
                  r"mask|overflow-scrolling|text-stroke|appearance))|^(zoom|filter$^|will-change|speak|orphans|widows|behavior|page-break.*)$")
SHY = re.compile(r"visuallyhidden|visually-hidden|sr-only|screen-reader|a11y", re.I)
# Fonts that anyone may load.
GOOGLE = {n.lower(): n for n in (
    "Geist,Geist Mono,Inter,Inter Tight,Roboto,Roboto Mono,Open Sans,Lato,Montserrat,Poppins,Raleway,Nunito,Nunito Sans,Work Sans,DM Sans,"
    "DM Serif Display,DM Mono,Manrope,Outfit,Figtree,Sora,Urbanist,Lexend,Rubik,Karla,Mulish,Barlow,Oswald,Anton,Bebas Neue,Jost,Archivo,"
    "Space Grotesk,Space Mono,Plus Jakarta Sans,Instrument Sans,Instrument Serif,Bricolage Grotesque,Hanken Grotesk,Red Hat Display,"
    "Public Sans,IBM Plex Sans,IBM Plex Mono,IBM Plex Serif,Source Sans 3,Source Serif 4,Noto Sans,Noto Serif,PT Sans,PT Serif,Libre Franklin,"
    "Libre Baskerville,EB Garamond,Cormorant,Cormorant Garamond,Playfair Display,Merriweather,Lora,Crimson Pro,Crimson Text,Fraunces,Newsreader,"
    "Bitter,Spectral,Arvo,Zilla Slab,JetBrains Mono,Fira Code,Fira Sans,Inconsolata,Ubuntu,Quicksand,Comfortaa,Cabin,Dosis,Heebo,Assistant,"
    "Albert Sans,Onest,Schibsted Grotesk,Syne,Unbounded,Epilogue,Be Vietnam Pro,Titillium Web,Exo 2,Overpass,Asap,Chivo,Caveat,Pacifico").split(",")}
SECRET = re.compile(r"password|cc-|card-?number|cvc|cvv|iban|otp|one-time", re.I)
NOTICE = re.compile(r"(enable|disabled?|without|requires?|did not run|turn on).{0,60}(java\s?script|scripts)|(java\s?script|scripts).{0,60}(disabled|enable|required|did not run|turned off)", re.I)
MENU = re.compile(r"menu|hamburger|burger|nav(igation)?[-_ ]?(toggle|button|open|trigger)|toggle[-_ ]?nav|(open|show|main)[^.]{0,12} nav", re.I)
SCRIPT = """// Films play while they are on the screen; everything holds still for people who ask for it.
const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
const films = document.querySelectorAll('video');
if ('IntersectionObserver' in window && !calm) {
  const watch = new IntersectionObserver((list) => list.forEach(({ target, isIntersecting }) => {
    if (isIntersecting) target.play().catch(() => {}); else target.pause();
  }), { threshold: 0.4 });
  films.forEach((film) => watch.observe(film));
}
// Galleries: endless, moved by swipe, dots and arrow keys, and by themselves while they are seen.
document.querySelectorAll('[data-gallery]').forEach((belt) => {
  const slides = [...belt.children], n = slides.length;
  const part = belt.closest('section, main') || document.body;
  const dots = [...part.querySelectorAll('[data-dots]')].map((row) => [...row.querySelectorAll('a, button')])
    .filter((row) => row.length === n || part.querySelectorAll('[data-gallery]').length === 1).flat().slice(0, n);
  const twin = (slide) => {
    const copy = slide.cloneNode(true);
    copy.setAttribute('aria-hidden', 'true');
    copy.inert = true;
    return copy;
  };
  belt.prepend(...slides.map(twin));
  belt.append(...slides.map(twin));
  const all = [...belt.children];
  const middle = (slide) => slide.offsetLeft + slide.offsetWidth / 2 - belt.clientWidth / 2;
  const nearest = () => all.reduce((best, slide, i) =>
    Math.abs(middle(slide) - belt.scrollLeft) < Math.abs(middle(all[best]) - belt.scrollLeft) ? i : best, 0);
  const go = (i, smooth = true) => belt.scrollTo({ left: middle(all[i]), behavior: smooth && !calm ? 'smooth' : 'instant' });
  let still = 0, held = calm, seen = false;
  const settle = () => {
    let now = nearest();
    if (now < n || now >= 2 * n) { now = n + (now % n); go(now, false); }
    dots.forEach((dot, i) => dot.setAttribute('aria-selected', String(i === now - n)));
  };
  belt.addEventListener('scroll', () => { clearTimeout(still); still = setTimeout(settle, 140); }, { passive: true });
  dots.forEach((dot, i) => dot.addEventListener('click', (e) => { e.preventDefault(); go(n + i); }));
  belt.tabIndex = 0;
  belt.addEventListener('keydown', (e) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (step) { e.preventDefault(); go(nearest() + step); }
  });
  ['pointerdown', 'focusin'].forEach((kind) => belt.addEventListener(kind, () => { held = true; }));
  part.querySelectorAll('button[aria-label]').forEach((button) => {
    if (/\\b(play|pause)\\b/i.test(button.ariaLabel || '')) button.addEventListener('click', () => { held = !held; });
  });
  if ('IntersectionObserver' in window) new IntersectionObserver(([e]) => { seen = e.isIntersecting; }, { threshold: 0.5 }).observe(belt);
  setInterval(() => { if (seen && !held && !document.hidden) go(nearest() + 1); }, 4000);
  const start = () => { go(n, false); settle(); };
  start();
  addEventListener('resize', start);
});
// The menu behind the button of the bar, on small screens.
const menu = document.querySelector('[data-menu]');
const opener = document.querySelector('[data-menu-button]');
if (menu && opener) {
  const solid = (el) => {
    for (; el; el = el.parentElement) {
      const colour = getComputedStyle(el).backgroundColor;
      if (!/, 0\\)$|transparent/.test(colour)) return colour.replace(/rgba\\((.+),[^,]+\\)/, 'rgb($1)');
    }
    return '#fff';
  };
  const show = (open) => {
    const box = opener.getBoundingClientRect();
    const bar = opener.closest('nav, header')?.getBoundingClientRect();
    menu.style.top = Math.max(box.bottom, Math.min(bar ? bar.bottom : 0, box.bottom + 24)) + 'px';
    menu.style.backgroundColor = solid(opener);
    menu.style.color = getComputedStyle(opener).color;
    menu.hidden = !open;
    opener.setAttribute('aria-expanded', String(open));
    document.documentElement.style.overflow = open ? 'hidden' : '';
  };
  // By place, since a wider part of the bar may lie over the button.
  document.addEventListener('click', (e) => {
    const box = opener.getBoundingClientRect();
    const hit = opener.contains(e.target) || (box.width > 0 && e.detail > 0 && e.clientX >= box.left && e.clientX <= box.right && e.clientY >= box.top && e.clientY <= box.bottom);
    if (hit) { e.preventDefault(); e.stopPropagation(); show(menu.hidden); }
  }, true);
  addEventListener('keydown', (e) => { if (e.key === 'Escape') show(false); });
  addEventListener('resize', () => { if (!opener.offsetWidth) show(false); });
}
// Forms take and send nothing in this copy.
document.querySelectorAll('form').forEach((form) => form.addEventListener('submit', (e) => e.preventDefault()));
"""


def family(key):
    """Properties that write over each other."""
    if key.startswith("--"):
        return key
    k = key.lstrip("-").replace("webkit-", "")
    if k in ("top", "right", "bottom", "left") or k.startswith("inset"):
        return "inset"
    if k in ("line-height",) or k.startswith("font") and "smoothing" not in k:
        return "font"
    if k in ("gap", "row-gap", "column-gap", "grid-gap"):
        return "gap"
    if k.startswith("grid-template") or k == "grid":
        return "grid"
    if k.startswith("border") and "radius" in k:
        return "radius"
    if re.match(r"(margin|padding|background|border|overflow|transition|animation|mask|list-style|text-decoration|outline|flex-(grow|shrink|basis)|flex$)", k):
        return "flex" if k.startswith("flex") else k.split("-")[0] if not k.startswith("text") else "text-decoration"
    return key


def groups(told):
    out = {}
    for k, v in told.items():
        out.setdefault(family(k), {})[k] = v
    return out


class Page:
    def __init__(self, root, sheet, store, folder, free):
        self.root, self.sheet, self.store, self.folder, self.free = root, sheet, store, folder, free
        self.at = folder.rstrip("/") + "/"  # the folder as the page names it
        self.names, self.taken, self.rules, self.fonts, self.moves = {}, {}, {}, [], set()
        self.sizes = [WIDE, PHONE]
        self.opener, self.menu = None, ""
        self.signs = set()  # fonts that hold icons
        self.belts, self.slides, self.inside = {}, {}, set()

    # ---------- styles ----------
    def told(self, node, size, about=""):
        """The own styles of an element at one window size, ready to be written."""
        have, out = self.sheet.of(node, size), {}
        own = self.sheet.own(node, size, about)
        if about:
            have = {**have, **{k: v for k, v in own.items() if k.startswith("--")}}
        for k, v in own.items():
            if k.startswith("--") or DROP.search(k) or not v:
                continue
            v = re.sub(r"\s+", " ", fill(v, have))
            if "var(" in v or "expression(" in v or "constant(" in v or v.startswith("-moz-") or "javascript:" in v:
                continue
            if "url(" in v:
                v = self.linked(v)
                if v is None:
                    continue
            if k in ("font-family", "font"):
                v = self.font(k, v)
            if k.startswith("animation"):
                self.moves.update(re.findall(r"[A-Za-z_][\w-]*", v))
            out.pop(k, None)
            out[k] = v
        return out if about else self.moving(node, out)

    # ---------- galleries ----------
    def find_belts(self, nodes):
        """Slides that lie on one spot and are moved by a script: they become a row to swipe."""
        for n in nodes:
            kids = [k for k in n.kids if not isinstance(k, str) and self.shown(k)]
            same = {(k.tag, (k.at.get("class", "").split() or [""])[0]) for k in kids}
            if len(kids) < 3 or len(same) != 1 or kids[0].tag not in ("li", "div", "article", "a", "section", "figure"):
                continue
            told = [self.told(k, WIDE) for k in kids]
            spots = {tuple(v for f, v in t.items() if family(f) in ("inset", "transform", "margin")) for t in told}
            full = all(any(x.tag in ("img", "picture", "video") for x in k.walk()) for k in kids)
            up, bar = n, False
            while up:
                bar, up = bar or up.tag in ("nav", "header"), up.up
            if all(t.get("position") == "absolute" for t in told) and len(spots) == 1 and full and not bar:
                self.belts[id(n)] = told[0].get("width", "")
                self.slides.update({id(k): True for k in kids})
                self.inside.update(id(x) for k in kids for x in k.walk() if x is not k)

    def moving(self, node, told):
        if told.get("opacity") in ("0", "0%", ".0", "0.0") and node.tag != "input" and (
                node.tag in ("img", "picture", "video") or told.get("position") not in ("absolute", "fixed")):
            # Waits for a script to let it appear.
            told = {k: v for k, v in told.items() if k not in ("opacity", "transform", "translate", "scale", "visibility", "filter")
                    and not (k == "color" and v == "transparent")}
        if id(node) in self.belts:
            gone = ("display", "width", "min-width", "max-width", "gap", "transform", "position", "left", "right", "scroll")
            out = {k: v for k, v in told.items() if k not in gone and family(k) not in ("overflow", "padding", "margin", "inset")}
            wide = self.belts[id(node)]
            return {**out, "display": "flex", "position": "relative", "width": "100vw", "margin": "0 calc(50% - 50vw)",
                    "padding": f"0 max(0px, calc(50vw - ({wide}) / 2))" if re.search(r"\d(px|vw|rem)", wide) else "0",
                    "box-sizing": "border-box", "overflow-x": "auto", "scroll-snap-type": "x mandatory", "scrollbar-width": "none"}
        if id(node) in self.slides:
            out = {k: v for k, v in told.items() if k not in ("transform", "visibility", "opacity") and family(k) != "inset"}
            return {**out, "position": "relative", "flex": "none", "scroll-snap-align": "center"}
        if id(node) in self.inside and told.get("opacity", "1") != "1" and node.text():
            return {k: v for k, v in told.items() if k != "opacity"}
        return told

    def linked(self, v):
        def one(m):
            link = m[2]
            if link.startswith(("data:", "#")):
                return m[0] if len(link) < 6000 else "none"
            name = self.store.name(link)
            return f"url({self.at}{name})" if name else "none"
        return re.sub(r"url\(\s*([\"']?)(.*?)\1\s*\)", one, v)

    def font(self, k, v):
        """Puts a free font behind the first one, so that it looks alike where that is not installed."""
        first = v.split(",")[0]
        near = next((n for name, n in self.free if name in first.lower()), None)
        own = re.sub(r"^.*(?:px|rem|em|%)(?:\s*/\s*\S+)?\s+", "", first).strip("\"' ") if k == "font" else first.strip("\"' ")
        own = re.sub(r"(?<=[a-z])(?=[A-Z])|[-_]", " ", own)
        own = re.sub(r"\s+(sans|variable|vf|web|fallback)$", "", own, flags=re.I) if own.lower() not in GOOGLE else own
        if not near and own.lower() in GOOGLE:
            near = GOOGLE[own.lower()]
        if not near:
            if v in ("inherit", "initial", "unset") or re.search(r"serif|monospace|system-ui|cursive|fantasy", v):
                return v
            kind = "monospace" if re.search(r"mono|code|console", v, re.I) else "Gelasio, serif" if re.search(r"serif|garamond|roman|text", re.sub("sans.?serif", "", v, flags=re.I), re.I) and "sans" not in v.lower() else '"Inter", system-ui, sans-serif'
            if "Inter" in kind and "Inter" not in self.fonts:
                self.fonts.append("Inter")
            return v + ", " + kind
        near = re.split(r"\s*(?:\(|,| or )", near)[0]
        if near not in self.fonts:
            self.fonts.append(near)
        if re.search(rf"(^|[\"', ]){re.escape(near)}([\"',]|$)", v):
            return v
        rest = v.split(",")[1:]
        at = next((i for i, x in enumerate(rest) if not re.search(r"sf pro|apple", x, re.I)), len(rest))
        return ",".join([first] + rest[:at] + [f'"{near}"'] + rest[at:])

    def whole(self, node):
        """All that is said about an element: at each size, for what stands before and after it, and under the mouse."""
        out = [tuple(self.told(node, s).items()) for s in self.sizes]
        extra = []
        for about in ("before", "after"):
            sets = [self.told(node, s, about) for s in self.sizes]
            if any(s.get("content", "none") not in ("none", "normal") for s in sets):
                if any(re.search(r"\\[ef][0-9a-f]{3}|[\ue000-\uf8ff]", s.get("content", ""), re.I) for s in sets):
                    family_ = sets[0].get("font-family") or self.sheet.of(node, WIDE).get("font-family", "")
                    self.signs.add(family_.split(",")[0].strip("\"' "))
                extra.append((about, tuple(tuple(s.items()) for s in sets)))
        over = self.told(node, WIDE, "hover")
        if over:
            extra.append(("hover", (tuple(over.items()),)))
        return tuple(out), tuple(extra)

    def seen(self, node):
        """Whether the element shows at any size."""
        return any(self.sheet.of(node, s).get("display") != "none" for s in self.sizes)

    def flows(self, node):
        """Whether it stands in a line of text at some size."""
        inline = "a abbr b bdi br button cite code em i img input label mark picture q s small span strong sub sup svg textarea time u video select".split()
        usual = "inline" if node.tag in inline else "block"
        return any(self.sheet.of(node, s).get("display", usual).startswith("inline")
                   and self.sheet.of(node, s).get("position") not in ("absolute", "fixed") for s in self.sizes)

    # ---------- names ----------
    def base(self, node):
        for c in node.at.get("class", "").split():
            c = re.sub(r"(__|--)?[\w-]*(?=__\w{5}$)", lambda m: m[0], c)
            c = re.sub(r"__[\w-]{5,6}$", "", c) if re.search(r"__(?=\w*\d)[\w-]{5,6}$", c) else c
            c = re.sub(r"[^\w-]", "", c).replace("_", "-").strip("-").lower()
            if len(c) > 2 and not PLAIN.match(c) and not c[0].isdigit():
                return c[:40]
        up = node.up
        while up and up.tag not in ("body", "html", "root"):
            if id(up) in self.names:
                stem = re.sub(r"-\d+$", "", self.names[id(up)])
                short = {"a": "link", "p": "text", "ul": "list", "li": "item", "img": "picture", "div": "box", "span": "part"}.get(node.tag, node.tag)
                return stem if stem.endswith("-" + short) else f"{stem}-{short}"[:48]
            up = up.up
        return {"a": "link", "p": "text", "ul": "list", "li": "item", "div": "box", "span": "part"}.get(node.tag, node.tag)

    def called(self, node, lifted):
        """The class of an element: the same one for all that look the same."""
        if id(node) in self.names or node.tag in ("html", "body"):
            return self.names.get(id(node), "")
        sizes, extra = self.whole(node)
        sizes = tuple(self.less(node.tag, dict(s), lifted) for s in sizes)
        if not any(sizes) and not extra:
            return ""
        base = self.base(node)
        key = (base, sizes, extra)
        if key not in self.taken:
            n = sum(k[0] == base for k in self.taken) + 1
            self.taken[key] = base if n == 1 else f"{base}-{n}"
            self.rules[self.taken[key]] = (sizes, extra)
        self.names[id(node)] = self.taken[key]
        return self.taken[key]

    def less(self, tag, told, lifted):
        """Without what the rule for the tag, or for everything, says already."""
        usual = {**lifted.get("*", {}), **lifted.get(tag, {})}
        out = {}
        for f, d in groups(told).items():
            if usual.get(f) != tuple(d.items()):
                out.update(d)
        return tuple(out.items())

    def lift(self, nodes):
        """What nearly all elements, or all of one tag, have in common, at every size."""
        out = {}
        by = {"*": nodes}
        for n in nodes:
            by.setdefault(n.tag, []).append(n)
        for tag, row in by.items():
            if len(row) < 3 or tag in ("html", "body"):
                continue
            count, holds = Counter(), Counter()
            for n in row:
                sizes = [groups(self.told(n, s)) for s in self.sizes]
                for f in sizes[0]:
                    d = tuple(sizes[0][f].items())
                    # A shorthand alone: another value of it writes over all of it.
                    if all(tuple(s.get(f, {}).items()) == d for s in sizes) and len(d) == 1 and d[0][0] == f:
                        count[f, d] += 1
                    if all(f in s and next(iter(s[f])) == f for s in sizes):
                        holds[f] += 1
            best = {}
            for (f, d), n in count.most_common():
                if holds[f] == len(row) and f not in best and out.get("*", {}).get(f) != d:
                    best[f] = d
            if best:
                out[tag] = best
        return out

    # ---------- menu ----------
    def shows(self, n, size):
        while n and n.tag != "root":
            told = self.sheet.of(n, size)
            if told.get("display") == "none" or told.get("visibility") == "hidden" or told.get("opacity") in ("0", "0%"):
                return False
            n = n.up
        return True

    def find_menu(self, nodes):
        """The button for the menu on phones, and the links that belong into it."""
        found = [n for n in nodes if self.shows(n, PHONE)] if any(MENU.search(" ".join(n.at.values())) for n in nodes) else []
        # Mostly it shows on small screens only; else its label has to say what it is.
        for n, sure in [(n, False) for n in found] + [(n, True) for n in found]:
            says = " ".join([n.at.get("aria-label", ""), n.at.get("class", ""), n.at.get("id", ""), n.at.get("title", "")])
            if n.tag not in ("button", "a", "label", "div") or n.tag == "div" and n.at.get("role") != "button" or not MENU.search(says) or re.search(r"close|dismiss|skip|back(?!drop|ground)|sub-?menu", says, re.I):
                continue
            if self.shows(n, WIDE) and not (sure and re.search(r"(open|toggle|main|show)\b.*\b(menu|navigation)", n.at.get("aria-label", ""), re.I)):
                continue
            bar, up = None, n.up
            while up and up.tag not in ("body", "root"):
                bar = up if up.tag in ("nav", "header") or re.search(r"header|navbar", up.at.get("class", ""), re.I) else bar
                up = up.up
            links, seen = [], set()
            # A bar whose links come by script lends those of the foot of the page.
            feet = [x for x in nodes if x.tag == "footer"][-1:]
            for a in (a for place in [bar] + feet if place and len(links) < 3 for a in place.walk()):
                # The first words name the link; a line about it may follow in an element of its own.
                name = next((t for t in (" ".join(k for k in x.kids if isinstance(k, str)).strip() for x in a.walk() if x.tag not in ("style", "script", "title")) if len(t) > 1), "") or a.at.get("aria-label", "")
                name = re.sub(r"\s+", " ", name)
                if a.tag == "a" and a.at.get("href") and 1 < len(name) < 40 and name.lower() not in seen and not re.match(r"skip|jump", name, re.I):
                    seen.add(name.lower())
                    links.append((name, self.address(a.at["href"])))
            if len(links) > 2:
                self.opener = n
                rows = "".join(f'\n  <a href="{html.escape(link)}">{html.escape(name, quote=False)}</a>' for name, link in links[:40])
                return f'\n<div class="site-menu" data-menu hidden>{rows}\n</div>'
        return ""

    # ---------- css ----------
    @staticmethod
    def block(sel, told, pad=""):
        return f"{pad}{sel} {{ " + "; ".join(f"{k}: {v}" for k, v in told) + "; }" if told else ""

    @staticmethod
    def changed(was, now):
        """What must be said to come from the styles of one size to those of another."""
        a, b, out = groups(dict(was)), groups(dict(now)), []
        for f in list(a) + [f for f in b if f not in a]:
            if a.get(f) == b.get(f) and list(a.get(f, ())) == list(b.get(f, ())):
                continue
            new = b.get(f, {})
            out += [(k, "revert") for k in a.get(f, {}) if k not in new] + list(new.items())
        return tuple(out)

    def css(self, heads, lifted, keyframes):
        """`heads` are the media queries of the sizes after the first; one for larger windows starts from the first again."""
        wide, rows = [], [[] for _ in heads]

        def put(sel, sizes):
            wide.append(self.block(sel, sizes[0]))
            was = sizes[0]
            for head, row, now in zip(heads, rows, sizes[1:]):
                row.append(self.block(sel, self.changed(sizes[0] if "min-" in head else was, now), "  "))
                was = was if "min-" in head else now
        for tag, d in lifted.items():
            told = tuple(x for v in d.values() for x in v)
            wide.append(self.block("*, *::before, *::after" if tag == "*" else tag, told))
        for tag in ("html", "body"):
            n = next((x for x in self.above() if x.tag == tag), None)
            if n:
                put(tag, self.whole(n)[0])
        for name, (sizes, extra) in self.rules.items():
            put("." + name, sizes)
            for about, more in extra:
                if about == "hover":
                    wide.append(self.block(f".{name}:hover", more[0]))
                else:
                    put(f".{name}::{about}", more)
        if self.belts:
            wide += ["body { overflow-x: clip; }", "[data-dots] :is(a, button) { opacity: .45; }", "[data-dots] [aria-selected=true] { opacity: 1; }"]
        if self.menu:
            wide += [".site-menu { position: fixed; inset: 48px 0 0; z-index: 9998; overflow-y: auto; padding: 16px 32px 64px; box-sizing: border-box; }", ".site-menu[hidden] { display: none; }",
                     ".site-menu a { display: block; padding: 11px 0; font-size: 24px; line-height: 1.25; font-weight: 600; letter-spacing: normal; color: inherit; text-decoration: none; }"]
        out = self.faces() + [x for x in wide if x]
        for head, row in zip(heads, rows):
            row = [x for x in row if x]
            if row:
                out += ["", f"@media ({head}) {{"] + row + ["}"]
        for name, body in keyframes:
            if name in self.moves:
                out += ["", f"@keyframes {name} {{{body}}}"]
        out += ["", "@media (prefers-reduced-motion: reduce) { *, *::before, *::after { animation: none !important; transition: none !important; } }"]
        return "\n".join(out) + "\n"

    def faces(self):
        """The icon fonts of the page: without them each icon is an empty box."""
        out = []
        for m in re.finditer(r"@font-face\s*\{([^}]*)\}", self.source):
            name = re.search(r"font-family:\s*[\"']?([^\"';}]+)", m[1])
            links = re.findall(r"url\(\s*[\"']?([^\"')]+)", m[1])
            if not name or name[1].strip() not in self.signs:
                continue
            held = next((x for x in links if re.match(r"data:[\w/;.-]*(font|woff)", x)), None)
            if held:
                out.append(f'@font-face {{ font-family: "{name[1].strip()}"; src: url({held}); }}')
                continue
            for end in ("woff2", "woff", "ttf"):
                link = next((x for x in links if re.search(rf"\.{end}(\?|#|$)", x)), None)
                if link:
                    rest = "".join(f"; {k}" for k in re.findall(r"font-(?:weight|style):\s*[^;}]+", m[1]))
                    out.append(f'@font-face {{ font-family: "{name[1].strip()}"; src: url({self.at}{self.store.name(link)}) format("{"truetype" if end == "ttf" else end}"){rest}; }}')
                    break
        return out

    def above(self):
        n = self.root
        while n:
            yield n
            n = n.up

    # ---------- html ----------
    def write(self, picture, eager):
        nodes = [n for n in self.root.walk() if n is not self.root and self.shown(n)]
        self.find_belts(nodes)
        self.menu = self.find_menu(nodes)
        lifted = self.lift(nodes)
        out = []

        def attrs(n, skip=()):
            row = []
            for k, v in n.at.items():
                if k in KEEP and k not in skip and v:
                    row.append(f' {k}="{html.escape(v)}"')
                elif k in FLAGS:
                    row.append(f" {k}")
            if n.at.get("id") and n.at["id"] in self.goals:
                row.append(f' id="{html.escape(n.at["id"])}"')
            if n is self.opener:
                row.append(" data-menu-button")
            if id(n) in self.belts:
                row.append(" data-gallery")
            elif self.belts and n.tag in ("ul", "ol", "div") and n.at.get("role") == "tablist":
                row.append(" data-dots")
            return "".join(row)

        def file(link):
            name = self.store.name(link)
            return self.at + name if name else ""

        def dense(n, link):
            """How large the file is meant to be shown, as the original says it."""
            for x in n.walk():
                for part in (x.at.get("srcset") or x.at.get("data-srcset", "")).split(", "):
                    bits = part.split()
                    if len(bits) == 2 and bits[0] == link and bits[1] not in ("1x",):
                        many = x.at.get("sizes", "") if bits[1].endswith("w") else ""
                        return " " + bits[1], f' sizes="{html.escape(many)}"' if many else ""
            return "", ""

        def go(n, deep, lazy):
            pad = "\n" + "  " * min(deep, 12)
            for k in n.kids:
                if isinstance(k, str):
                    text = html.escape(re.sub(r"\s+", " ", k), quote=False)
                    if text.strip():
                        out.append(text)
                    elif text and out and not out[-1].endswith((" ", "\n")):
                        out.append(pad if "\n" in k else " ")
                    continue
                if k.tag == "noscript" and lazy[0]:
                    lazy[0] = False
                    go(k, deep, [False])
                    continue
                if not self.shown(k):
                    continue
                loose = not self.flows(k)
                if loose and out and not out[-1].endswith("\n" + "  " * min(deep, 12)):
                    out.append(pad)
                name = self.called(k, lifted)
                cls = f' class="{name}"' if name else ""
                if k.tag == "svg":
                    out.append(self.drawing(k, lifted))
                elif k.tag in ("picture", "img"):
                    wide, phone = picture(k)
                    if not wide and not phone:
                        lazy[0] = True
                        continue
                    lazy[0] = False
                    img = k if k.tag == "img" else next((x for x in k.walk() if x.tag == "img"), k)
                    a, b = file(wide or phone), file(phone or wide)
                    inner = f' class="{self.called(img, lifted)}"' if img is not k and self.called(img, lifted) else ""
                    late = "" if len(out) < 400 else ' loading="lazy"'
                    from_, (much, many) = eager(k), dense(eager(k), wide or phone)
                    more_, less = dense(from_, phone or wide)
                    many = f' srcset="{html.escape(a)}{much}"{many}' if much else ""
                    tag = f'<img{cls if img is k else inner} src="{html.escape(a)}"{many} alt="{html.escape(img.at.get("alt", ""))}"{attrs(img, ("alt", "role", "type"))}{late}>'
                    if a != b or img is not k:
                        more = f'<source media="({self.heads[-1]})" srcset="{html.escape(b)}{more_}"{less}>' if a != b else ""
                        tag = f"<picture{cls if img is not k else ''}>{more}{tag}</picture>"
                    out.append(tag)
                elif k.tag == "video":
                    links = [x.at.get("src") or x.at.get("data-src") for x in k.walk() if x.at.get("src") or x.at.get("data-src")]
                    links = [file(x) for x in links if x]
                    still = f' poster="{html.escape(file(k.at["poster"]))}"' if k.at.get("poster") else ""
                    if links:
                        out.append(f'<video{cls} src="{html.escape(links[0])}"{still} muted playsinline preload="none"></video>')
                elif k.tag in VOID:
                    out.append(f"<{k.tag}{cls}{attrs(k)}>")
                else:
                    link = ""
                    if k.tag == "a" and k.at.get("href"):
                        link = f' href="{html.escape(self.address(k.at["href"]))}"'
                    out.append(f"<{k.tag}{cls}{link}{attrs(k)}>")
                    before = len(out)
                    go(k, deep + 1, [False])
                    if len(out) > before + 1 and "\n" in "".join(out[before:]) and not out[-1].endswith("\n") and self.airy(k):
                        out.append(pad)
                    out.append(f"</{k.tag}>")
        go(self.root, 0, [False])
        return re.sub(r"\n\s*\n+", "\n", "".join(out)).strip(), lifted

    def airy(self, n):
        """Whether space at its end does not show."""
        last = next((k for k in reversed(n.kids) if not isinstance(k, str) and self.shown(k)), None)
        return bool(last) and not self.flows(last)

    def shown(self, n):
        if n.tag in GONE or n.tag == "input" and n.at.get("type") == "hidden":
            return False
        if "popover" in n.at or n.tag == "dialog" and "open" not in n.at or "hidden" in n.at and n.at["hidden"] != "false":
            return False
        if n.tag == "form" and any(SECRET.search(x.at.get("type", "") + x.at.get("autocomplete", "") + x.at.get("name", "")) for x in n.walk() if x.tag == "input"):
            return False
        up = n.up
        while up and up.tag != "svg":
            up = up.up
        if up:
            return False
        if len(n.kids) < 12 and n.tag in ("div", "p", "noscript", "span") and NOTICE.search(n.text()[:400]) and len(n.text()) < 400:
            return False
        if n.tag == "svg" and not n.at.get("data-file"):
            return False
        return self.seen(n)

    def drawing(self, n, lifted):
        """A drawing with the colours and sizes that the styles give to it and to its lines."""
        try:
            text = open(os.path.join(self.folder, n.at["data-file"]), encoding="utf-8").read()
        except OSError:
            return ""
        text = re.sub(r"<!--.*?-->|<(title|desc|script|style|metadata)\b.*?</\1>", "", text, flags=re.S)
        nodes = [x for x in n.walk() if x.tag not in ("title", "desc", "script", "style", "metadata")]
        have = self.sheet.of(n, WIDE)
        count = iter(nodes)

        def one(m):
            node = next(count, None)
            if node is None or node.tag != m[1].lower():
                return m[0]
            inside = re.sub(r"\s+(class|data-[\w-]+|xmlns(:\w+)?|on\w+|focusable|tabindex)=(\"[^\"]*\"|'[^']*')", "", m[2])
            inside = re.sub(r"=\"(var\([^\"]*)\"", lambda v: f'="{fill(v[1], have)}"', inside)
            told = self.called(node, lifted)
            hide = ' aria-hidden="true"' if node is n and "aria-" not in inside else ""
            return f"<{m[1]}" + (f' class="{told}"' if told else "") + hide + inside + ">"
        return re.sub(r"<([a-zA-Z]\w*)((?:[^>\"']|\"[^\"]*\"|'[^']*')*)>", one, text.strip())

    def address(self, link):
        if link.startswith("#"):
            return link if len(link) > 1 else "#"
        if link.startswith(("mailto:", "tel:")):
            return link
        full = self.join(link)
        return full if full.startswith("http") else "#"

    def build(self, title, about, lang, windows, css, names, picture, eager, join):
        self.heads, self.join = [h for h, _ in windows], join
        self.sizes = [WIDE] + [size for _, size in windows]
        self.source = css
        self.goals = {n.at["href"][1:] for n in self.root.walk() if n.tag == "a" and re.match(r"#\w", n.at.get("href", ""))}
        body, lifted = self.write(picture, eager)
        frames = []
        for m in re.finditer(r"@keyframes\s+([\w-]+)\s*\{", css):
            depth, end = 1, m.end()
            while end < len(css) and depth:
                depth += {"{": 1, "}": -1}.get(css[end], 0)
                end += 1
            if m[1] not in dict(frames) and "var(" not in css[m.end():end - 1]:
                frames.append((m[1], css[m.end():end - 1].strip()))
        style = self.css(self.heads, lifted, frames)
        fonts = "".join("&family=" + f.replace(" ", "+") + ":wght@400;500;600;700" for f in self.fonts[:3])
        load = f'\n<link rel="stylesheet" href="https://fonts.googleapis.com/css2?{fonts[1:]}&display=swap">' if fonts else ""
        text = (f'<!doctype html>\n<html lang="{html.escape(lang or "en")}">\n<head>\n<meta charset="utf-8">\n'
                f'<meta name="viewport" content="width=device-width, initial-scale=1">\n<title>{html.escape(title)}</title>\n'
                f'<meta name="description" content="{html.escape(about)}">{load}\n<link rel="stylesheet" href="{names[1]}">\n</head>\n'
                f'<body>\n{body}{self.menu}\n<script src="{names[2]}"></script>\n</body>\n</html>\n')
        return text, style, SCRIPT


def windows(counted):
    """The widths at which the original changes most, as media queries with a window size inside each."""
    near = {}  # 1068, 1069 and 1070 are the same step
    for w in sorted(counted):
        home = next((k for k in near if abs(k - w) < 4), w)
        near[home] = near.get(home, 0) + counted[w]
    steps = sorted(((n, w) for w, n in near.items() if 560 <= w < WIDE[0]), reverse=True)[:4]
    often = sorted((w for n, w in steps if n * 12 > steps[0][0]), reverse=True) or [767]
    out = [(f"max-width: {w}px", (w, 1000)) for w in often]
    out[-1] = (out[-1][0], PHONE)
    large = [w for w, n in near.items() if WIDE[0] <= w < 1920 and n * 12 > max(near.values())]
    if large:
        out.insert(0, (f"min-width: {min(large) + 1}px", (min(large) + 160, 1000)))
    return out
