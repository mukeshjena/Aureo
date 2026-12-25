"""The styles of a page worked out without a browser: a small cascade for aureosite."""
import re

WIDE, PHONE = (1280, 800), (390, 844)


def holds(media, size):
    """Whether a media query holds at this window size."""
    w, h = size
    for part in media.lower().split(","):
        turned = re.match(r"\s*not\s+(all\s+and\b)?", part)
        if turned:
            if not holds(part[turned.end():], size):
                return True
            continue
        ok = "print" not in part and "speech" not in part
        for kind, name, value, unit in re.findall(r"(min|max)-(width|height)\s*:\s*([\d.]+)(px|em|rem)", part):
            v = float(value) * (1 if unit == "px" else 16)
            have = w if name == "width" else h
            ok = ok and (have >= v if kind == "min" else have <= v)
        for a, v, unit in re.findall(r"width\s*(>=|<=|>|<)\s*([\d.]+)(px|em|rem)", part):
            v = float(v) * (1 if unit == "px" else 16)
            ok = ok and {">=": w >= v, "<=": w <= v, ">": w > v, "<": w < v}[a]
        for v, unit, a in re.findall(r"([\d.]+)(px|em|rem)\s*(<=|<)\s*width", part):
            v = float(v) * (1 if unit == "px" else 16)
            ok = ok and (w > v or a == "<=" and w == v)
        if re.search(r"prefers-reduced-motion:\s*reduce|prefers-color-scheme:\s*dark|orientation:\s*landscape\)?$|"
                     r"prefers-contrast|forced-colors|hover:\s*none", part) and "not" not in part:
            ok = ok and (size == WIDE and "landscape" in part)
        if ok:
            return True
    return False


def apart(body):
    """The declarations of a rule, and the rules written inside it."""
    plain, inner, at = [], [], 0
    while True:
        brace = body.find("{", at)
        if brace < 0:
            return "".join(plain) + body[at:], inner
        start = max(body.rfind(";", at, brace), body.rfind("}", at, brace)) + 1 or at
        depth, end = 1, brace + 1
        while end < len(body) and depth:
            depth += {"{": 1, "}": -1}.get(body[end], 0)
            end += 1
        plain.append(body[at:start])
        inner.append((body[start:brace].strip(), body[brace + 1:end - 1]))
        at = end


def halves(sel):
    """A list of selectors, cut at its outer commas."""
    out, depth, last = [], 0, 0
    for i, c in enumerate(sel):
        depth += (c in "([") - (c in ")]")
        if c == "," and not depth:
            out.append(sel[last:i]); last = i + 1
    return [x.strip() for x in out + [sel[last:]] if x.strip()]


def rules(css, media=(), around=None):
    """(media queries, selector, declarations) of a style sheet, nested groups opened."""
    if around is None:
        css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    at, n = 0, len(css)
    while at < n:
        brace = css.find("{", at)
        if brace < 0:
            return
        head = css[at:brace]
        if ";" in head:
            head = head.rsplit(";", 1)[1]
        head, depth, end = head.strip(), 1, brace + 1
        while end < n and depth:
            depth += {"{": 1, "}": -1}.get(css[end], 0)
            end += 1
        yield from one_rule(head, css[brace + 1:end - 1], media, around)
        at = end


def one_rule(head, body, media, around):
    if head.startswith(("@media", "@supports", "@layer", "@container")):
        if re.match(r"@supports\s+not", head):
            return
        if head.startswith(("@media", "@container")):
            media += (re.sub(r"^@\w+\s*", "", head),)
        if around is None:
            yield from rules(body, media)
            return
        head = around
    elif head.startswith("@") or not head:
        return
    elif around is not None:
        head = ",".join(x.replace("&", a) if "&" in x else f"{a} {x}" for a in halves(around) for x in halves(head))
    inner = []
    if "{" in body:
        body, inner = apart(body)
    if body.strip():
        yield media, head, body
    for h, b in inner:
        yield from one_rule(h, b, media, head)


