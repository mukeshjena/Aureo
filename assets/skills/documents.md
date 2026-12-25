# Documents as PDF
Write one HTML page that holds only the content, and make it with the app's own module: `python3 -m aureodoc page.html out.pdf` (`py -m` on Windows; `aureo add pdf` on the phone). It brings fonts, sizes, colours, covers, a table of contents with page numbers, running heads, charts, numbering and sources. So write no CSS for these; a `<style>` only for something special. Everything it knows stands here, there is nothing to look up. There is no JavaScript, and CSS grid may be missing: use the classes.
A CV or a cover letter: skill resume. A .docx: skill word. Reports and articles: first the skill research.

## How long, how deep
As long as the subject needs, never padded and never thin. A report or study has 10 to 30 full pages with 6 to 15 figures and tables; a white paper 6 to 12; an offer 4 to 10; a guide as many as it has steps; a one-pager, letter or invoice one. Write whole paragraphs that explain why and how; bullets are for lists. A long page is written in parts: write the file with the first chapters, then add the next ones to it, until the outline is done. Never answer with a shorter version because it is much work.

## A report
```html
<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Batteries take the evening shift</title></head>
<body data-accent="#0f6e6e" data-numbers="yes">
<header class="cover"><p class="kicker">Energy systems · Research report</p>
<h1>Batteries take the evening shift</h1>
<p class="lead">How grid storage went from pilot projects to the fastest growing power technology</p>
<p class="by">December 2026<br>Prepared for planners and local authorities</p></header>
<nav class="toc"></nav>

<section class="chapter"><h2 data-plain>Summary</h2>
<p class="lead">In 2025 the world built more battery storage than it ever built gas power in one year.</p>
<div class="cards numbers"><div><b>108 GW</b>added worldwide in 2025, 40% more than in 2024 [@1]</div>
<div><b>−98%</b>failures per GWh between 2018 and 2025 [@2]</div><div><b>36%</b>of demand at the record evening peak [@1]</div></div>
<div class="key"><h3>What to do with this</h3><ul><li><b>Planners:</b> treat four-hour storage as firm evening capacity.</li></ul></div></section>

<section class="chapter"><h2>China built more than all others together</h2>
<p class="lead">One or two sentences with the message of the chapter.</p>
<p>Full paragraphs. A figure is named in the text: [#regions] shows how uneven it is. [@1]</p>
<figure id="regions"><figcaption>China built more storage than all other countries together</figcaption>
<chart type="bar" unit="GW" highlight="China">
Region, Added in 2025
China, 63
United States, 19
Australia, 7.8
Europe, 6.2
</chart><p class="source">New battery storage, all sizes. Source: IEA [@1]</p></figure>
<h3>What it means</h3><p>…</p>
<table id="grids"><caption>Batteries carry a large part of the ramp in very different grids</caption>
<thead><tr><th>Grid</th><th>Share</th><th>When</th></tr></thead>
<tbody><tr><td><b>California</b></td><td>60%</td><td>January to March 2026</td></tr></tbody></table>
<p class="source">Source: IEA [@1]</p></section>

<section class="chapter"><h2 data-plain>Sources</h2><ol class="sources">
<li>International Energy Agency, <i>Global Energy Review 2026</i>, 2026. iea.org/reports/global-energy-review-2026</li>
<li>Electric Power Research Institute, <i>Failure Statistics</i>, 2026. epri.com</li></ol></section>
</body></html>
```
In this order: cover, contents, summary with numbers and advice, chapters, what to do, method and limits, sources.

## On the body
- `class`: none is modern (reports, business). `editorial`: serif, large first letters (essays, culture, magazines). `bold`: strong colour and heavy headings (offers, marketing, events). `classic`: quiet serif (letters, law, science). `technical`: mono details and a grid (engineering, IT). Choose by subject and reader.
- `data-accent="#1f6f54"` one colour that fits the subject or the brand; not the same green or blue every time.
- `data-numbers="yes"` numbers the headings; `<h2 data-plain>` stays without. `data-paper="Letter"` for the US and Canada; also A5, A3, Legal.
- `data-pages="1"` shrinks sizes and gaps a little until it fits: for invoices, letters and one-pagers.

## Pieces
- `cover` with kicker, h1, lead, by. Its drawing is `data-art="waves|arcs|bars|rings|dots|grid|none"`, or a picture: `<img class="photo" src="bridge.jpg">`. `back` is a last page in colour.
- `<nav class="toc"></nav>` fills itself. `chapter` begins a page and gives the running head. `break` begins a page, `keep` holds together.
- `lead`, `kicker`, `muted`, `<aside class="pull">` a sentence set large (with `<cite>`), `side` a remark in the margin of a long document, `<span class="fn">` a footnote, `blockquote`.
- Boxes: `note`, `tip`, `warn`, and `key` (dark, once or twice in a document). `<div class="cards">` boxes side by side, each a div with h3 and p; `cards numbers` large figures with `<b>`; `two` two columns, `cols` running text in two columns.
- Lists: `<ol class="steps">`, `<ul class="checks">`, `<ul class="crosses">`. `entry` a date at the left: `<div class="entry"><time>2022 – today</time><div><h3>…</h3><p>…</p></div></div>`. `<p class="tags"><span>…</span></p>`.
- Tables: columns of numbers go right by themselves; `<tr class="total">`, `<tr class="on">` marks a row, `<tr class="group">` a heading inside. `table.totals` for sums, `table.facts` for number, date and the like.
- `[@1]`, `[@1, 4]` point to `<ol class="sources">`; `[#id]` becomes "Figure 3" or "Table 2".

