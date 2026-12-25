# Word documents
For .docx: proposals, reports, contracts, minutes, manuals, letters, essays. The app's own module `aureoword` (on top of python-docx) makes what a careful office makes: real styles, numbered headings, a table of contents with page numbers, running heads, captions that count, tables, boxes, sources, and charts that stay editable in Word. The words are your work, and they decide: write the whole document, not a frame with a few bullets.
Needs `aureo add office` on the phone; elsewhere `pip install python-docx python-pptx pillow`. Everything the module knows stands here, there is nothing to look up.

```python
from aureoword import Doc
d = Doc("offer/offer.docx", title="One calendar for nine clinics", subtitle="Proposal for online booking and reminders",
        by="Fernbrook Studio", date="12 May 2026", kicker="Prepared for Larkfield Dental Group",
        look="modern", accent="0F6B6B", cover="waves", toc=True, numbers=True)

d.h1("Summary")
d.lead("Larkfield loses 11,700 appointments a year to visits nobody attends. We propose one booking system for all nine clinics, live in five months, for £148,600.")
d.numbers_row([("£405k", "income lost each year"), ("38%", "of morning calls go unanswered"), ("5 months", "until the last clinic is live")])
d.write("""
Patients will book, move and cancel their visits on the web or by phone, day and night. Reminders go out **two days** and three hours before each visit. [@1]

## What changes for the front desk

One calendar replaces nine. As [#missed] shows, the need is very uneven.

- A list each morning of the visits most at risk.
- Rules kept in one place.
    - Changed by the clinic managers themselves.

1. First step
2. Second step
""")
d.chart("bar", """Clinic, Missed visits
Stonebridge, 13.1
Millgate, 11.8
Wellfield, 5.1""", "Two clinics miss more than one visit in ten", "Larkfield booking data 2025", unit="%", height=60, id="missed")
d.table([["Item", "Stage 1", "Stage 2", "Total"], ["Design", "£14,800", "£4,200", "£19,000"], ["Engineering", "£3,900", "£38,400", "£42,300"],
         ["Total", "£18,700", "£42,600", "£61,300"]], "Price by stage", "Note: without VAT", total=True, id="costs")
d.box("What we ask you to decide", ["Approve the pilot by 29 May.", "Name one clinic manager."], "key")
d.quote("I need half of these calls never to happen.", "Front desk lead, March 2026")
d.sources(["Example Health Board. Missed appointments. 2025. https://example.org/missed"])
d.save()
```

## All it can do
- `Doc(path, title, subtitle, by, date, kicker, look, accent, cover, toc, numbers, header, footer, paper, chapters, language)`. look: modern (business), elegant (serif headings: reports, essays, culture), classic (serif: contracts, law, science). cover: waves, arcs, bars, rings, dots, grid, or a picture file for the whole page; leave it out for anything under about five pages, then the title stands on top of page one. toc=True shows two levels, toc=3 three. numbers=True numbers the headings. chapters=True begins each h1 on a new page. paper "A4" or "Letter". language like "en-US", "de-DE".
- `d.h1 d.h2 d.h3 d.text d.lead`, `d.bullets([...])`, `d.steps([...])` (1. 2. 3.), `d.checks([...])`; a list inside a list goes one step further in.
- `d.write(markdown)` for long text: # ## ### headings, paragraphs, lists, | tables |, > quotes. Use it for most of the words.
- In every text: **bold**, *italic*, `code`, [words](https://…), [@1] for source 1, [#id] for the figure or table with that id.
- `d.table(rows or CSV text, caption, source, total, widths, id)`: the first row is the head; columns of numbers stand on the right; total=True makes the last row the sum; widths like [30, 10, 60]; CSV may use ; or | when the text has commas.
- `d.chart(kind, csv, caption, source, unit, height, id)`: column, bar (lying), stack, stackbar, line, area, donut. Height in mm, 55 to 90. unit "%", "€", "£k", "GWh".
- `d.picture(file, caption, source, width)`, width 0.5 is half. `d.box(title, text or list, kind)`: note, tip, warn, key. `d.facts([("Client", "Larkfield"), …])`. `d.numbers_row([...])` two to four. `d.quote(text, who)`. `d.sign([("For the client", ""), …])`. `d.sources([...])`. `d.page()`: what follows begins on a new page.
- A source line that is only a remark begins with "Note:". For anything else `d.doc` is the document of python-docx.

## The content
- **Proposal**: summary with price and date, the situation of the client in their own numbers, what you do, what is not included, steps with dates, people, risks, price table, return, why you, next steps, signature. 6 to 15 pages.
- **Report**: summary with the answer, how it was found out, one chapter for each finding, what to do, sources. First the skill research. 8 to 30 pages.
- **Contract**: parties, subject, duties, price, term, liability, end, signature. Numbered headings, one rule in each sentence. Say that a lawyer should read it.
- **Minutes**: decisions and tasks (who, until when) as a table on top, then the points. One or two pages.
- **Manual**: what you need, the steps in order with pictures, what to do when it fails.
- **Letter**: look="classic", no cover, no toc; sender and address as text.
- Headings say the message. Paragraphs of three to six full sentences explain why and how; bullets only for real lists. Every figure and table is mentioned in the text and has a caption that says what it shows.
- Add up every total and every share with code before it goes into the text; the same number is the same in summary, table and chart.
- No invented facts. What is missing stands in [Square brackets] and is named in your answer.

## Check it by looking
`save` prints pages, words, open brackets and lines with FIX: repair these first. Of a report it also says "Not good enough to hand over yet" with the thin chapters and the missing figures or sources: research more, write them out and save again until that is gone. Then look at every page:
<aureo:look path="offer/offer.docx" pages="1-6"/>
<aureo:look path="offer/offer.docx" pages="7-12"/>
Repair what a strict art director would mark: a heading alone at the foot of a page, a large empty space because a figure did not fit (make it lower, or move a paragraph before it), a last page with three lines, a table with one word on each line (give widths), text cut off, signatures cut from their section (d.page() before it), two pages in a row with nothing but text. Then read the summary once more: does it say what the document found?
When it says that the page numbers of the contents are missing: `aureo add viewer`, then run the script again; without it Word fills them in when the file is opened.
Editing a file somebody gave you: open it with python-docx, keep its styles and change only what was asked; do not make it again with aureoword.
Hand over the .docx, and a PDF beside it when it will be sent to others (`soffice --headless --convert-to pdf`).
