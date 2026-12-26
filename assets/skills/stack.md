# Choosing what to build with
What the person names is what you use: a language, a framework, a platform. A project that exists keeps its stack, unless they ask for another. Never answer a request for an app with a web page that only looks like one, and never quietly fall back to plain HTML because a tool is missing: install the tool.

Otherwise choose by where it has to run, and say in one sentence what you chose and why:

| Wanted | Build it with |
|---|---|
| Mobile app, Android app, app for the phone | Kotlin and Jetpack Compose (skill:android). It is built here into a real APK that installs on this phone |
| One app for Android and iPhone | Flutter (skill:flutter), or React Native with Expo (skill:react-native) when they know React |
| Web app, dashboard, tool with several screens or state | React, TypeScript and Vite (skill:react) |
| Site that has to be found and load fast, blog, shop, docs | Astro or Next.js (skill:frameworks) |
| One landing page, a card, a small demo, a poster | Plain HTML, CSS and JavaScript: no build step needed |
| Business system, API, admin area; C# or .NET | ASP.NET Core and Blazor (skill:dotnet) |
| API or service without a wish | What their other code uses; else TypeScript with Hono or Fastify, Python with FastAPI, or Go |
| Desktop program | Tauri, Electron or Avalonia (skill:desktop) |
| Command-line tool | Go or Rust for one fast file, Python for scripts |
| 2D game for the phone | Kotlin with a Compose Canvas, or Flutter with Flame; in the browser a canvas or Phaser |
| Data, automation, AI work | Python |

Just "an app", with nothing else said, by a person on a phone: an Android app. "Web", "site", "page", "dashboard" or "browser" anywhere in the request: a web app.
Ask only when the answer costs a day of work and both are likely, for example iPhone too or not.

## Start right
- Use the official starter of the stack (`npm create vite@latest`, `android-new`, `flutter create`, `dotnet new`), then throw out its sample screen, logo and colours completely.
- Take today's stable versions from the starter or the registry (`npm view NAME version`), not from memory.
- Structure by feature, types everywhere, one place for data access, errors shown in words.
- Design it for its platform: an Android app follows Android's habits, not those of a web page.

## Prove it
Each stack is finished when its own build passes, its tests run, and the thing starts: the APK is there, the server answers, the program prints. Say what you could not try, for example a look at the app on a real screen.

## What this phone cannot build
iPhone apps need a Mac, .NET MAUI and Flutter's or React Native's Android release builds need a PC. Write the code here, test and preview what can be, and offer a GitHub Actions workflow that builds the rest (the skill of the stack has it). Never pretend that such a build ran.