## Charts
`<chart type="…">` with CSV lines inside, the first line is the head: column, bar (lying), stack, stackbar, line, area, donut, range (from, to), waterfall (a label that begins with = is a sum). Options: unit="%", highlight="China, India" (the rest goes quiet), dashed="Plan", min, max, height="180", width="half" (two in a `two`), labels="no", colors="#123456, #abcdef", base="0", decimals. More than one word may stand in a name; when names or numbers hold commas, separate with ;.
- The caption says what the chart shows ("Prices halved in four years"), the source line where it is from. Bars for comparing, lines for time, donut only for two to five parts, waterfall for how a sum comes about. Never two scales in one chart.
- Something else (a map, a scatter, a flow): an own `<svg viewBox>` in the same colours, or matplotlib saved as SVG, in a figure with a caption. Photos only when they show the subject.

## One page
```html
<body data-accent="#0f6e6e" data-pages="1">
<header class="head"><div><h1>Invoice</h1><p class="muted">Web design</p></div>
<table class="facts"><tr><th>Number</th><td>INV-014</td></tr><tr><th>Due</th><td>24 January 2027</td></tr></table></header>
<div class="two"><div><h3>From</h3><b>[Your name]</b><br>[Street]</div><div><h3>Bill to</h3><b>[Client]</b><br>[Street]</div></div>
<table><thead><tr><th>Service</th><th>Qty</th><th>Amount</th></tr></thead>
<tbody><tr><td><b>Website</b><br><small>Six pages, text included</small></td><td>1</td><td>$900.00</td></tr></tbody></table>
<table class="totals"><tr><td>Tax 10%</td><td>$90.00</td></tr><tr class="total"><td>Total due</td><td>$990.00</td></tr></table>
<div class="note"><b>Payment</b><br>[Bank details]</div>
```
- Invoice: both addresses, number, date, due date, lines, tax by rate, total, how to pay. Work the sums out with code.
- Letter: `class="classic"`; sender, recipient, date, subject, short paragraphs, name.
- Certificate, menu, programme, flyer: one strong idea, one large line, much space; an own `<style>` with `@page` is right here.

## LaTeX for papers, theses and maths
Many formulas, a paper for a journal or a wish for LaTeX: `aureo add latex`, then `tectonic -c minimal paper.tex` (on Windows the skill resume says how to get tectonic). The first run loads packages from the internet and can take minutes; when it is cut off, run it again. Hand over the .pdf and the .tex. This start works as it stands:
```latex
\documentclass[11pt,a4paper]{article}
\usepackage[margin=27mm]{geometry}
\usepackage{amsmath,amsthm,fontspec,unicode-math,microtype,booktabs,graphicx,xcolor,caption,float,pgfplots}
\usepackage[colorlinks,allcolors=main]{hyperref}
\usepackage[nameinlink]{cleveref}
\definecolor{main}{HTML}{1F4E79}
\setmainfont{LibertinusSerif}[Extension=.otf,UprightFont=*-Regular,ItalicFont=*-Italic,BoldFont=*-Bold,BoldItalicFont=*-BoldItalic]
\setmathfont{LibertinusMath-Regular.otf}
\pgfplotsset{compat=1.17}\captionsetup{font=small,labelfont=bf}
\newtheorem{theorem}{Theorem}[section]
\title{\bfseries Title}\author{First Author \and Second Author}\date{March 2026}
\begin{document}\maketitle
\begin{abstract}\noindent What was asked, how, what came out.\end{abstract}
\section{The question}
\begin{theorem}\label{thm:size} For large $n$ \begin{equation}\label{eq:size} n \ge \frac{z^2 p(1-p)}{e^2}. \end{equation}\end{theorem}
\begin{table}[H]\centering\caption{What it shows.}\label{tab:a}
\begin{tabular}{@{}lrr@{}}\toprule Margin & 1\,\% & 3\,\%\\\midrule People & 9,604 & 1,068\\\bottomrule\end{tabular}\end{table}
\begin{figure}[H]\centering\begin{tikzpicture}\begin{axis}[width=.8\linewidth,height=55mm,axis lines=left,xlabel={Margin (\%)},ylabel={People}]
\addplot[main,very thick,domain=1.4:10,samples=100]{9604/x^2};\end{axis}\end{tikzpicture}\caption{Half the error costs four times the people.}\label{fig:a}\end{figure}
As \cref{thm:size,tab:a,fig:a} show \cite{cochran}.
\begin{thebibliography}{9}\bibitem{cochran} W.~G. Cochran. \emph{Sampling Techniques}. 3rd ed. Wiley, 1977.\end{thebibliography}
\end{document}
```

## Check it by looking
aureodoc prints pages, words, figures, open [brackets], and what is wrong: text over other text, pages that are nearly empty, sources never used. Of a report it also names chapters with little in them, too few figures and missing sources, under "Not good enough to hand over yet": then research more, write those chapters out and make it again, until it no longer says so. Repair that first. Then look at every page, not only the first:
<aureo:look path="out.pdf" pages="1-6"/>
<aureo:look path="out.pdf" pages="7-12"/>
Judge like a strict art director:
- Does the cover make you want to open it? Is the title at most two or three lines?
- Is a page more than a third empty, or does the last one hold three lines? Move a figure before or after a paragraph, make a chart lower, write the paragraph that is missing.
- Are there three pages in a row with nothing but text? A figure, table, pull quote or example belongs there.
- Does every chart show the right numbers, with its labels free and its caption true? Is a table too narrow, with one word in each line?
- Do summary, text, table and chart give the same figure? Is every fact covered by a source?
Repair in the HTML, make it again, look again at the pages that changed. Two or three rounds are normal. Finished is when you would send it to a client under your own name.

Never invent facts about people, companies or results. What is missing stands in [square brackets] and is listed in your answer. Hand over the PDF, and the HTML when the person may want to change it:
<aureo:file path="report/report.pdf"/>
