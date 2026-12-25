"""What the mock coding agent answers, chosen by words in the newest request."""

FOLLOW_UPS = ("Tool results:", "Check of", "Your reply was cut off", "The user took back", "Your last message had", "Result of the command")

PAGE = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>Cafe</title>
<link rel="stylesheet" href="css/style.css">
</head>
<body>
<h1 id="t">Mock Cafe</h1>
<button id="add">Add</button> <output id="n">0</output>
<a href="about.html">About</a>
<script src="js/app.js"></script>
</body>
</html>"""
STYLE = "body { font-family: sans-serif; margin: 40px; }\nh1 { color: teal; }"
SCRIPT = """const out = document.getElementById('n');
let n = Number(localStorage.getItem('n') || 0);
out.textContent = n;
document.getElementById('add').onclick = () => { n += 1; localStorage.setItem('n', n); out.textContent = n; };
console.log('ready');"""
ABOUT = "<!doctype html><title>About</title><h1>About us</h1><a href='index.html'>Back</a>"


def write(path, body):
    return '<aureo:write path="%s">\n%s\n</aureo:write>\n' % (path, body)


def edit(path, old, new):
    return '<aureo:edit path="%s">\n<<<<<<< SEARCH\n%s\n=======\n%s\n>>>>>>> REPLACE\n</aureo:edit>\n' % (path, old, new)


def plan(*marks):
    names = ["Look around", "Write the page", "Style it"]
    return "<aureo:plan>\n" + "".join("- [%s] %s\n" % m for m in zip(marks, names)) + "</aureo:plan>\n"


def together(files, check, about="Write the site"):
    """Several files in one command, as here-documents, with a check at the end."""
    text = "".join("cat > %s <<'AUREO'\n%s\nAUREO\n" % f for f in files)
    return '<aureo:run about="%s">\n%s%s\n</aureo:run>\n' % (about, text, check)


KIT = """<!doctype html>
<html lang="en" data-look="hearth">
<head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Saffron, an oven kitchen</title><meta name="description" content="Slow bread and small plates.">
<link rel="stylesheet" href="kit.css"><link rel="stylesheet" href="site.css"><script src="kit.js" defer></script>
</head>
<body>
<header class="site-head"><div class="wrap"><a class="brand" href="#top"><i data-icon="wheat"></i>Saffron</a>
<nav class="site-nav" id="nav"><a href="#menu">Menu</a><a href="#book">Visit</a></nav>
</div></header>
<main id="top"><section class="hero"><div class="wrap split"><div class="stack">
<h1>Bread that takes its time</h1><p class="lead">Eighteen hours of rest, forty minutes of fire.</p>
<div class="row"><a class="btn" href="#book">Book a table</a><a class="btn quiet" href="#menu">See the menu</a></div></div>
<div class="pic tall"><img src="photos/sourdough-bread-oven.jpg" alt="Loaf in an oven"></div></div></section>
<section class="section" id="menu"><div class="wrap"><h2>From the oven</h2><div class="grid" id="list"></div></div></section>
<section class="section" id="book"><div class="wrap"><h2>Come by</h2><p>Tuesday to Sunday, 8 to 18.</p></div></section></main>
<footer class="site-foot"><div class="wrap"><p>Saffron, 12 Mill Lane</p></div></footer>
<script src="js/data.js" defer></script><script src="js/app.js" defer></script>
</body>
</html>"""
SITE = "#list { gap: 16px; }"
DATA = """const plates = [
  { name: 'Seeded rye', price: 6 },
  { name: 'Saffron bun', price: 4 },
  { name: 'Onion tart', price: 9 },
];"""
APP = """const list = document.querySelector('#list');
list.innerHTML = plates.map((p) => `<article class="card"><h3>${p.name}</h3><p>${p.price} euro</p></article>`).join('';"""

# One of everything a chat can draw, to look at sizes.
MEDIA = """## Every kind of picture

```flow
direction: down
api = Your API | Producer | teal
queue = Queue | Holds messages | purple
worker = Worker | Does the job | amber
store = Store | Keeps results | blue
dead = Dead letters | Failed | red
api -> queue -> worker -> store
queue --> dead: failed
```

A drawing that is far too tall for a phone:

```svg
<svg viewBox="0 0 340 700"><g class="teal"><rect x="20" y="20" width="300" height="300" rx="12"/></g><g class="purple"><rect x="20" y="360" width="300" height="300" rx="12"/></g><text x="170" y="180" text-anchor="middle">Top</text></svg>
```

```chart
{"type":"bar","data":{"labels":["Mon","Tue","Wed","Thu"],"datasets":[{"label":"Visits","data":[12,19,7,15]},{"label":"Sales","data":[3,5,2,6]}]}}
```

```widget
<div class="card"><p>Tap to count</p><button onclick="this.textContent=(+this.textContent||0)+1">0</button><div style="height:100vh"></div></div>
```

```html
<!doctype html><html><head><title>Page</title><style>body{height:1600px;background:linear-gradient(teal,navy);color:#fff;font:24px sans-serif;padding:24px}</style></head><body>A whole page</body></html>
```
"""

SCRIPTS = {
    "media": [MEDIA],
    # A whole site in one command, with a slip the check finds by its line.
    "bakery": [
        "I write the bakery's site in one go.\n" + plan("~", " ", " ") + together([("index.html", KIT), ("site.css", SITE), ("js/data.js", DATA), ("js/app.js", APP)], "node --check js/app.js"),
        "The check names the line. I close the bracket.\n" + edit("js/app.js", ".join('';", ".join('');"),
        plan("x", "x", "x") + "The bakery's site is ready: open **index.html**.",
    ],
    "site": [
        "I will look at the folder first.\n" + plan("~", " ", " ") + '<aureo:list path=""/>\n<aureo:find pattern="*.html"/>\n',
        "Now the page.\n" + plan("x", "~", " ") + write("index.html", PAGE) + write("js/app.js", SCRIPT),
        "And its look.\n" + plan("x", "x", "~") + write("css/style.css", STYLE) + write("about.html", ABOUT),
        plan("x", "x", "x") + "The page is ready: **index.html** with a counter that is remembered.",
    ],
    "blue": ['<aureo:read path="css/style.css"/>', "Changing the colour.\n" + edit("css/style.css", "h1 { color: teal; }", "h1 { color: blue; }"), "The heading is blue now."],
    "miss": ["Trying.\n" + edit("css/style.css", "h1 { colour: red }", "x"), edit("css/style.css", "body {", "body { background: #fafafa;"), "Done."],
    # Faults the app finds by trying the page: on opening, and on pressing a button.
    "broken": [write("broken.html", "<h1>Hi</h1><button onclick='gone()'>Go</button><script>\nnope.go();\n</script>"), "Finished broken.html.", edit("broken.html", "nope.go();", "function gone() { document.title = 'ok'; }"), "Fixed both."],
    "stubborn": [write("bad.html", "<h1>Hi</h1><script>\nnope.go();\n</script>"), "Finished.", edit("bad.html", "nope.go();", "nope.stay();"), "Done.", edit("bad.html", "nope.stay();", "nope.leave();"), "Done now."],
    "runslow": ["This takes a while.\n<aureo:run>\nping -n 30 127.0.0.1\n</aureo:run>", "It ended."],
    "runit": ["I will run it.\n<aureo:run>\necho hello from here&& ver\n</aureo:run>", "<aureo:run>\necho it broke 1>&2 && exit 2\n</aureo:run>", "One worked, one failed."],
    # Every kind of step once: looking, writing, a failing check, reading only its lines, the fix.
    "tour": [
        "I will build a small calculator module with a test. First a look at what is there.\n" + plan("~", " ", " ") + '<aureo:list path=""/>\n<aureo:find pattern="*.js"/>\n<aureo:search query="subtract"/>\n',
        "The folder is free, so I write the module and its test.\n" + plan("x", "~", " ") + write("src/calc.js", "exports.add = (a, b) => a - b;\nexports.mul = (a, b) => a * b;") + write("test.js", "const c = require('./src/calc.js');\nif (c.add(2, 3) !== 5) { console.error('add(2, 3) gave ' + c.add(2, 3)); process.exit(1); }\nconsole.log('all good');"),
        '<aureo:run about="Run the test">\nnode test.js && echo finished\n</aureo:run>',
        "The sum is wrong. I look only at that line.\n" + '<aureo:search query="exports.add" path="src"/>\n<aureo:read path="src/calc.js" lines="1-2"/>\n',
        edit("src/calc.js", "exports.add = (a, b) => a - b;", "exports.add = (a, b) => a + b;") + '<aureo:run about="Run the test again">\nnode test.js\n</aureo:run>',
        plan("x", "x", "x") + "The module adds and multiplies, and its **test passes**. Run `node test.js` to see it.",
    ],
    "slowcmd": ["<aureo:run>\nping -n 40 127.0.0.1\n</aureo:run>", "Ran it."],
    # A server of the project, left running and opened in the preview.
    "serve": [write("index.html", "<h1>Served</h1>"), '<aureo:run background="true">\npython -m http.server 8123 --bind 127.0.0.1\n</aureo:run>', "It is running at http://localhost:8123."],
    "longout": ["<aureo:run>\nfor /L %i in (1,1,60) do @echo line %i\n</aureo:run>", "Printed it."],
    "lost": [write("lost.html", "<h1>Lost</h1><script src='lost.js'></script>"), "Finished.", write("lost.js", "console.log('found')"), "Now it is complete."],
    "remove": ['<aureo:delete path="about.html"/>\n<aureo:move path="js/app.js" to="js/main.js"/>', "Removed and moved."],
    "repeat": ['<aureo:list path=""/>'] * 9,
    "outside": [write("../evil.txt", "x") + write("/etc/evil", "x"), "Could not."],
    # A model that falls back to the tool format it was trained on.
    "garble": ['<tool_call>\n<function=aureo:read path="a', "<tool_call>\n<function=write>\n<parameter=path>\nother.txt\n</parameter>\n<parameter=content>\nfrom another format\n</parameter>\n</function>\n</tool_call>", "Written the other way."],
    "words": ["Plain **answer** with no files."],
    "wait": ["Thinking slowly about it. " * 30, "ok"],
    "steps": ['<aureo:search query="%d"/>' % i for i in range(80)],
}


def reply(messages):
    """The text, the pause between pieces, and how it ends."""
    system = " ".join(m["content"] for m in messages if m["role"] == "system")
    if "condensing a coding session" in system:
        return "Goal: a cafe page. Done: index.html.", 0.01, "stop"
    turns = [m for m in messages if m["role"] != "system"]
    for m in turns:  # what the app says about undoing stands before the next request
        head, _, tail = m["content"].rpartition("\n\n")
        if head.startswith("The user took back"):
            m["content"] = tail
    at = max((i for i, m in enumerate(turns)
              if m["role"] == "user" and not m["content"].startswith(FOLLOW_UPS)), default=0)
    ask = turns[at]["content"].lower()
    step = sum(m["role"] == "assistant" for m in turns[at:])
    if "PLAN MODE is on" in system:
        if step == 0:
            return '<aureo:list path=""/>\n' + write("sneaky.txt", "no"), 0.005, "stop"
        return plan(" ", " ", " ") + "I would build it in three steps.", 0.005, "stop"
    if "cut" in ask:
        if step == 0:
            return '<aureo:write path="long.txt">\nline 1\nline 2\nline 3\nli', 0.01, "cut"
        if step == 1:
            return '<aureo:append path="long.txt">\nline 4\nline 5\n</aureo:append>', 0.01, "length"
        return "The long file is whole.", 0.01, "stop"
    for word, script in SCRIPTS.items():
        if word in ask:
            slow = 0.12 if word == "wait" else 0.012
            return script[min(step, len(script) - 1)], slow, "stop"
    return SCRIPTS["words"][0], 0.01, "stop"
