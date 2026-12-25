# Slides
A deck that looks as if a studio made it and an expert wrote it. Work in this order: facts, story, pictures, slides, look, improve. Never hand over a deck that you have not seen.

## 1. Facts first
Read skill:research when the subject needs knowledge. Search the web, open the pages, and write down 10 to 20 facts with their figure, year and source. Good slides live from exact figures ("16,359 buses", not "many buses"), a surprising comparison, a real example with a name, and what speaks against the idea. Never invent a figure or a source. For an invented company or a template, say on the cover that the figures are examples.

## 2. The story
- Write the one sentence the audience should remember, then a list of titles. Each title is a full statement: "Each electric kilometre emits half as much", not "Emissions". Read alone, the titles must tell the whole story.
- Without a number from the person: 10 to 16 slides. A lesson or a report may need 20, a short pitch 10 to 12.
- A good order: cover, why it matters (figures), the turning point (picture or statement), the evidence (charts, comparison), how it works (steps, own drawing), what can go wrong, the plan (roadmap, table), what to decide now, sources.
- One idea on each slide, and depth in its details: every card has a sentence that says something, every chart a line on what it means. Speaker notes on every slide, two to five sentences: what to say, the source, an answer to the likely question.

## 3. The look
Choose for the subject and the audience, not always the same one. accent="#1f6f54" changes the main colour.
| look | character | for |
|---|---|---|
| studio | geometric, calm, green and warm | business, products, reports |
| editorial | serif, paper, fine rules | councils, studies, essays, history |
| bold | heavy type, blocks of red, blue, yellow | pitches, campaigns, start-ups |
| tech | dark, precise, one bright colour | software, science, data, space |
| organic | warm, round, hills and leaves | nature, food, health, travel |
| swiss | white, black, one strong red | design, architecture, strategy |
| playful | round, colourful shapes | children, schools, events |
| luxe | black, gold, fine serif | hotels, fashion, weddings, awards |

## 4. Pictures
Four to eight real photos lift a deck more than anything else. photo("electric bus", "photos/bus.jpg") finds free ones, saves one, and puts a numbered sheet of all choices beside it (photos/choices-electric-bus.png). **Look at that sheet** with <aureo:look path="photos/choices-electric-bus.png"/>, then take the best with pick=7. Search one or two plain words for a thing that can be seen ("bus depot", "solar roof"), not an idea ("sustainability"). When nothing comes, wait a minute or use other words.
- For cover, section and photo in the looks tech and luxe, and for photo in every look, the words stand at the left: choose a picture whose left half is calm. In the other looks the cover shows a tall part of the picture: its subject must fit there.
- picture=("photos/bus.jpg", "right") keeps the right side when it is cut; also left, top, bottom.
- Refuse pictures with writing, a date stamped into them, logos, inserts or blur. Each picture appears once. Without a picture the look draws its own art, which is good for covers and sections too.
- The person's own pictures come first.

