<div align="center">

<img src="assets/img/icon.png" width="112" alt="">

# Aureo

**An assistant for Android that chats, writes code and operates your phone, with the AI provider of your choice.**

[![Release](https://img.shields.io/github/v/release/mukeshjena/Aureo?label=release&color=7c5cff)](https://github.com/mukeshjena/Aureo/releases/latest)
[![CI](https://github.com/mukeshjena/Aureo/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/mukeshjena/Aureo/actions/workflows/ci.yml)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)
[![Android 7+](https://img.shields.io/badge/Android-7%2B-3ddc84)](#install)

[**Download the APK**](https://github.com/mukeshjena/Aureo/releases/latest) ·
[Features](docs/FEATURES.md) · [Build it yourself](docs/BUILDING.md) · [Privacy](PRIVACY.md) ·
[Contribute](CONTRIBUTING.md)

<img src="docs/aureo.gif" width="300" alt="A tour of the app: a chat with a chart, Swift building a website, Flora, the terminal, the market and the light theme">

<sub>A tour in one minute, also as a [video](docs/aureo.mp4)</sub>

</div>

## What it is

You bring an API key of any OpenAI-compatible or Anthropic provider. There is no account, no subscription and no server
in between: your messages go from your phone to the provider you chose, and everything else stays on the phone.

## Three areas

<table>
<tr>
<td width="33%" valign="top">
<img src="assets/img/chat-icon.png" width="48" alt=""><br>
<b>Aureo</b> is the chat. It reads your documents, searches the web, remembers what matters, compares models, draws and makes
PDF, Word, Excel and PowerPoint files.
</td>
<td width="33%" valign="top">
<img src="assets/img/code-icon.png" width="48" alt=""><br>
<b>Swift</b> is a coding agent. It builds Android apps, React, .NET, Flutter, websites and more on the phone, with explorer,
preview, terminal and Git, and builds and tests its work before it says it is done.
</td>
<td width="33%" valign="top">
<img src="assets/img/pilot-icon.png" width="48" alt=""><br>
<b>Flora</b> operates the phone. Say or type what you want, in English or Hindi: open apps, set alarms, play music, send a
message, tell you what you missed, or run a routine when you come home.
</td>
</tr>
</table>

## Highlights

- **29 providers ready to pick**, among them OpenAI, Anthropic, Gemini, OpenRouter, DeepSeek, Mistral, Groq and Ollama
  Cloud, and any other address with the same API
- **When a model fails, the next one goes on**, even in the middle of a reply
- **Any stack, not only web pages**: Kotlin apps become an APK you tap to install; React with Vite, Next.js, .NET 10, Go,
  Rust and Python run on the phone; Flutter and React Native with a web preview
- **It sees what it built**: Swift opens the finished Android app or page, looks at it and repairs it
- **REA built in** to look inside apps you may examine and learn how a feature works
- **A real Linux terminal**, without root, with a market of languages and tools
- **Web search without a key**, and live weather, exchange rates and versions
- **A voice of its own** in English and Hindi that runs on the phone
- **Source control** with commits, branches, pull requests and reviews, issues and failed GitHub Actions that Swift fixes; GitLab too
- **Connections** to other services over MCP, with browser sign-in
- **Encrypted backups** that run by themselves
- **Small and native in feel**: about 24 MB, light and dark, no tracking

The [feature list](docs/FEATURES.md) has everything, including the known limits.

## Screenshots

<p align="center">
<img src="docs/screenshots/chat.webp" width="23%" alt="Aureo answers with a chart and a table">
<img src="docs/screenshots/swift.webp" width="23%" alt="Swift has built a website and tested it">
<img src="docs/screenshots/preview.webp" width="23%" alt="Preview of the website Swift built">
<img src="docs/screenshots/flora.webp" width="23%" alt="Flora waits for a request">
</p>
<p align="center">
<img src="docs/screenshots/chat-light.webp" width="23%" alt="A diagram in the light theme">
<img src="docs/screenshots/terminal.webp" width="23%" alt="Ubuntu in the terminal">
<img src="docs/screenshots/market.webp" width="23%" alt="The market of skills, connections and tools">
<img src="docs/screenshots/review.webp" width="23%" alt="Reviewing changed files">
</p>

<p align="center"><sub>Taken on a phone, with example questions and answers.</sub></p>

## Install

You need Android 7 or later on a 64-bit ARM phone, which almost every phone since 2017 is.

1. Download `Aureo-….apk` from the [latest release](https://github.com/mukeshjena/Aureo/releases/latest) on your phone.
2. Open it, and allow your browser to install apps when Android asks.
3. Start Aureo and add a provider: pick one, paste your key, choose the models.

Google Play Protect may warn about an app it does not know. Each release lists the SHA-256 of its files, and
[SECURITY.md](SECURITY.md#is-my-download-genuine) tells how to check them. A new version installs over the old one and
keeps your chats.

> [!IMPORTANT]
> Your data is only on your phone. Uninstalling the app deletes chats and keys, so save a backup first under
> Settings > Data controls, or switch on the automatic one.

### Flora and payment apps

Flora needs the accessibility service, which you turn on yourself. Many payment apps refuse to open while such a service
is on. [PERMISSIONS.md](docs/PERMISSIONS.md#payment-and-banking-apps) shows how Aureo can turn it on only while a task
runs.

## Privacy and safety

- Keys are encrypted with the Android Keystore and are never part of a backup.
- Flora never fills in passwords, PINs or codes and never takes the last step of a payment. It asks before calls,
  messages, installing and deleting.
- Swift can ask before each change, plan first, or work alone within limits.

More in [PRIVACY.md](PRIVACY.md) and [PERMISSIONS.md](docs/PERMISSIONS.md).

## Build it yourself

```sh
git clone https://github.com/mukeshjena/Aureo.git
cd Aureo
cargo run                           # on your computer, for development
bash scripts/build_android.sh       # on an attached phone
```

Aureo is written in Rust with [Dioxus](https://dioxuslabs.com), and in Kotlin for what only Android can do.
[BUILDING.md](docs/BUILDING.md) lists what to install, [ARCHITECTURE.md](docs/ARCHITECTURE.md) explains the code and
[RELEASING.md](docs/RELEASING.md) how a new version is published.

## Contributing

Fault reports, ideas and pull requests are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md). Please report security
problems [privately](SECURITY.md).

## Licence

Copyright © 2026 Mukesh Jena

Aureo is free software under the [GNU General Public License, version 3 or later](LICENSE). It comes without any
warranty. It builds on the work of many others, who are named with their licences in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
