# CV, resume and cover letter with LaTeX
A CV is set with real LaTeX, and the person gets two files: the PDF to send and the .tex to change later. Everything below was compiled and looked at, so start from the template that fits, not from an empty page.

## Get LaTeX
- Phone and Linux: `aureo add latex` puts the program `tectonic` there (one file, no TeX installation).
- Windows: use `tectonic`, `xelatex` or `latexmk -xelatex` when one is there (`where.exe tectonic xelatex`). If not, PowerShell:
```powershell
$to = "$env:LOCALAPPDATA\Programs\tectonic"; New-Item -ItemType Directory -Force $to | Out-Null
Invoke-WebRequest "https://github.com/tectonic-typesetting/tectonic/releases/download/tectonic%400.17.0/tectonic-0.17.0-x86_64-pc-windows-msvc.zip" -OutFile "$to\t.zip"
if ((Get-FileHash "$to\t.zip").Hash -ne "f61ce51f0b0ade1015b7de7ef368541c5424e9756ecbd0d7af97d6d48030845f") { throw "wrong file" }
Expand-Archive "$to\t.zip" $to -Force; & "$to\tectonic.exe" --version
```
- Make it: `cd cv && tectonic -c minimal cv.tex`. The first run loads fonts and packages from the internet (about 50 MB, up to a few minutes). When it is cut off, run it again: it goes on where it stopped. Later runs take seconds.
- When LaTeX cannot be had, say so in one sentence and make the CV with aureodoc: `<body class="classic" data-pages="1">` with the classes head, entry and tags (skill documents). Hand over the .html then.

## Facts first
- Take every fact from the person or from files they gave: old CV, profile page, job advertisement. Never invent an employer, a date, a degree or a number.
- Few facts ("a CV for a Java developer with six years"): do not stop to ask, and do not hand over an empty form. Write a full CV that reads finished. The profile, the groups of skills and three to five points per job are whole sentences about work that is usual for exactly this role, years and tools: what was built, with what, and what it was good for. "Split a monolithic order service into Spring Boot services on ECS, so teams could release on their own" is right; "[Describe your achievement]" is never.
- Only what nobody but the person can know stays a short mark in brackets: [Company], [2021], [City], [University], [e-mail], and a number inside a point such as [30]%. That goes for every year and every number you were not given: "from [450] ms to [180] ms" at the most, better one mark in a point. Two or three jobs that together fill the years, with rising titles.
- Say in your answer in two or three sentences: that the points are a draft written for the role and each must be made true or taken out, and which marks are open. Offer to put in their facts.
- With an advertisement: read it, pick its five most important wishes, and put the matching facts first, in its own words where they are true.

## What makes it good
- One page up to about ten years of work, two after that. Academic CVs are as long as they need to be.
- Newest first. Each job: role, dates, employer with three words on what it does, place; then two to five points.
- A point begins with a verb and holds an action, its size and its result: "Cut the monthly cloud bill by 38% by removing idle clusters", not "Responsible for the cloud". Numbers only when the person gave them.
- The profile is two or three lines: what you are, what you are best at, what you want. No "highly motivated team player".
- Skills as words in groups. No bars, stars or percentages. No photo, birthday or marital status unless the country or the person wants them.
- Hiring software reads the text from top to bottom: normal headings (Experience, Education, Skills), text in one flow, no text in pictures, no tables for the layout. The templates keep to this.
- Languages with letters outside Latin: choose a font that has them, for example `\setmainfont{NotoSansDevanagari}` with the file beside the .tex; look at the result.

## Which template
- **Classic**: engineering, finance, law, public service, most large companies. When in doubt, this one.
- **Modern**: design, product, marketing, small companies.
- **Academic**: universities, research, medicine. With publications, grants and teaching.
In LaTeX these signs need a backslash: `% & $ # _`. A dash between years is –.

