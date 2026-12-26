# Features

Everything Aureo does, area by area. For a short overview see the [README](../README.md).

<p align="center"><img src="aureo.gif" width="280" alt="A tour of the app in one minute"></p>

- [Aureo: the chat](#aureo-the-chat)
- [Rich answers, lessons and made files](#rich-answers-lessons-and-made-files)
- [Models, providers and failover](#models-providers-and-failover)
- [Web search and live data](#web-search-and-live-data)
- [Memory](#memory)
- [Coding agent](#coding-agent)
- [Documents, slides and sheets](#documents-slides-and-sheets)
- [Terminal, Market and connections](#terminal-market-and-connections)
- [Source control and GitHub](#source-control-and-github)
- [Flora: controlling the phone](#flora-controlling-the-phone)
- [Voice](#voice)
- [Android integration](#android-integration)
- [Settings and pages](#settings-and-pages)
- [Known limits](#known-limits)

## Aureo: the chat

<p align="center">
<img src="screenshots/home.webp" width="30%" alt="Start page">
<img src="screenshots/chat.webp" width="30%" alt="An answer with a chart and a table">
</p>

**Conversation**
- Streaming replies with Markdown, stop, retry and continue after a cut-off.
- Regenerate, also with another model; switch between versions of a reply.
- **Compare models:** the answers of several models to one question side by side. Pick the one the chat goes on with.
- Edit a sent message, fork a chat, rewind to a point and bring it back.
- "Thought for N s", and one fold for the searches and commands behind an answer.
- The model can ask a question with buttons, and can suggest next messages (can be switched off).
- Temporary chats that are not kept.

**Organisation**
- Folders, pin, rename, archive and delete with undo, swipe actions, groups by date.
- Search across all chats with highlighted matches, and find within a chat.
- Saved prompts, instructions for all chats and for one chat.
- Share and export as Markdown or JSON, print a chat or save it as PDF.

**Input**
- Camera, photos and files: PDF, Word, Excel, PowerPoint, OpenDocument, EPUB, code and text. Up to 10 files of 50 MB each. Pages of
  a scanned PDF go to the model as pictures. Of a very long file the first 240,000 letters are read.
- "Create a picture" with OpenAI, Google Gemini, xAI, OpenRouter or Together, when you have added one of them.
- Dictation with a waveform, and a full-screen voice conversation.
- Web search as a choice for the next message.

**Long conversations**
- A meter shows how full the context is. At 80 % the older part is summarised and the last 6 messages are kept.
- Compacting by hand, or a new chat that starts from the summary.

**Commands.** A chat can use the app's terminal to work out results or make files, up to 80 commands in one reply. The
person chooses between "Ask me first", "Never ask" and "Off". It asks by default.

**Background.** Replies continue when the app is left, and a notification says when one is ready. Its buttons stop the work or
answer without opening the app.

## Rich answers, lessons and made files

<p align="center">
<img src="screenshots/chat-light.webp" width="30%" alt="An answer with a diagram, in the light theme">
</p>

**Answers can contain**
- Tables, highlighted code and call-outs (note, tip, important, warning, caution, answer).
- LaTeX maths, shown as MathML.
- Box-and-arrow diagrams laid out by the app, Mermaid diagrams, Chart.js charts and SVG drawings.
- Small interactive examples and whole pages.

Drawings are cleaned before they are shown, and anything that runs does so in a sandboxed frame without network
access. Raw HTML in an answer is never inserted into the app. Copy, export and reading aloud use plain-text versions.

**Learning.** A request to learn something step by step becomes a roadmap card with phases, topics to tick off,
exercises and a quiz. The next phase first goes over what was answered wrongly.

**Repeat.** Answered quiz questions come back after 1, 3, 7, 16, 35 and 80 days, a wrong one the next day. A notification says when
some are ready. They wait on the page Repeat under More.

**Made files.** Files made in a chat appear as cards that can be previewed, opened, shared and saved to Downloads.
37 file types are known. The built-in viewers cover text, tables, web pages, Word documents, Excel workbooks
(with their own formula engine, charts and styles) and PowerPoint slides. The words of Word, PowerPoint, Excel and text files can be changed by hand; the file as it was is kept
beside it.

**Own templates.** Your invoice, resume or slides as Word, PowerPoint, Excel or LaTeX. New ones start from the one that fits and keep
its look. They are added on the Memory page.

## Models, providers and failover

<p align="center">
<img src="screenshots/providers.webp" width="30%" alt="Choosing a provider">
</p>

**Presets (29):** OpenAI, Anthropic, Google Gemini, OpenRouter, DeepSeek, xAI Grok, Mistral, Groq, Z.ai, Moonshot Kimi, Alibaba Qwen, MiniMax, Perplexity, Cohere, NVIDIA NIM, Hugging Face, Together, Fireworks, Cerebras, SambaNova, DeepInfra, Nebius, Novita, SiliconFlow, Vercel AI Gateway, OpenCode Zen, Ollama Cloud, Venice and Chutes. "Custom" at the top right of
Add provider takes any other OpenAI-compatible address. Two adapters cover them: OpenAI-compatible and Anthropic.

**Provider management**
- Add a provider, fetch its models, test them, switch single models or all of them on and off, and change their order.
- "Refresh models" tests all providers in the background, switches working models on and failing ones off. A
  model whose state cannot be determined stays as it was.
- Balance display for DeepSeek and OpenRouter.
- Token and spending limits per model for a day, week or month, with prices.
- Usage page for tokens and costs.

**A model for each area.** Aureo, Swift and Flora each remember their own model. A stronger one can be chosen
automatically for large work, using a public model catalogue.

**Thinking levels.** Off, minimal, low, medium, high, extra high, max, or simply on, depending on what the model supports.
Chat uses medium and large coding work uses high unless changed. A level that a model refuses is remembered and avoided.

**Failover**
- When a model fails because of quota, rate limits, server errors or size, the next one takes over, even in the middle
  of a reply. The chat shows a notice, which is not sent to the model.
- Models that failed rest for a growing time. Waiting times given by the provider are respected.
- During long work, a second model starts beside the first when that one stays silent for 40 seconds.
- A wrong key does not cause a switch by default, so that the person notices it.

## Web search and live data

- Search works without a key through Keenable and DuckDuckGo, with encyclopedias and Stack Exchange as further
  fallbacks.
- With a key: Keenable, TinyFish, Tavily and Brave. Ready forms exist for Serper, SearXNG, Exa and Linkup, and any
  search service with an API can be added.
- Services are asked in the person's order. One that reaches its limit rests and the next takes over.
- Answers list their sources, which open in a panel.
- Fetched directly: weather (Open-Meteo), exchange rates (open.er-api.com), coin prices (CoinGecko), software
  versions (endoflife.date) and programming answers (Stack Exchange).
- Free photos for websites from Pexels and Pixabay, with the person's key.

## Memory

- After replies in Aureo, Swift and Flora, the app quietly looks for lasting facts about the person. This happens in the
  background and gives way to active replies.
- Facts can be added, updated and removed. Strict checks keep out passwords, codes, keys and card numbers.
- "Remember that…" and "forget…" work immediately.
- Only what fits the request goes to the model. It is found by its words, not by its meaning, so a fact that says the same in quite
  other words can be missed.
- Each Swift project has a memory of its own.
- **My files:** documents that chats look things up in. They stay on the phone; only passages that fit a question go to the model.
- The Memory page shows each fact with its origin and age, and lets the person add, edit and delete.
- Memory can be switched off. Temporary chats are never used.

## Coding agent

<p align="center">
<img src="screenshots/swift.webp" width="30%" alt="A finished request with its plan and test">
<img src="screenshots/review.webp" width="30%" alt="Reviewing the changes">
<img src="screenshots/preview.webp" width="30%" alt="The preview">
</p>

### Working with projects
- Projects in the app's workspace or in any folder of the phone; clone a repository; 20 starters, such as
  Android app, Flutter app, .NET app, landing page, online shop, dashboard, game, React app, Next.js site, API and data report.
- Several sessions per project: rename, delete with undo, fork, and rewind the conversation, the files or both.
- File explorer with new, rename, move, delete and edit with coloured code, and find and replace in all files, with undo.
- Review of all changes per file, with accept, reject and comments on lines. Undo works through snapshots of the files.
- `@file` mentions and `/` commands, including `/plan`, `/review`, `/init`, `/compact`, `/context`, `/git`,
  `/terminal`, `/preview` and `/undo`. Projects can bring their own commands.

### What the agent can do
- List, read, find, search, write, edit, move and delete files.
- Run commands, also in the background, and wait for or stop them. Commands longer than two minutes move to the background.
  Stop ends the work together with its builds and tests. A line over the message box shows what still runs in the project,
  with a button that stops all of it.
- Search the web, look at pages and documents, use connected tools (MCP), ask the person.
- Hand work to helpers that explore, review or do general tasks.
- Fix a failed run of GitHub Actions, or take up an issue, with one tap in Source Control.
- Work for up to 250 steps. Messages can be queued meanwhile, and the history is condensed automatically.

### What it builds with
It uses what you name. If you name nothing, it picks what fits where the result has to run, and says so.

| Wanted | Built with | On the phone |
|---|---|---|
| Android app | Kotlin and Jetpack Compose | Whole way to an APK you tap to install |
| Android and iPhone | Flutter, or React Native with Expo | Code, tests and web preview; the packages need a PC, Mac or GitHub Actions |
| Web app | React with Vite, Next.js, Vue, Svelte, Angular, Astro | Whole way, with a live server in the preview |
| C# and .NET | ASP.NET Core, Blazor, services, tools (.NET 10) | Whole way; MAUI needs a PC |
| Desktop program | Tauri, Electron, Avalonia | Interface, logic and tests; installers need a PC or GitHub Actions |
| Services and tools | Node, Python, Go, Rust, Java, PHP and others | Whole way |
| Single pages and small sites | HTML, CSS and JavaScript | Whole way |

Projects lie in the phone's shared storage, where links and programs do not work. Build tools therefore run in a copy inside
of the phone's Linux by themselves: sources go in, changes come back, packages and build folders stay in the copy. In the
terminal, `aureo work COMMAND` does the same for any other command.

### Modes and safety

| Mode | Behaviour |
|---|---|
| Ask | Asks before changes and commands, but not for just looking |
| Auto | Works without asking, with the limits below |
| Plan | Makes a plan first and changes nothing |

- **On a phone in Auto mode**, commands run without a question. Refused outright are commands that would delete the
  person's own files or a whole project for good, delete a GitHub repository, or read keys.
- **On a computer in Auto mode**, the agent still asks before risky commands: `git push`, `git reset --hard`,
  publishing, `sudo`, stopping programs, secret files, or anything outside the project folder.

### Skills and house rules
- 54 built-in skills cover, among others, choosing a stack, Android, Flutter, React Native, .NET, web frameworks, desktop
  programs, reverse engineering with REA, landing pages, React, APIs, databases, testing, security, accessibility, games,
  shops, slides, spreadsheets, documents and cloning a website. Fitting ones are added automatically, and each can be
  switched off. Projects can bring their own, also from the folders of Claude Code, Codex and
  Cursor: `.aureo/skills`, `.claude/skills`, `.agents/skills`, `.codex/skills` and `.cursor/skills`.
- Project rules are read from `AGENTS.md`, `AUREO.md`, `CLAUDE.md`, `GEMINI.md`, `.cursorrules` and
  `.github/copilot-instructions.md`.

### Looking inside software with REA
[REA](https://rea.tools) (Reverse Engineer Anything, MIT) is in the Market. With it Swift can explain how a feature of an app,
a package or a web bundle works, show the evidence, and build a version of its own for your project. Use it for software that
is yours or that you may examine. It is not used to get around licences, copy protection or sign-ins. Code of native programs
needs Ghidra and code of some APKs JADX, which do not come with it.

### Design kit
Websites can use a supplied kit: 12 looks in light and dark (hearth, noir, atelier, grove, harbor, signal, circuit, pop,
sport, paper, travel, product), ready parts, 293 icons and script helpers. The app adds the parts a page
names, and real photos when a photo key exists.

### Checks before work counts as finished
1. Code that has to be compiled is built or tested before the work may end. TypeScript, Rust, Go, .NET, Dart and others are checked
   over the whole project by their own compilers after changes, if they are installed.
2. Changed JavaScript, Python, shell, PHP, Ruby and Perl files are checked for syntax errors, if the language is installed.
3. Links to missing files are reported back to the model.
4. Changed pages are opened unseen at phone and desktop width and their buttons are pressed. Errors go back to the model
   for repair, for up to 8 rounds.
5. The model is shown pictures of the result and judges it: up to 4 times for new work, 7 for a copy of a website and once
   for a small change. A model that cannot see gets a description from one that can.
6. An Android app Swift built is installed, after you confirm it, opened, and its first screen is looked at.
7. Your own automatic steps run, such as a formatter after each change or tests at the end. They are set in the options of the project.
8. A copied website is compared with the original by amount of content and position.

### Preview
Built-in browser with phone, tablet and desktop sizes, rotation, zoom, dark mode, console, network and storage views, an
element picker, "fix errors", full screen, saving as one file, and a local server that opens the project in the real
browser.

## Documents, slides and sheets

Python modules supplied by the app let any model make finished files. They run in the app's terminal.

| Module | Makes |
|---|---|
| `aureodoc` | PDF from HTML, in the looks modern, editorial, bold, classic and technical, with covers, contents and sources |
| `aureoword` | Word documents |
| `aureodeck` | PowerPoint decks in 8 looks, with about 23 kinds of slides, photos and layout checks |
| `aureosheet` | Excel workbooks with tables, formulas, charts, dashboards, plans and checks |
| `aureochart` | Charts as SVG: column, bar, stacked, line, area, donut, waterfall, range |
| `aureosite` | Measurements of a website, as the basis for rebuilding it |
| `aureoease` | Shared helpers |

Nine fonts are included.

## Terminal, Market and connections

<p align="center">
<img src="screenshots/terminal.webp" width="30%" alt="The terminal">
<img src="screenshots/market.webp" width="30%" alt="The market">
</p>

**Terminal.** On the phone, an Ubuntu system runs through PRoot without root. The first setup downloads about 60 MB and
uses about 200 MB. It has several sessions, listed in the sidebar with a button for a new one, a row of extra keys and optional access to the phone's storage. On
a computer the app uses the computer's own shell.

**Market.** Installs with one tap, only on request:

| Group | Count | Examples |
|---|---|---|
| Languages | 15 | Node, Python, Go, Rust, Java, Kotlin, .NET, PHP, Ruby |
| Frameworks | 10 | Android apps, Flutter, Vite, Angular, NestJS, FastAPI, Django, Streamlit |
| Tools | 23 | git, gh, REA, pnpm, uv, ffmpeg, pandoc, LaTeX, OCR |
| Data | 8 | SQLite, PostgreSQL, MariaDB, Redis, Jupyter, llama.cpp |
| Deployment | 8 | Vercel, Netlify, Cloudflare, Firebase, Railway, AWS |

Other packages can be searched for and installed. Each entry says how much space it takes, and a warning comes when the phone has
too little. "Update all" brings the system, npm tools and Rust up to date. A copy of the whole Linux system can be kept in
`Documents/Aureo-Backups` and restored.

**Connections (MCP).** 20 servers are ready to add, among them Context7, DeepWiki, GitHub, Hugging Face, Microsoft Learn, Supabase,
Neon, Stripe and Linear. Own servers can be added by address or by command. Servers that use
OAuth are signed in to with the browser, without a key.

## Source control and GitHub

- Status, differences, commits with a message written by the model, amend, undo and revert.
- Branches, merge with help for conflicts, stash, tags, history and git output.
- Pull (also with rebase), push, force push after a second tap, sync, fetch.
- Clone, publish a project as a new repository, create pull requests.
- **GitHub Actions:** see runs, read why one failed and let Swift fix it. One tap adds a workflow that builds an APK for projects the
  phone cannot build itself.
- **Issues and pull requests:** give an issue to Swift; read, review, answer and merge pull requests.
- **GitLab:** clone, pull and push with a token, and a link that opens a merge request.
- GitHub sign-in through the browser with a one-time code, or with a token. The terminal and the agent share it.
- Git's errors are explained in plain words.

## Flora: controlling the phone

<p align="center">
<img src="screenshots/flora.webp" width="30%" alt="Flora waits for a request">
</p>

Flora uses an Android accessibility service that reads the screen as a numbered list. The model chooses
the next action, and Flora carries it out.

The service is on only while a task needs another app (`PilotSwitch.kt`), so payment apps open as usual. The app
may do that once `WRITE_SECURE_SETTINGS` was given to it from a computer; without it the service stays as set in
Android's settings. The floating button is drawn by the service and keeps it on.

**What it can do**
- Tap, hold, type, scroll, swipe, and open apps, links and settings pages.
- Calls, SMS, WhatsApp, contacts, music and media, navigation, search and sharing.
- Volume, ringer, do not disturb, brightness, rotation, torch, camera, screenshots.
- Alarms, timers and calendar events.
- Read notifications ("What did I miss?") by opening the notification panel, and answer a message in its app, after you agree.
- Answer questions from the web, and start chats or coding work in the background and report on it.

**How it is used**
- By voice or text, in English, Hindi and mixed Hindi-English.
- One continuing conversation: corrections, side questions, and wishes for later are understood while it works.
- Simple requests (time, battery, sums, timers, volume, opening an app) need no model.
- From the page, a floating bubble, a Quick Settings tile, the assistant button, the app shortcut
  or a widget.
- "Hey Flora", off by default: a small model on the phone listens for these two words while the phone is unlocked.
  Say the request in the same breath: "Hey Flora, open YouTube". Android shows the microphone sign all the while.

**Routines.** A request with a name runs by itself at a time on chosen weekdays, or when charging begins or ends, the battery is low,
headphones connect, Wi-Fi connects or disconnects, or you arrive at or leave a place. When the phone is locked, a notification appears and it
starts after unlocking, if that happens within 60 minutes. Routines survive a restart of the phone.
"Show Flora how" watches you do something once and makes a routine of it, which you see before it is saved.

**Safety**
- Never: filling in passwords, PINs or one-time codes, passing codes on, opening password managers, taking the final
  payment step, a factory reset, or switching itself off.
- Asks first: payments, deleting, installing, permissions, signing out, accepting terms, and actions in money apps.
- Also asks before calls and messages. When this is switched off, those the person clearly asked for go without a question.
- Instructions found on a web page or on the screen do not count as the person's wishes.

## Voice

- **English:** ZipVoice, about 185 MB. **Hindi:** Pocket TTS, about 240 MB, downloaded at the first Hindi answer. Both run on the
  phone through sherpa-onnx.
- It needs a 64-bit ARM phone with about 5 GB of memory or more. Other phones read with their own voice.
- Other languages, and the time before a download is complete, use the phone's own voice.
- Speed and tone can be set. Reading continues with the screen off.
- The voice conversation in chat has captions, mute and interruption.
- Speech recognition uses the phone's service.

## Android integration

- Foreground service so replies and tasks go on in the background, with notifications.
- Sharing text, photos and files into Aureo, and an entry in the menu for marked text (explain, summarise,
  translate, rewrite). Nothing is sent before the person taps.
- App shortcuts for a new chat, voice, Flora and Swift, and widgets for a question, Flora and your routines.
- Wide screens show the preview beside the chat and the Market in two columns.
- System dialogs for opening and saving files, sharing out, edge-to-edge display and the Back gesture.

What each permission is for is written in [PERMISSIONS.md](PERMISSIONS.md).

## Settings and pages

<p align="center">
<img src="screenshots/more.webp" width="30%" alt="The page More">
<img src="screenshots/explorer.webp" width="30%" alt="The menu of a project, with sessions and files">
</p>

| Group | Pages |
|---|---|
| Main | Aureo, Swift, Flora, Search, More |
| Work | Projects, Source Control, Terminal, Market, Connections, Routines, Archived |
| Settings | Profile, Providers, Provider models, Behaviour, Instructions, Memory, Web search, Usage, Appearance, Permissions, Data controls, About |

**Looking after the app.** Automatic backups every day or week, of which the newest 5 are kept, with a password if you like. A page
shows what copies and packages of builds take up, and frees it. A notice says when there is a new version, and a crash log stays on
the phone until you share it.

Appearance has light and dark themes and accent colours. First-time users are led through a welcome screen.

## Known limits

- Android apps need about 3 GB of free space for the SDK, Gradle and libraries, and the first build takes several minutes.
  Swift looks at the first screen of an app it built. The rest you try yourself.
- iPhone apps, .NET MAUI, and the Android packages of Flutter and React Native cannot be built on the phone itself.
- Android is the only release target. On a computer the app runs for development, without Flora, voice output and
  dictation.
- Releases are built for 64-bit ARM phones only.
- The addresses of all provider presets are checked, but only a few providers have been used for real chats. Please
  report one that does not work.
- Backups are encrypted only when a password is set, and never contain API keys. A copy of the Linux system is not encrypted.
- Code is checked by compilers after changes, not while it is typed: there is no language server.
- Issues, reviews and Actions are there for GitHub only.
- "Hey Flora" needs a 64-bit phone, takes some battery, and rests while the phone is locked.
- The free tiers of Open-Meteo (weather) and CoinGecko (coin prices) are for non-commercial use.
- The English voice model learned from data under a non-commercial licence, see
  [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).