TOKEN = re.compile(r"\s*([>+~])\s*|(\s+)|(\*|[a-zA-Z][\w-]*)|\.((?:\\.|[\w-]|[^\x00-\x7f])+)|#([\w-]+)|"
                   r"\[\s*([\w-]+)\s*(?:([*^$~|]?=)\s*[\"']?([^\"'\]]*)[\"']?\s*[iI]?)?\]|(::?)([\w-]+)(?:\(((?:[^()]|\((?:[^()]|\([^()]*\))*\))*)\))?")
PLACES = {"first-child": (0, 1, 0), "last-child": (0, 1, 1), "first-of-type": (0, 1, 2), "last-of-type": (0, 1, 3)}


def steps(text):
    """The a and b of an+b."""
    text = text.replace(" ", "").lower().replace("odd", "2n+1").replace("even", "2n")
    m = re.fullmatch(r"([+-]?\d*)n([+-]\d+)?|([+-]?\d+)", text)
    if not m:
        return None
    if m[3]:
        return 0, int(m[3])
    return int(m[1] + "1" if m[1] in ("", "+", "-") else m[1]), int(m[2] or 0)


def compile_one(sel):
    """A selector as (parts from right to left, weight, what it is about); None when it cannot be told
    without a browser. It is about the element itself (""), its "before", "after" or "hover"."""
    sel, about = sel.strip(), ""
    chain, now, weight, at = [], [], [0, 0, 0], 0

    def add(more):
        for i in range(3):
            weight[i] += more[i]
    while at < len(sel):
        m = TOKEN.match(sel, at)
        if not m or m.end() == at:
            return None
        at = m.end()
        step, space, tag, cls, ident, attr, how, val, _, pseudo, inner = m.groups()
        if step or space:
            if at < len(sel) and (now or chain):
                if about == "hover" or not now:
                    return None
                chain.append((now, step or " ")); now = []
        elif tag:
            if tag != "*":
                now.append(("t", tag.lower())); weight[2] += 1
            else:
                now.append(("*", ""))
        elif cls:
            now.append(("c", re.sub(r"\\(.)", r"\1", cls))); weight[1] += 1
        elif ident:
            now.append(("i", ident)); weight[0] += 1
        elif attr:
            now.append(("a", (attr.lower(), how, val))); weight[1] += 1
        else:
            pseudo = pseudo.lower()
            if pseudo in ("before", "after", "hover"):
                if about:
                    return None
                about = pseudo
                weight[1 if pseudo == "hover" else 2] += 1
                now.append(("*", ""))
            elif pseudo in ("not", "is", "where", "matches"):
                inside = [compile_one(x) for x in re.split(r",(?![^(]*\))", inner or "")]
                if pseudo == "not":  # what is about a state does not hold in a still page
                    inside = [x for x in inside if x and not x[2]]
                else:
                    inside = [x for x in inside if x and not x[2]]
                    if not inside:
                        return None
                now.append((pseudo if pseudo == "not" else "is", [x[0] for x in inside]))
                if pseudo != "where" and inside:
                    add(max(x[1] for x in inside))
            elif pseudo == "has":
                inside = []
                for x in halves(inner or ""):
                    lead = x[0] if x[0] in ">+~" else " "
                    c = compile_one(x.lstrip(">+~ "))
                    if c and not c[2]:
                        inside.append((lead, c))
                if not inside:
                    return None
                now.append(("has", [(lead, c[0]) for lead, c in inside]))
                add(max(c[1] for _, c in inside))
            elif pseudo in PLACES:
                now.append(("n", PLACES[pseudo])); weight[1] += 1
            elif pseudo in ("only-child", "only-of-type"):
                kind = 0 if pseudo == "only-child" else 2
                now += [("n", (0, 1, kind)), ("n", (0, 1, kind + 1))]; weight[1] += 1
            elif pseudo.startswith("nth-"):
                ab = steps(inner or "")
                if not ab:
                    return None
                now.append(("n", (*ab, ("last" in pseudo) + 2 * ("type" in pseudo)))); weight[1] += 1
            elif pseudo == "root":
                now.append(("t", "html")); weight[1] += 1
            elif pseudo in ("link", "any-link"):
                now.append(("t", "a")); weight[1] += 1
            elif pseudo == "empty":
                now.append(("e", "")); weight[1] += 1
            else:
                return None
    if not now:
        return None
    chain.append((now, ""))
    out = [(chain[-1][0], "")]
    out += [(parts, how) for parts, how in reversed(chain[:-1])]
    return out, tuple(weight), about