## 5. Build it
The app supplies the module aureodeck (it needs python-pptx). It knows the looks, sizes, places, real charts and tables. All of it stands here, there is nothing to look up. A complete start, with the photos:
```python
from aureodeck import Deck, photo
photo("electric bus", "photos/bus.jpg", pick=3)
photo("electric bus", "photos/inside.jpg", pick=2)
photo("bus depot electric", "photos/depot.jpg")
d = Deck("buses.pptx", look="editorial", name="The quiet bus")   # name stands small on every slide
d.cover("The quiet bus", "Why the next forty buses of our city should be electric", picture="photos/bus.jpg",
        kicker="Proposal to the city council", footer="Department of Transport", notes="Welcome. In fifteen minutes ...")
d.kpis("Buses are few, yet they weigh heavily on the air", [("0.5%", "of all vehicles", "In Shenzhen, buses were a tiny share of the traffic."),
        ("20%", "of transport emissions", "They run all day and burn far more than a car.")], source="World Resources Institute, 2018", notes="...")
d.chart("Each electric kilometre emits about half as much CO₂", "bar", ["Diesel bus", "Electric bus"], [129.91, 67.02], unit=" kg",
        highlight="Electric bus", text=["48% less for the same distance", "Measured per 100 km with the coal-heavy power of 2016."],
        source="ITDP, Shenzhen fleet, 2016", notes="...")
d.section("What it costs", "A higher price at the start, lower bills for years.", picture="photos/inside.jpg", notes="...")
d.compare("The bill moves from the pump to the purchase", ("Diesel bus", ["+ Lower price on the first day", "- Fuel every day, at a price nobody controls", "- Noise and soot in every street it serves"]),
        ("Electric bus", ["- Two to four times the price", "+ Night power at the lowest rate, with 250 km for one charge", "+ Quiet and clean where people live"]), notes="...")
d.steps("Four measures made it work in Shenzhen", [("Charge at night", "Five hours give 250 km, nearly a full day of service."),
        ("Share the chargers", "One outlet serves three buses."), ("Lease", "The makers carry the debt."), ("Demand a warranty", "For bus and battery, for their whole life.")], notes="...")
d.split("Other cities have done the learning for us", [("Almost 50,000 sold in 2023", "3% of all bus sales in that year.", "trending-up"),
        ("635,000 on the road", "The world's stock at the end of 2023.", "globe")], picture="photos/depot.jpg", notes="...")
d.roadmap("Forty buses in three years", ["2027", "2028", "2029"], [("Depot", [(1, 1, "Grid and chargers"), (2, 2, "Second hall")]),
        ("Buses", [(1, 1, "10 buses"), (2, 3, "30 more")])], notes="...")
d.closing("Three votes start the quiet bus", [("Grid connection", "Order it now."), ("Ten buses", "Open the tender."), ("Report", "Costs and noise after one year.")], notes="...")
d.sources(["World Resources Institute (2018): How did Shenzhen build the largest electric bus fleet?", "ITDP: Shenzhen bus fleet"])  # adds the photo credits
d.save()
```
Every slide takes notes="…", most take kicker="…" (small words above the title; after a section its name stands there) and those with figures source="…". **strong** words work in all texts.

| slide | call |
|---|---|
| contents | agenda(title, ["…", …]) |
| one sentence | statement(words, text, ground="deep", "accent", "second" or "paper"), picture="…" |
| one figure | number(title, "7 °C", "what it is", ["what it means", "more"]) |
| two to four figures | kpis(title, [("20%", "label", "sentence"), …], text="…") |
| points | points(title, [("heading", "text", "icon"), …]), numbered=True, picture="…" |
| boxes | cards(title, [("heading", "text", "icon or photos/a.jpg"), …]) for two to six |
| a sequence | steps(title, [("heading", "text"), …]) for two to five |
| history | timeline(title, [("2015", "heading", "sentence"), …]) for three to seven |
| plan | roadmap(title, periods, [("lane", [(first, last, "what"), …]), …]) |
| two by two | matrix(title, ("few", "many"), ("low", "high"), four × ("heading", "text")): top left, top right (stands out), bottom left, bottom right |
| two sides | compare(title, ("left", [points]), ("right", [points])); "+ …" gets a tick, "- …" a cross |
| chart | chart(title, kind, labels, values, …): bar, column, line, area, pie, doughnut, stacked, stackedbar; values a list, or {"Plan": […], "Real": […]}; highlight one label or name |
| table | table(title, head, rows, total=True, highlight="column") |
| words of a person | quote(text, who, role="…", picture="…") |
| people | team(title, [("name", "role", "photo or empty", "sentence"), …]) |
| picture over all | photo(title, picture, text, side="left" or "bottom") |
| half picture | split(title, points or "text", picture, side="left" or "right", caption="…") |
| several pictures | gallery(title, [("a.jpg", "words below"), …]) for two to six |
| drawing or screenshot, whole | picture(title, file, text) |

