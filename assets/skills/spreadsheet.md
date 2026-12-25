# Spreadsheets
A workbook somebody can run a business with: an overview that answers the question on one page, assumptions in one place, a plan or data that is complete, sums that follow by formula, and tests that notice mistakes. The app's own module `aureosheet` (on top of openpyxl; `aureo add office` on the phone) does the look, widths, real tables, names, filters, print setup and all cell references. Everything it knows stands here, there is nothing to look up. Run it in the current folder.

## A full model
```python
import datetime
from aureosheet import Book
MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
b = Book("budget.xlsx", accent="1F4E79", currency="€")
b.dashboard("Overview", "Corner Bakery, budget 2026", "Plan for the year and what was spent until March",
    tiles=[("Income planned", "=Plan[Total income:year]", "money", '=TEXT([Income planned]/12,"#,##0")&" a month on average"'),
           ("Profit planned", "=Plan[Profit:year]", "money", '=TEXT(Plan[Margin:year],"0.0%")&" of income"'),
           ("Lowest cash", "=MIN(Plan[Cash at the end])", "money", '="in "&INDEX(Plan[Period],1,MATCH([Lowest cash],Plan[Cash at the end],0))'),
           ("Checks", "=Checks[All checks]", "text", "the workbook tests itself", "green")],
    points=['="December brings the most income: "&TEXT(Plan[Total income:Dec],"#,##0")&" euros."'],
    charts=[("column", "Plan", None, "Total income", "Income by month"),
            ("line", "Plan", None, ["Cash at the end"], "Cash never falls below zero"),
            ("bar", "Compare", "Kind", ["Planned", "Spent"], "Planned and spent until March")])
b.facts("Assumptions", ["Guests", ("Guests a day", 118, "whole", "counted in autumn 2025"), ("Spend per guest", 7.4, "money", "without VAT"),
    "Costs", ("Cost of goods", 0.29, "percent", "share of income"), ("Rent a month", 2650, "money", "contract"), ("Staff a month", 9400, "money"),
    "Money", ("Cash at the start", 14500, "money", "bank account on 1 January")], title="Change the yellow cells")
b.plan("Plan", MONTHS, [
    "Income",
    ("Days open", [25, 24, 26, 25, 25, 26, 27, 26, 26, 27, 25, 24], "whole"),
    ("Total income", "=Assumptions[Guests a day]*[Days open]*Assumptions[Spend per guest]", "#,##0", "total"),
    "Costs",
    ("Goods", "=[Total income]*Assumptions[Cost of goods]", "#,##0"),
    ("Rent", {"first": "=Assumptions[Rent a month]", "then": '=[Rent:before]*IF([Period]="Jul",1.03,1)'}, "#,##0", None, "sum"),
    ("Staff", "=Assumptions[Staff a month]", "#,##0"),
    ("Total costs", "=SUM([Goods]:[Staff])", "#,##0", "total"),
    ("Profit", "=[Total income]-[Total costs]", "#,##0;[Red]-#,##0", "result"),
    ("Margin", "=[Profit]/[Total income]", "percent"),
    "Cash",
    ("Cash at the beginning", {"first": "=Assumptions[Cash at the start]", "then": "=[Cash at the end:before]"}, "#,##0"),
    ("Cash at the end", "=[Cash at the beginning]+[Profit]", "#,##0;[Red]-#,##0", "result", "last"),
], title="Plan by month")
b.table("Spending", ["Date", "Kind", "Paid to", "Net", "VAT", "Amount"],
    [[datetime.date(2026, 1, 1), "Rent", "House Lindenhof", 2650, 0], [datetime.date(2026, 1, 5), "Goods", "Millstone Flour", 1134.65, 0.07],
     [datetime.date(2026, 1, 31), "Staff", "Payroll", 9400, 0]],                              # all of them, not three
    formulas={"Amount": "=[Net]*(1+[VAT])"}, formats={"Net": "money", "VAT": "percent", "Amount": "money"},
    total=["Net", "Amount"], choices={"Kind": ["Goods", "Rent", "Staff"]})
b.table("Compare", ["Kind", "Planned", "Spent", "Of plan"], [[k, f"=SUM(Plan[{k}:Jan-Mar])", None, None] for k in ("Goods", "Rent", "Staff")],
    formulas={"Spent": "=SUMIFS(Spending[Net],Spending[Kind],[Kind])", "Of plan": "=[Spent]/[Planned]"},
    formats={"Planned": "money", "Spent": "money", "Of plan": "percent"}, total=["Planned", "Spent"], flags={"Of plan": (">1.05", "red"), "Spent": "bar"})
b.checks("Checks", [
    ("Cash moves by the profit only", "=ABS(Assumptions[Cash at the start]+Plan[Profit:year]-Plan[Cash at the end:last])<0.01", "Look at the lines below Cash"),
    ("Every payment has a known kind", "=ABS(SUM(Spending[Net])-SUM(Compare[Spent]))<0.01", "Look for a new kind in Spending")])
b.notes("Read me", "How this workbook works", [("What it is for", "To see before each month whether the bakery earns enough."),
    ("How to use it", ["Change only yellow cells in Assumptions and blue numbers in Plan.", "Enter each payment as a new row in Spending."]),
    ("Where the numbers come from", ["Rent: contract. Guests: counted."])])
b.save()
```