def place_of(node, kind):
    """The number of an element among its siblings; 1: from the end, 2: of its tag, 3: both."""
    if kind not in node.nth:
        row = [k for k in (node.up.kids if node.up else [node]) if not isinstance(k, str) and (kind < 2 or k.tag == node.tag)]
        node.nth[kind] = (row[::-1] if kind % 2 else row).index(node) + 1
    return node.nth[kind]


def fits(node, parts):
    for kind, v in parts:
        if kind == "*" and node.tag == "root" or kind == "t" and node.tag != v or kind == "c" and v not in node.classes or kind == "i" and node.at.get("id") != v:
            return False
        if kind == "a":
            name, how, val = v
            have = node.at.get(name)
            if have is None or how == "=" and have != val or how == "*=" and val not in have \
                    or how == "^=" and not have.startswith(val) or how == "$=" and not have.endswith(val) \
                    or how == "~=" and val not in have.split() or how == "|=" and have != val and not have.startswith(val + "-"):
                return False
        elif kind == "n":
            a, b, which = v
            left = place_of(node, which) - b
            if left != 0 if a == 0 else left % a or left // a < 0:
                return False
        elif kind == "has" and not any(within(node, lead, c) for lead, c in v):
            return False
        elif kind == "e" and node.kids:
            return False
        elif kind == "not" and any(matches(node, c) for c in v) or kind == "is" and not any(matches(node, c) for c in v):
            return False
    return True


def within(node, lead, chain):
    """Whether something inside the element, or behind it, fits."""
    if lead == " ":
        row = (x for x in node.walk() if x is not node)
    elif lead == ">":
        row = (x for x in node.kids if not isinstance(x, str))
    else:
        kids = [k for k in node.up.kids if not isinstance(k, str)] if node.up else [node]
        row = kids[kids.index(node) + 1:][:1 if lead == "+" else None]
    return any(matches(x, chain) for x in row)


def before(node):
    """The element that stands right before this one."""
    row = [k for k in node.up.kids if not isinstance(k, str)] if node.up else [node]
    at = row.index(node)
    return row[at - 1] if at else None


def matches(node, chain, at=0):
    """Whether the element fits the parts from place `at` on, going outwards."""
    if not fits(node, chain[at][0]):
        return False
    if at + 1 == len(chain):
        return True
    how = chain[at + 1][1]
    if how in ">+":
        n = node.up if how == ">" else before(node)
        return bool(n) and matches(n, chain, at + 1)
    n = node.up if how == " " else before(node)
    while n:
        if matches(n, chain, at + 1):
            return True
        n = n.up if how == " " else before(n)
    return False


INHERIT = {"color", "font-size", "font-weight", "font-family", "line-height", "letter-spacing", "text-align", "text-transform"}


def split_decl(body):
    for d in re.split(r";(?![^(]*\))", body):
        k, colon, v = d.partition(":")
        if colon:
            yield (k.strip() if k.strip().startswith("--") else k.strip().lower()), v.strip()