Which chart: comparing things: bar; over time: line or column; shares of a whole: doughnut with at most five parts. One chart says one thing: highlight it, and let the title say it. Icons: activity award banknote battery bell book-open brain briefcase bug building-2 bus calendar camera car chart-bar chart-pie check chef-hat clipboard-list clock cloud code coffee coins compass cpu credit-card database droplet dumbbell factory feather file-text flame flask-conical flower footprints gauge gem gift globe graduation-cap hammer handshake headphones heart-pulse home key landmark laptop layers leaf lightbulb lock mail map-pin megaphone message-circle mic microscope moon mountain music package palette phone piggy-bank plane plug puzzle quote recycle rocket route ruler scale scissors search server shield-check ship shopping-cart smartphone smile snowflake sprout star stethoscope store sun target thermometer ticket timer train-front trees trending-down trending-up triangle-alert trophy truck umbrella user users utensils video volume-2 wallet warehouse waves wheat wifi wind wine wrench zap.
Change the kind of slide each time. No two of the same kind in a row, no third slide of boxes. Words alone fill at most a third of the deck.

## 6. Your own drawing on a slide
The best slide is often one that no layout offers: how a thing is built, a map, a cycle, a phone with a screen. blank(title) gives an empty slide in the look; draw in d.area = (x, y, w, h), in inches on 13.33 × 7.5:
```python
from aureodeck import Row
s = d.blank("Three layers keep the heat inside", notes="...")
x, y, w, h = d.area
for n, (name, what) in enumerate([("Glass", "Lets the light in"), ("Air", "Holds the heat"), ("Stone", "Gives it back at night")]):
    d.box(s, x, y + n * 1.45, 5.4 + n * 0.5, 1.25, d.shades[n], round=0.1)
    d.line(s, x + 5.6 + n * 0.5, y + 0.62 + n * 1.45, 1.7 - n * 0.5, colour=d.rule, thick=1.5)
    d.text(s, [Row(name, 24, d.text_, "head", after=3), Row(what, 17, d.soft)], x + 7.6, y + 0.22 + n * 1.45, 4.2)
```
Tools: text(s, "words" or [Row(words, size, colour, "head" or "body", bold, after)], x, y, w, size=18, align="center"), box(s, x, y, w, h, colour, round=0.1), oval(s, x, y, w, h, colour=…), line(s, x, y, w, h, colour, thick, dash=True, arrow=True), icon(s, "leaf", x, y, 0.8, colour), chip(s, "leaf" or "A", x, y), place(s, "a.jpg", x, y, w, h, "rect", "round" or "oval"), shade(s, x, y, w, h, (0, 0, 0), 0.9, 0) for words on pictures, art(s, x, y, w, h). Colours: d.fill (main), d.ink (main, for words), d.second, d.third, d.text_, d.soft, d.paper, d.card, d.deep, d.rule, d.shades.
Write python-pptx directly when the person sends a template or an existing deck: open it with Presentation("theirs.pptx"), use its layouts, placeholders and theme colours, keep its look, change only what was asked, and check it with python3 -m aureodeck check theirs.pptx (py -m on Windows). d.show is the Presentation of a Deck, for anything the module lacks.

## 7. Look, criticise, improve
save() checks sizes, overlaps and contrast and says what to repair. It also names what looks cheap: slides that are half empty, titles that are only labels, too few photos, row after row of boxes. Repair all of it, with more research where the content is thin, and save again until it says "Checked". Then look at every slide yourself, six at a time: <aureo:look path="buses.pptx" pages="1-6"/>, and so on to the last. Judge like a strict art director:
- Does the cover make one want to see more? Is the picture sharp, fitting and well cut? Can the words over it be read easily?
- Does each slide say its idea within three seconds? Is anything cut off, cramped, lonely in a corner, or half empty without reason?
- Is a word alone on a line, a title over three lines, a label broken? Shorten the words.
- Are three slides in a row alike? Turn one into a photo, a figure or a drawing.
- Are all figures right, with their source? Does the last slide say what should happen?
Name the weaknesses you can point at, improve them under the same file name, save and look again. Keep the look and the ready-made slides: a deck drawn anew by hand is nearly always worse. Hand the deck over when you would show it on a stage. Say in one or two sentences what it tells, and which figures the person should check or fill in.
