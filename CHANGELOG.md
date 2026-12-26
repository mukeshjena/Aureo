# Changelog

All changes that people notice are written here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), the versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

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

[Unreleased]: https://github.com/mukeshjena/Aureo/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/mukeshjena/Aureo/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/mukeshjena/Aureo/releases/tag/v1.0.0
