"""Makes the classes of the app's modules easy to call: a word that means the same as the right
one is understood, and one that nothing is known about is left out with a note, so that a script
of many slides or chapters does not stop at a small slip."""
import functools
import html
import inspect
import re
import sys

SAME = [
    ("picture", "image", "img", "photo", "pic", "path", "file", "src"),
    ("text", "body", "description", "desc", "content", "message", "paragraph"),
    ("notes", "note", "speaker_notes", "speaker"),
    ("kicker", "eyebrow", "label", "tag", "overline", "category", "section"),
    ("subtitle", "sub", "lead", "tagline", "sub_title"),
    ("items", "points", "bullets", "rows", "entries", "steps", "events", "cards", "list", "data", "columns"),
    ("title", "heading", "headline", "name"),
    ("footer", "footnote", "bottom"),
    ("by", "author", "authors"),
    ("source", "sources", "credit", "credits"),
    ("caption", "legend", "under"),
    ("side", "align", "position", "where"),
    ("accent", "color", "colour", "primary"),
    ("look", "theme", "style", "template"),
]


# Signs that Office files cannot hold; one of them makes the whole file unreadable.
BROKEN = re.compile("[\x00-\x08\x0b\x0c\x0e-\x1f\ufffe\uffff\ud800-\udfff]")


SIGN = re.compile(r"&(?:#\d{2,6}|#x[0-9a-fA-F]{2,5}|[mn]dash|nbsp|amp|lt|gt|quot|apos|hellip|[lr][sd]quo|bull|middot|times|euro|pound|copy|reg|trade|deg|rarr);")


def _clean(value):
    if isinstance(value, str):
        # Signs written the way of web pages would stand in the file as they are.
        value = SIGN.sub(lambda m: html.unescape(m[0]), value)
        return BROKEN.sub("", value)
    if type(value) in (list, tuple):
        return type(value)(_clean(v) for v in value)
    if type(value) is dict:
        return {_clean(k): _clean(v) for k, v in value.items()}
    return value


def _right(word, takes, given):
    for group in SAME:
        if word in group:
            return next((w for w in group if w in takes and w not in given), None)
    return None


def _call(name, do):
    takes = inspect.signature(do).parameters
    if any(p.kind is p.VAR_KEYWORD for p in takes.values()):
        return do
    can = [w for w in takes if w != "self"]

    @functools.wraps(do)
    def call(self, *given, **named):
        given, named = _clean(given), _clean(named)
        for word in [w for w in named if w not in takes]:
            value = named.pop(word)
            placed = can[:len(given)]
            right = _right(word, can, [*named, *placed])
            if right:
                named[right] = value
            else:
                print(f"note: {name}() does not know {word}=, left out. It takes: {', '.join(can)}", file=sys.stderr)
        try:
            inspect.signature(do).bind(self, *given, **named)
        except TypeError as e:
            raise TypeError(f"{name}(): {e}. It takes: {name}{inspect.signature(do)}".replace("(self, ", "(")) from None
        return do(self, *given, **named)
    return call


def easy(cls):
    """For a class: all of its public calls, and the making of it."""
    for name, do in list(vars(cls).items()):
        if inspect.isfunction(do) and (name == "__init__" or not name.startswith("_")):
            setattr(cls, name, _call(cls.__name__ if name == "__init__" else name, do))
    return cls


def thin(chapters, shown, sources, pages, invented=False):
    """What makes a report look cheap although nothing in it is broken. `chapters`: (title, words) of each."""
    out, count = [], len(chapters)
    if count < 3:
        return out
    poor = [f"{title[:40]} ({words} words)" for title, words in chapters if words < 160 and not re.match(r"(summary|sources|references|contents|appendix|zusammenfassung)", title, re.I)]
    if poor:
        out.append("chapters with little in them: " + "; ".join(poor[:8]) + ". Write whole paragraphs that say why and how, with figures, a named example and what speaks against it")
    want = max(2, min(8, (pages or count) // 3))
    if shown < want:
        out.append(f"{shown or 'no'} {'figure or table' if shown == 1 else 'figures and tables'} in {count} chapters, it needs at least {want}: draw the numbers of the text as charts, and set comparisons as a table")
    if not sources and not invented:
        out.append("no sources: name where each figure comes from, or say plainly that the figures are examples")
    return out
