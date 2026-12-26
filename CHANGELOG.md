# Changelog

All changes that people notice are written here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), the versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

## [1.2.2] - 2026-12-26

### Fixed

- "Hey Flora" lost what was said right after it, so "Hey Flora, open YouTube" did nothing. The words are now held until Flora
  listens, and after the name alone she goes on listening.
- Swift asks for access to your files when it is opened. It believed to have it already, so Android refused each file it wrote.
- A project whose name holds a character such as "?" gets a folder that Android accepts.
- When Android refuses a file, Swift says what to allow instead of trying other ways.
- When Flora is called but her accessibility service is off, a notification says so.

### Added

- "Turn off" on the notification that shows while the phone listens for "Hey Flora".

## [1.2.1] - 2026-12-26

### Fixed

- Google Play Protect blocked the installation, because Aureo 1.2.0 asked for access to notifications. This permission is gone, and
  the build stops if it ever comes back. Flora reads notifications by opening the notification panel, as before 1.2.0.

### Removed

- Answering a message straight from its notification. Flora answers in the app of the message instead.

## [1.2.0] - 2026-12-26

### Added

- **Chat:** attach PDF, Word, Excel, PowerPoint, OpenDocument, EPUB and more, up to 10 files; folders; answers of several models side
  by side; pictures made by your own providers; print or save as PDF.
- **Swift:** installs the Android app it built and looks at it; checks the whole project with its compilers after changes; your own
  automatic steps; a memory for each project; find and replace in all files; coloured code in the editor.
- **Flora:** reads and answers notifications; routines that start with charging, battery, headphones, Wi-Fi or a place; "Hey Flora",
  off by default; "Show Flora how" makes a routine from what you do once.
- **Source control:** failed GitHub Actions explained and fixed by Swift, issues handed to Swift, pull requests reviewed and merged,
  APK builds on GitHub with one tap, and GitLab for clone, pull, push and merge requests.
- **Learning and documents:** quiz questions come back after some days; words of made files can be changed by hand; own templates.
- **Memory:** "My files", in which chats look things up. Only facts that fit a request go to the model.
- **Terminal and Market:** sizes of all tools and a warning when space is short, "Update all", a copy of the Linux system, and browser
  sign-in for connections.
- **App:** automatic backups with a password, "Free up space", a notice about new versions, a crash log, Stop and Reply in
  notifications, widgets for Flora and routines, and a layout for tablets.

### Changed

- Commands in chats ask first by default. It can be changed under Behaviour.
- Aureo is left out of Google's automatic phone backup, because it could not be restored without its keys.
- Pages over a page stay readable on phones that cannot blur the background.

### Fixed

- The app closed on Android 7 when it wanted to show a notification.
- A message from work in the background could end the app.
- Commands that would delete a person's own files are recognised in more forms.
- Copies of finished builds stayed on the phone for good.

## [1.1.0] - 2026-12-26

### Added

- Swift builds with the technology you ask for: Android apps in Kotlin up to the finished APK, React with Vite, Next.js, Vue,
  Svelte, Angular, .NET 10, Flutter, React Native, desktop programs and more. Eight new skills and four new starters.
- Android apps, Flutter and REA in the Market. .NET is version 10 and Kotlin 2.2 now.
- REA (Reverse Engineer Anything): Swift can look inside apps, packages and web bundles you may examine, explain how a feature
  works and build a version of its own.
- Skills and rules that projects bring for Claude Code, Codex, Cursor, Gemini and Copilot are used.
- An APK Swift made opens from its card. Android asks before it installs.
- A button over the message box stops all commands that run in the background.

### Changed

- Swift no longer answers a request for an app with a web page.
- Compiled code is built or tested before Swift says that it is done.

### Fixed

- npm, Vite, Gradle, .NET and others failed for projects in the phone's shared storage, because links and programs do not work
  there. They run in a copy inside of Linux now.
- Pages of React, Angular, Flutter and similar projects were opened without their server, and faults were reported that were none.
- Stop reached only one of several helpers at work, and left builds in the background running.
- Work that Flora had stopped went on in the background, and commands that outlived the work could not be stopped.
- Commands left running by another conversation of a project were not shown.

## [1.0.0] - 2026-12-26

The first public release.

### Added

- **Aureo**, a chat for any OpenAI-compatible or Anthropic provider with your own key. There are 29 presets, and when one
  model fails the next one goes on. It searches the web, remembers facts, draws diagrams and charts, makes PDF, Word,
  Excel and PowerPoint files, and builds roadmaps with quizzes.
- **Swift**, a coding agent that works on real projects on the phone, with explorer, preview, source control, GitHub,
  46 skills and a design kit for websites.
- **Flora**, which operates the phone by voice or text in English and Hindi, with routines and clear limits.
- A terminal with Ubuntu, without root, and a market of languages and tools.
- The app's own voice in English and Hindi, which runs on the phone.
- Memory, backups, usage figures, light and dark themes, a widget and shortcuts.

[Unreleased]: https://github.com/mukeshjena/Aureo/compare/v1.2.2...HEAD
[1.2.2]: https://github.com/mukeshjena/Aureo/compare/v1.2.1...v1.2.2
[1.2.1]: https://github.com/mukeshjena/Aureo/compare/v1.2.0...v1.2.1
[1.2.0]: https://github.com/mukeshjena/Aureo/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/mukeshjena/Aureo/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/mukeshjena/Aureo/releases/tag/v1.0.0
