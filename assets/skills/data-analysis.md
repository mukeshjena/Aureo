# Data analysis
1. Know what decision the answer is for. Write the questions down before you count.
2. Look before counting: head, shape, types, missing values, duplicates, ranges, odd categories, the first and last date. Say what you found.
3. Clean in a script, never in the original file. Note how many rows were removed or changed, and why.
4. Simple numbers first: counts, medians, spread, groups. Compare like with like: same length of time, same kind of customer, prices without inflation.
5. Then go deeper than the first table: what explains the difference? Split by two things at once, look at change over time, at the largest and the oddest cases, and at who is not in the data.
6. Be careful with small groups (give the n), outliers, averages of averages, and with cause and coincidence. Where it matters give a range, not one number: a bootstrap in ten lines will do.
7. Check yourself: do the parts add up to the whole? Do two ways of counting give the same? Would somebody who knows the business believe it?

Python with pandas and matplotlib for most work (`aureo add data` on the phone), SQL or DuckDB for large files. Leave a script that repeats everything from the raw data.

## Charts
Bars to compare (start at zero), lines for time, dots for relations, histograms for spread, small multiples when there are more than four lines. The title says what it shows, the axis names the unit, labels stand at the lines instead of a legend, one strong colour for what matters and grey for the rest.
```python
import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt
plt.rcParams.update({"font.size": 11, "axes.spines.top": False, "axes.spines.right": False, "axes.edgecolor": "#b9c0c9", "axes.grid": True,
    "axes.grid.axis": "y", "grid.color": "#e6e9ed", "axes.axisbelow": True, "xtick.color": "#4b5563", "ytick.color": "#4b5563"})
fig, ax = plt.subplots(figsize=(8, 4.4), layout="constrained")
months, this, last = ["Jan", "Feb", "Mar", "Apr", "May"], [41, 44, 52, 61, 73], [40, 42, 43, 45, 44]
ax.plot(months, last, color="#9aa3ad", lw=2); ax.plot(months, this, color="#0f6e6e", lw=2.8)
ax.annotate("2026", (4, 73), xytext=(8, 0), textcoords="offset points", color="#0f6e6e", weight="bold", va="center")
ax.annotate("2025", (4, 44), xytext=(8, 0), textcoords="offset points", color="#6a727d", va="center")
ax.set_ylim(0); ax.set_ylabel("Orders a day"); ax.set_title("Orders pulled away from last year in March", loc="left", weight="bold", pad=14)
fig.savefig("orders.png", dpi=200)
```
Look at each one: <aureo:look path="orders.png"/> Labels over each other, cut words or a title that says more than the data show are repaired before anybody sees them.

## The answer
First the answer in two or three sentences with the numbers, then the evidence with charts, then the limits and what to do next. For somebody who will pass it on, make it a report (skill documents) or a workbook that goes on calculating (skill spreadsheet).