### Classic
```latex
% Classic one-page CV. Build: tectonic cv.tex
\documentclass[11pt,a4paper]{article} % or letterpaper; 10pt when there is more to say
\usepackage[top=17mm,bottom=15mm,left=18mm,right=18mm]{geometry}
\usepackage{fontspec,titlesec,enumitem,xcolor,microtype}
\usepackage[hidelinks,pdftitle={Maya Lindqvist, CV},pdfauthor={Maya Lindqvist}]{hyperref}
\setmainfont{LibertinusSerif}[Extension=.otf,UprightFont=*-Regular,ItalicFont=*-Italic,
  BoldFont=*-Semibold,BoldItalicFont=*-SemiboldItalic,Numbers=Lining,Ligatures={TeX,NoCommon}]
\definecolor{rule}{HTML}{9AA2AD}
\pagestyle{empty}\linespread{1.05}\setlength{\parindent}{0pt}\raggedright\raggedbottom
\titleformat{\section}{\large\bfseries}{}{0pt}{}[\vspace{1pt}{\color{rule}\titlerule[.5pt]}]
\titlespacing*{\section}{0pt}{13pt plus 4pt}{6pt}
\setlist[itemize]{leftmargin=11pt,label=\raisebox{.15ex}{\footnotesize\textbullet},itemsep=2pt,topsep=2pt,parsep=0pt,partopsep=0pt}
% \entry{Role}{Dates}{Company, what it does}{Place}
\newcommand{\entry}[4]{\textbf{#1}\hfill #2\par\textit{#3}\hfill\textit{#4}\par}
\newcommand{\gap}{\vspace{6pt plus 3pt}}
\newcommand{\skill}[2]{\textbf{#1:} #2\par\vspace{1.5pt}}

\begin{document}
\begin{center}
  {\fontsize{25}{28}\selectfont\bfseries Maya Lindqvist}\\[5pt]
  \small Gothenburg, Sweden \enspace·\enspace \href{tel:+46000000000}{+46 00 000 00 00} \enspace·\enspace
  \href{mailto:maya@example.com}{maya@example.com} \enspace·\enspace
  \href{https://github.com/example}{github.com/example} \enspace·\enspace
  \href{https://linkedin.com/in/example}{linkedin.com/in/example}
\end{center}

\section{Profile}
Backend engineer with eight years in payments and logistics. I build services that stay up under load and leave behind teams that can change them. Looking for a staff role close to the product.

\section{Experience}
\entry{Senior Software Engineer}{Mar 2022 – today}{Harbourpay, card payments for 14{,}000 shops}{Gothenburg}
\begin{itemize}
  \item Cut the median time of a payment from 410 to 120 ms by replacing three synchronous calls with one event stream, which raised completed purchases by 2.1\%.
  \item Led four engineers through the move from one database to twelve partitions in seven months, with no planned downtime and no lost payment.
  \item Introduced contract tests between 23 services; faults that reached customers fell from nine a quarter to two.
  \item Wrote the interview guide the company now uses, after more than 60 interviews.
\end{itemize}
\gap
\entry{Software Engineer}{Aug 2019 – Feb 2022}{Nordfrakt, route planning for freight companies}{Gothenburg}
\begin{itemize}
  \item Wrote the planner that assigns 9{,}000 parcels a night to trucks; it saves dispatchers about two hours a day.
  \item Reduced the monthly cloud bill by 38\% through smaller images and by removing idle clusters.
  \item Set up tracing and alerts with clear owners, which halved the time to find the cause of an outage.
\end{itemize}
\gap
\entry{Junior Developer}{Sep 2018 – Jul 2019}{Studio Ekvator, web agency}{Malmö}
\begin{itemize}
  \item Delivered eleven client projects in Python and TypeScript, three of them as the only developer.
  \item Built the component library that later projects started from.
\end{itemize}

\section{Selected projects}
\textbf{Tidewatch}, open-source queue monitor in Go, 2{,}300 stars. \hfill\href{https://github.com/example/tidewatch}{github.com/example/tidewatch}\par\vspace{2pt}
\textbf{Postgres at night}, talk on moving large tables without downtime, given at two regional conferences in 2024.\par\vspace{2pt}
\textbf{Code club}, weekly evening class for beginners; about 70 people have finished the course since 2020.

\section{Skills}
\skill{Languages}{Go, Python, TypeScript, SQL}
\skill{Systems}{PostgreSQL, Kafka, Redis, Kubernetes, Terraform, AWS, OpenTelemetry}
\skill{Practice}{System design, incident response, mentoring, technical writing}
\skill{Spoken}{Swedish (native), English (fluent), German (good)}

\section{Education}
\entry{MSc in Computer Science}{2016 – 2018}{Western Institute of Technology. Thesis on fair scheduling in shared clusters}{Gothenburg}
\gap
\entry{BSc in Information Technology}{2013 – 2016}{University of the Coast}{Malmö}
\end{document}
```
### Modern, two colours
```latex
% Modern CV in two colours, dates in the margin. Build: tectonic cv.tex
\documentclass[11pt,a4paper]{article}
\usepackage[top=14mm,bottom=13mm,left=18mm,right=18mm]{geometry}
\usepackage{fontspec,titlesec,enumitem,xcolor,tikz,microtype}
\usepackage[hidelinks,pdftitle={Daniel Okafor, CV},pdfauthor={Daniel Okafor}]{hyperref}
\setmainfont{SourceSansPro}[Extension=.otf,UprightFont=*-Regular,ItalicFont=*-RegularIt,BoldFont=*-Semibold,
  BoldItalicFont=*-SemiboldIt,Ligatures={TeX,NoCommon}]
\newfontfamily\light{SourceSansPro-Light.otf}
\definecolor{main}{HTML}{16324F}   % the dark one: head, headings
\definecolor{accent}{HTML}{C8553D} % the bright one: small things only
\definecolor{soft}{HTML}{5B6673}
\pagestyle{empty}\setlength{\parindent}{0pt}\raggedright\raggedbottom
\newlength{\side}\setlength{\side}{31mm}
\titleformat{\section}{\color{main}\fontsize{13}{15}\selectfont\bfseries}{}{0pt}{}
\titlespacing*{\section}{\side}{11pt plus 3pt}{4pt}
\setlist[itemize]{leftmargin=10pt,label={\color{accent}\raisebox{.4ex}{\rule{2.6pt}{2.6pt}}},itemsep=1.6pt,topsep=2pt,parsep=0pt,partopsep=0pt}
% \entry{Dates}{Role}{Company, place}{the rest}
\newcommand{\entry}[4]{%
  \parbox[t]{\side}{\leavevmode\color{soft}\small #1}%
  \parbox[t]{\dimexpr\linewidth-\side}{\raggedright\textbf{#2}\\{\color{accent}#3}\par #4}\par\vspace{7pt plus 2pt}}
\newcommand{\fact}[2]{%
  \parbox[t]{\side}{\leavevmode\color{soft}\small #1}\parbox[t]{\dimexpr\linewidth-\side}{\raggedright #2}\par\vspace{2.5pt}}

\begin{document}
\begin{tikzpicture}[remember picture,overlay]
  \fill[main] (current page.north west) rectangle ([yshift=-46mm]current page.north east);
  \fill[accent] ([yshift=-46mm]current page.north west) rectangle ([yshift=-47.2mm]current page.north east);
  \node[anchor=north west,text=white,inner sep=0pt,text width=174mm,align=flush left] at ([xshift=18mm,yshift=-12mm]current page.north west) {%
    {\fontsize{29}{32}\selectfont\bfseries Daniel Okafor}\\[5pt]
    {\fontsize{13.5}{17}\selectfont\light Product designer for health and public services}\\[9pt]
    Leeds, United Kingdom \quad \href{mailto:daniel@example.com}{daniel@example.com} \quad
    \href{tel:+440000000000}{+44 0000 000000} \quad \href{https://example.com}{example.com/portfolio}};
\end{tikzpicture}\vspace*{36mm}

\hspace*{\side}\parbox[t]{\dimexpr\linewidth-\side}{\raggedright\fontsize{11.5}{16}\selectfont\color{main}
Ten years of turning complicated rules into services people finish. I work from research to shipped screens, and measure what changes afterwards.}

\section{Experience}
\entry{2021 – today}{Lead Product Designer}{Careline Digital, Leeds}{\begin{itemize}
  \item Redesigned the booking of clinic visits used by 1.2 million patients; completed bookings rose from 61\% to 83\%, calls to the desk fell by a third.
  \item Built and run a design system of 48 components with four teams, checked with screen reader and keyboard users before each release.
  \item Mentor three designers; two were promoted within eighteen months.
\end{itemize}}
\entry{2017 – 2021}{Senior Designer}{Brightwell Council, Bradford}{\begin{itemize}
  \item Replaced eleven paper forms for housing support by one online service. The time to a decision went from 21 to 8 days.
  \item Ran 90 interviews and tests in libraries and community centres, most of them with people new to the web.
  \item Wrote the plain-language guide that all council services follow since 2020.
\end{itemize}}
\entry{2015 – 2017}{Interaction Designer}{Fold \& Co., Manchester}{\begin{itemize}
  \item Designed apps for a museum, a bus company and two charities, from sketch to release.
\end{itemize}}

\section{Selected work}
\entry{2024}{Letters people understand}{Careline Digital}{A set of 30 appointment letters, tested with 120 patients. Missed visits fell by 14\%.}
\entry{2019}{Open form patterns}{Brightwell Council}{Published templates for accessible forms, now used by six other councils.}

\section{Skills}
\fact{Design}{Service design, interaction design, prototyping, design systems, accessibility (WCAG 2.2)}
\fact{Research}{Interviews, usability tests, surveys, analysis of usage data}
\fact{Tools}{Figma, HTML and CSS, basic React, SQL for my own questions}
\fact{Languages}{English (native), French (good), Igbo (good)}

\section{Education}
\entry{2012 – 2015}{BA in Graphic Design, first class}{Northern College of Art}{}
\end{document}
```
### Academic
```latex
% Academic CV, as many pages as needed. Build: tectonic cv.tex
\documentclass[11pt,a4paper]{article}
\usepackage[top=24mm,bottom=22mm,left=25mm,right=25mm,headsep=8mm]{geometry}
\usepackage{fontspec,titlesec,enumitem,xcolor,fancyhdr,lastpage,microtype}
\usepackage[colorlinks,urlcolor=main,linkcolor=main,pdftitle={Elena Marchetti, Curriculum vitae},pdfauthor={Elena Marchetti}]{hyperref}
\setmainfont{EBGaramond}[Extension=.otf,UprightFont=*-Regular,ItalicFont=*-Italic,BoldFont=*-SemiBold,
  BoldItalicFont=*-SemiBoldItalic,Numbers={Lining,Proportional},Ligatures={TeX,NoCommon}]
\definecolor{main}{HTML}{7A1F2B}
\pagestyle{fancy}\fancyhf{}\renewcommand{\headrulewidth}{0pt}
\fancyhead[L]{\small Elena Marchetti}\fancyhead[R]{\small Curriculum vitae}\fancyfoot[C]{\small\thepage\ of \pageref*{LastPage}}
\fancypagestyle{first}{\fancyhead{}}
\setlength{\parindent}{0pt}\raggedright\raggedbottom
\titleformat{\section}{\color{main}\Large}{}{0pt}{}
\titleformat{\subsection}{\bfseries}{}{0pt}{}
\titlespacing*{\section}{0pt}{16pt plus 4pt}{6pt}\titlespacing*{\subsection}{0pt}{9pt}{3pt}
\newlength{\side}\setlength{\side}{29mm}
% \when{Years}{text}
\newcommand{\when}[2]{\par\parbox[t]{\side}{#1\strut}\parbox[t]{\dimexpr\linewidth-\side}{\raggedright #2\strut}\par\vspace{3pt}}
\newcommand{\me}{\textbf{Marchetti, E.}}
\newlist{works}{enumerate}{1}
\setlist[works]{label=\arabic*.,leftmargin=22pt,itemsep=4pt,topsep=3pt,parsep=0pt}

\begin{document}\thispagestyle{first}
{\fontsize{27}{30}\selectfont Elena Marchetti}\\[5pt]
Associate Professor of Hydrology, Department of Earth Sciences, University of Example\\
1 University Square, 00000 Example \enspace·\enspace \href{mailto:e.marchetti@example.edu}{e.marchetti@example.edu} \enspace·\enspace
\href{https://orcid.org/0000-0000-0000-0000}{ORCID 0000-0000-0000-0000}

\section{Research interests}
Floods in small catchments, soil moisture from satellite data, uncertainty in river forecasts, and how warnings reach the people who need them.

\section{Positions}
\when{2021 – today}{\textbf{Associate Professor}, University of Example. Leads a group of two postdocs and five doctoral students.}
\when{2016 – 2021}{\textbf{Assistant Professor}, University of Example.}
\when{2013 – 2016}{\textbf{Postdoctoral researcher}, Institute for Water Research, Westport. With Prof. A. de Boer.}

\section{Education}
\when{2009 – 2013}{\textbf{PhD in Hydrology}, University of the North. Thesis: \textit{Predicting flash floods in ungauged Alpine basins}. With distinction.}
\when{2007 – 2009}{\textbf{MSc in Environmental Engineering}, University of the North.}

\section{Publications}
Selected from 34 articles. A star marks doctoral students under my supervision.
\subsection{Journal articles}
\begin{works}
  \item \me, Novak, J.*, and Lindgren, P. (2025). Soil moisture as an early signal of flash floods. \textit{Journal of Example Hydrology}, 61(4), 1120–1141. \href{https://doi.org/10.0000/example.1}{doi:10.0000/example.1}
  \item Novak, J.*, and \me\ (2024). How long is a warning useful? Evidence from 212 events. \textit{Example Water Letters}, 18(2), 301–318.
  \item \me\ and de Boer, A. (2022). Honest uncertainty in river forecasts. \textit{Annals of Example Forecasting}, 9, 44–67.
  \item Rossi, T., \me, and Hahn, K. (2019). A network of cheap gauges for small streams. \textit{Example Sensors}, 7(1), 12–29.
\end{works}
\subsection{Chapters}
\begin{works}[resume]
  \item \me\ (2023). Small catchments. In B. Olsen (ed.), \textit{Handbook of Example Flood Science}, pp. 210–244. Example Press.
\end{works}

\section{Grants}
\when{2024 – 2028}{\textbf{Warnings that arrive}. National Science Fund, principal investigator, €1.4 million.}
\when{2020 – 2023}{\textbf{Gauges for every valley}. Regional Water Board, co-investigator, €320{,}000.}

\section{Teaching}
\when{Since 2017}{\textbf{Introduction to Hydrology}, first year, about 140 students. Mean rating 4.6 of 5.}
\when{Since 2019}{\textbf{Forecasting under Uncertainty}, master's level, with weekly computer classes in Python.}
\when{Supervision}{Three completed doctorates, five in progress, 19 master's theses.}

\section{Awards and service}
\when{2023}{Young Scientist Medal of the Example Geosciences Society.}
\when{2022 – today}{Associate editor, \textit{Example Water Letters}.}
\when{2021}{Chair of the session “Floods in small basins”, European Example Assembly.}

\section{Talks by invitation}
\when{2025}{“What a river remembers”, keynote, Nordic Hydrology Days, Eastbridge.}
\when{2024}{“Forecasts people act on”, Civil Protection School, Southfield.}
\when{2022}{“Cheap sensors, good data”, Institute for Water Research, Westport.}

\section{Referees}
Prof. A. de Boer, Westport, and Prof. K. Hahn, Highmoor. Addresses on request.
\end{document}
```
### Letter to match the classic CV
One page, for one company. First paragraph: their problem and why you. Second: one story that proves it. Third: a second wish of the advertisement. Last: what you want to happen next. For the modern CV use its fonts and colours.
```latex
% Letter that matches the classic CV. Build: tectonic letter.tex
\documentclass[11pt,a4paper]{article}
\usepackage[top=24mm,bottom=20mm,left=27mm,right=27mm]{geometry}
\usepackage{fontspec,xcolor,microtype}
\usepackage[hidelinks,pdftitle={Letter, Maya Lindqvist},pdfauthor={Maya Lindqvist}]{hyperref}
\setmainfont{LibertinusSerif}[Extension=.otf,UprightFont=*-Regular,ItalicFont=*-Italic,
  BoldFont=*-Semibold,BoldItalicFont=*-SemiboldItalic,Numbers=Lining,Ligatures={TeX,NoCommon}]
\definecolor{rule}{HTML}{9AA2AD}
\pagestyle{empty}\linespread{1.08}\setlength{\parindent}{0pt}\setlength{\parskip}{9pt}\raggedright
\begin{document}
{\fontsize{22}{25}\selectfont\bfseries Maya Lindqvist}\\[4pt]
{\small Gothenburg, Sweden \enspace·\enspace +46 00 000 00 00 \enspace·\enspace \href{mailto:maya@example.com}{maya@example.com}}\\[-2pt]
{\color{rule}\rule{\linewidth}{.5pt}}

\vspace{14pt}
Mr Anders Holm\\Head of Engineering\\Kustline AB\\Gothenburg \hfill 14 March 2026

\vspace{8pt}
\textbf{Staff Engineer, payments platform}

Dear Mr Holm,

Your team wants to move card payments off a system that has to be stopped for every change. I did this move once, at Harbourpay: four engineers, seven months, twelve partitions, and not one payment lost on the way.

What made it work was less the database than the order of the steps. We first wrote contract tests between all 23 services, then moved the smallest shops, and only then the ones that notice within a minute. Faults that reached customers went from nine a quarter to two, and the median time of a payment from 410 to 120 milliseconds.

Your advertisement also asks for someone who leaves other people better than before. I wrote the interview guide my company uses today, and I teach a weekly evening class for beginners. Both taught me to explain a hard thing twice, in two different ways.

I would like to hear which part of the payments platform worries you most, and to tell you how I would begin. I can start in June and am free for a talk on any weekday after four.

Yours sincerely,

\vspace{22pt}
Maya Lindqvist
\end{document}
```

## Check it by looking
1. No error in the output of tectonic, and no "Overfull \hbox" of more than 2pt.
2. `<aureo:look path="cv/cv.pdf" pages="1-2"/>`. Look for: a page that ends far above its foot (go to 11pt, wider gaps or more margin, or add true facts), a second page with a few lines (10pt, smaller margins, weaker points out), one word alone on a line (change the sentence), dates that do not line up, text over the edge.
3. `pdftotext -layout cv/cv.pdf - | head -40`: the name with its space, words whole, in the right order. This is what hiring software sees.
4. Read each line as the person who hires: is it true, is it clear, does it say what came of it?
Repair and look again until nothing is left to improve. Then hand over both, and name every open mark:
<aureo:file path="cv/cv.pdf"/>
<aureo:file path="cv/cv.tex"/>