class Sheet:
    def __init__(self, css):
        self.list, self.index = [], {}
        for order, (media, sel, body) in enumerate(rules(css)):
            told = dict(split_decl(body))
            for one in halves(sel):
                c = compile_one(one)
                if c:
                    r = (media, c[0], c[1], order, told)
                    self.list.append(r)
                    parts = c[0][0][0]
                    key = next((p for p in parts if p[0] in "ci" and p[0] != ""), None) or next((p for p in parts if p[0] == "t"), ("*", ""))
                    self.index.setdefault(c[2], {}).setdefault(key, []).append(r)

    def own(self, node, size, about=""):
        """What the style sheet says about this element itself, the strongest last."""
        if (size, about) in node.own:
            return node.own[size, about]
        index = self.index.get(about, {})
        keys = [("t", node.tag), ("*", ""), ("i", node.at.get("id", ""))] + [("c", c) for c in node.classes]
        found = [r for k in keys for r in index.get(k, ()) if all(holds(m, size) for m in r[0]) and matches(node, r[1])]
        plain, strong = {}, {}
        for r in sorted(found, key=lambda r: (r[2], r[3])):
            for k, v in r[4].items():
                where = strong if "!important" in v else plain
                where.pop(k, None)
                where[k] = v.replace("!important", "").strip()
        if not about:
            for k, v in split_decl(node.at.get("style", "")):
                plain.pop(k, None)
                plain[k] = v.replace("!important", "").strip()
        for k, v in strong.items():
            plain.pop(k, None)
            plain[k] = v
        node.own[size, about] = plain
        return plain

    def of(self, node, size):
        if size in node.css:
            return node.css[size]
        up = self.of(node.up, size) if node.up else {}
        have = {k: v for k, v in up.items() if k in INHERIT or k.startswith("--")}
        own = self.own(node, size)
        have.update({k: v for k, v in own.items() if k.startswith("--")})
        base = px(up.get("font-size", "16px"), 16, size) or 16
        for k, v in own.items():
            if k.startswith("--"):
                continue
            v = fill(v, have)
            if v in ("inherit", "unset", "initial", "revert") or "var(" in v:
                continue
            if k == "font-size":
                v = f"{px(v, base, size) or base:g}px"
            have[k] = v
            if k == "font":
                m = re.search(r"([\d.]+(?:px|rem|em))(?:\s*/\s*([\d.]+\w*))?\s+(.+)$", v)
                if m:
                    have["font-size"] = f"{px(m[1], base, size):g}px"
                    have["line-height"] = m[2] or "normal"
                    have["font-family"] = m[3]
                    w = re.match(r"(\d{3}|bold)", v)
                    have["font-weight"] = w[1] if w else "400"
        node.css[size] = have
        return have


def fill(v, have, deep=0):
    if "var(" not in v or deep > 8:
        return v
    def one(m):
        told = fill(have.get(m[1], "var(?)"), have, deep + 1)
        # One that leads nowhere counts as not set, and what stands behind the comma holds.
        return told if "var(" not in told and told != "initial" else (m[2] or "").strip() if m[2] is not None else "var(?)"
    return fill(re.sub(r"var\(\s*(--[\w-]+)\s*(?:,((?:[^()]|\([^()]*\))*))?\)", one, v), have, deep + 1)


def px(v, base, size):
    v = v.strip()
    m = re.fullmatch(r"(-?[\d.]+)(px|rem|em|%|vw|vh)?", v)
    if m:
        n = float(m[1])
        return n * {"px": 1, None: 1, "rem": 16, "em": base, "%": base / 100, "vw": size[0] / 100, "vh": size[1] / 100}[m[2]]
    m = re.fullmatch(r"(clamp|min|max|calc)\((.*)\)", v)
    if m:
        try:
            line = re.sub(r"(-?[\d.]+)(px|rem|em|%|vw|vh)", lambda x: str(px(x[0], base, size)), m[2])
            if not re.fullmatch(r"[\d\s.,+*/()-]+", line) or len(line) > 200 or re.search(r"\*\s*\*|/\s*/", line):
                return None
            parts = [eval(p, {"__builtins__": {}}) for p in line.split(",")]  # digits and signs only
            return {"clamp": lambda: max(parts[0], min(parts[1], parts[2])), "min": lambda: min(parts),
                    "max": lambda: max(parts), "calc": lambda: parts[0]}[m[1]]()
        except Exception:
            return None
    return None
