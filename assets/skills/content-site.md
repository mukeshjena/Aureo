# Blog, magazine or documentation
Reading is the product. Everything else gets out of the way, but a good publication is recognised from one page torn out of it. Decide its character first: what is it about, who writes, how often, and what does it look like in print? A science magazine may have margins full of notes and figures, a food journal recipes as cards one can tick off, a newspaper many small headlines in columns, a team's handbook a quiet page with a strong index.

## The text itself
- One reading face with real italics and bold (Source Serif 4, Newsreader, Literata, or a clear sans such as Hanken Grotesk), 18 to 21 px, line height 1.55 to 1.7, 60 to 70 characters a line, black that is not quite black. Headlines in a second face or a much larger size of the same.
- Space above a heading is three times the space below. Paragraphs are divided by space or by an indent, not both. First paragraph a little larger, or a drop cap when the mood is literary.
- Everything an article may need has a style: h2, h3, lists, links with a fine underline, quote, pull quote that leaves the column, picture in column width, wide and full with a caption and maker, table that scrolls on phones, figure or chart, note, code, footnotes that open in place, a divider, a box with facts.
- Dark theme with its own values: softer text, warm or cool grey, pictures slightly dimmed.

## Blog or magazine
**Front**: made by an editor, not by a loop: one large story with a big picture or a very big headline, two of middle size, a column of short ones with no pictures, one theme with three texts, the newest by date. Sizes differ clearly. No grid of equal cards with a pill for the topic.
**Article**: headline, one sentence that makes one want to read, author, date, minutes to read (words / 220), the opening picture, the text, sources, who wrote it, then two or three chosen next stories with a reason. A thin line that shows how far one is, a way to copy the link, and the reader's place remembered.
**Also**: topic pages with an introduction, an archive by year, an author page, about, a letter to subscribe to with a real check and an honest "not connected yet", RSS (`feed.xml`), a 404.
Write whole articles, 700 to 1,500 words, each with a point of view, facts looked up with <aureo:web> and named as sources, a scene or an example at the beginning, and an end that is not a summary. At least three whole ones; do not list stories that cannot be opened.

## Documentation
Three columns on wide screens: chapters (with the current one open), text, "on this page" with the current heading marked by an IntersectionObserver. On phones the chapters open over the page from a bar that names where one is.
- The start page: what it is in two sentences, the shortest way to a first result with commands to copy, then ways in by what people want to do, not by module names.
- Four kinds of page, never mixed: first steps, how to do X, reference, why it works so. One page answers one question.
- Code: coloured, with file name or language, copy button that says "Copied", the changed lines marked, tabs for systems or languages that stay chosen on all pages, and the output beneath. Try every command and example before writing it down.
- Reference as tables or definition lists: name, kind, default, what it does, an example, since when.
- Errors people meet, with the exact message as the heading. Notes and warnings are rare. Anchors on each heading; previous and next; date of the last change.

## Search
On the page itself, without a server: an array of title, address, headings and text; score a hit in the title above one in a heading above one in the text; every word must occur; ignore accents (`normalize('NFD').replace(/\p{M}/gu,'')`). Opens with `/` or Ctrl K, results while typing with the found words marked, arrow keys and Enter, last searches, and a clear "nothing for X" with ways on.

## Structure
More than three texts live as data (one file per text, or Markdown turned into pages by a small script), with ONE template, so that nobody copies a page to add one. Prefer finished HTML pages made by a build script over pages drawn in the browser: they load at once and are found by search engines. Each has title, description, canonical, og: tags, and JSON-LD of type Article. A README says how to add a text.

Look at the front, one article and the search, wide and on the phone (`<aureo:look path="article.html"/>`). Read a whole article on the phone picture: would you go on after the first screen? Is the width right, do headings belong to what follows, does a picture break the flow? Improve, then look again. For the way of working see skill:web-design.