## The parts
- `dashboard(name, title, subtitle, tiles, points, charts)`: tile = (label, value or formula, format, small text or formula, tone); four or eight tiles. Points are sentences, as formulas so that they stay true. Two or four charts.
- `facts(name, [(label, value or formula, format, remark), "Heading", …], title)`: numbers you type become yellow input cells; each gets a name Excel knows, so formulas read `=Price*Tax_rate`.
- `plan(name, periods, lines, title, year="Year")`: line = (label, values, format, style, year). Values: a list, one formula for all, or {"first": …, "then": …}. Style: total, result or None. Year: sum (usual), last (balances), first, average, same (ratios, usual for percent), none. year=None leaves the last column out.
- `table(name, head, rows, formulas, formats, total, choices, flags)`: a real Excel table. Rows leave out the formula columns or have None there. Total also as {"Price": "average"}. Flags: ("<0", "red"), ("Open", "yellow"), "bar" (data bars), "scale" (red to green), or a list of tests.
- `sums(name, table, by, values)`: one row for each kind with its sums. `chart(sheet, kind, table, labels, values, title)`: a chart outside the dashboard. `checks(name, [(what is true, formula, hint)])`: gives the fact [All checks]. `notes(name, title, [(heading, text or list)])`.
- Charts: column, bar (lying), stack, line, area, pie, doughnut. For a plan the labels are None. Round ones only for two to five parts.
- Formats: money, percent, number, whole, date, text, or an Excel pattern such as "#,##0". Dates as datetime.date.
- References: `[Column]` the cell in the same row, `Items[Column]` the whole column, `[Label]` or `Assumptions[Label]` a fact. In a plan `[Line]` the same period, `[Line:before]` the period before, `[Period]` the head; from outside `Plan[Line]` all periods, `Plan[Line:year]`, `Plan[Line:last]`, `Plan[Line:Mar]`, `Plan[Line:Jan-Mar]`.
- For what it cannot do, `b.book` is the workbook of openpyxl, before `b.save()`.

## What good looks like
- **Order**: Overview, Assumptions, Plan, data, comparisons, Checks, Read me. The order of the calls is the order of the sheets. A simple wish (a packing list, a table to print) is one good table with total and choices, without a dashboard.
- **No number typed twice.** Rates, prices, start values are assumptions with a remark where they come from. Everything else is a formula. No bare 0.19 inside a formula.
- **Data is complete.** All rows somebody gave you, none left out. When sample data is wanted, make it lifelike: 60 to 300 rows with different sizes, seasons, weekends and a few odd cases, made with random and a fixed seed, and say that it is sample data. Real figures come from the person or from research with the source in the remark, never invented.
- **Functions every Excel has**: SUMIFS, COUNTIFS, AVERAGEIFS, INDEX with MATCH, XLOOKUP, IF, IFS, MIN, MAX, ROUND, SUMPRODUCT, TEXT, DATE. IFERROR only where a gap is expected, never to hide a mistake. A loan rate without PMT: `=[Loan]*[Rate]/12/(1-(1+[Rate]/12)^(-[Months]))`.
- **Checks** test what must be true: parts add up to the whole, the balance at the end fits the movements, every row has a known kind, no date outside the year, cash not below zero.
- Titles of charts say what they show ("Cash never falls below zero"), as long as it is true for the numbers.

## Check it
1. The app works out every formula of the new file and shows the results and any broken one with the output of your command. Repair broken ones. Take the figures for your answer from there.
2. Compare with your own expectation: is the profit of a small bakery really 13%? A result that surprises you is mostly a wrong unit, a wrong sign or a missing month.
3. Look at every sheet: <aureo:look path="budget.xlsx" pages="1-6"/> Is anything cut off, #### because a column is narrow, a chart without data or with labels over each other, a tile whose text does not fit, a point that is no longer true?
4. Change one assumption in the script, run it again, see that everything follows, and set it back.
Hand over the .xlsx with two sentences: what the overview says and which cells to change.
CSV: UTF-8 with BOM for Excel, quotes where needed, dates as 2026-01-31.
