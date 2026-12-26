# Architecture

Aureo is one Rust program. [Dioxus](https://dioxuslabs.com) draws its interface in Android's WebView, and a set of
Kotlin files gives it what only Android can: the accessibility service, background services, dialogs, widgets and the
voice. The same code also opens as a desktop window for development.

```mermaid
flowchart LR
    ui["ui: screens and parts"] --> state["state: app state, streaming"]
    state --> services["services: backup, usage, export"]
    services --> providers["providers: API adapters"]
    services --> storage["storage: SQLite"]
    providers --> domain["domain: core types"]
    storage --> domain
    state --> platform["platform: Android or desktop"]
    platform -- JNI --> kotlin["assets/android: Kotlin"]
```

Dependencies point one way, from the interface to the core types.

## Folders in `src/`

| Folder | What it does |
| --- | --- |
| `ui` | All screens and components |
| `state` | App state, navigation, streaming, drafts |
| `services` | Backup, export, usage, model checks, summaries |
| `providers` | OpenAI-compatible and Anthropic adapters, error classes, thinking levels |
| `failover` | Which model is tried next, and how long a failed one rests |
| `storage` | One SQLite database with versioned migrations and repositories |
| `domain`, `identity` | Core types; the hashed owner of the data |
| `config` | Loads `aureo.toml` and `providers.toml`; all texts of the app are in `config/words` |
| `agent` | Swift, the coding agent: loop, tools, skills, background jobs, design kit, checks |
| `pilot` | Flora: commands, conversation, safety gate, routines |
| `terminal` | The Linux on the phone, sessions, tool installation, local site server |
| `git` | Git, GitHub (`hub`: Actions, issues, pull requests) and GitLab |
| `mcp` | Connections to MCP servers |
| `online` | Web search and live data |
| `markdown` | Markdown, highlighting, maths, diagrams, charts, sandboxed pages |
| `made`, `learn` | Files made in a chat with their viewers; roadmaps and quizzes |
| `memory` | Learning and keeping facts |
| `platform` | What differs between Android (through JNI) and a computer |

## Names

The people who use the app see **Aureo**, **Swift** and **Flora**. In the code these areas are called `chat`, `code` (or
`agent`) and `pilot`.

## How things work

**A reply.** `state` asks `failover` for the first model that is not resting, the adapter in `providers` streams the
answer, and `markdown` renders it while it grows. When the model fails, the error is put into a class (quota, rate limit,
size, wrong key and so on), and the next model may go on in the middle of the text. The person sees a notice; the model
never does.

**Actions of the model.** A model asks for an action with a text tag such as `<aureo:run>` and not through a provider's
tool calling. This way any text model can work as an agent. Common other tool formats are understood too.

**Messages are a tree.** Each one knows its parent. Versions of a reply, forks and rewinds need nothing else, and
nothing is lost.

**Flora** reads the screen through the accessibility service as a numbered list. The model picks the next step, a gate in
`pilot` checks it against the rules in [PERMISSIONS.md](PERMISSIONS.md#what-flora-never-does), and Kotlin carries it out.

**What starts Flora by itself** is Kotlin in `assets/android/pilot`: `PilotWatch.kt` for power, headphones, Wi-Fi and places,
`PilotCall.kt` for "Hey Flora", `PilotInbox.kt` for notifications and `PilotLesson.kt` for watching.

**The terminal** is an Ubuntu base system that runs through [PRoot](https://github.com/termux/proot), without root.
Android only starts programs that came with an app, so PRoot is packed as `lib*.so` files.

**Projects in shared storage** cannot hold links or programs, which npm, Gradle and others need. `usr/local/lib/aureo/bin`
comes first in the path and holds a small starter for each such tool. It calls `assets/setup/work.sh`, which copies the
sources into Linux, runs the tool there, and brings changes back every two seconds and at the end. Folders of packages and
builds are left out.

**Which technology.** `agent/context/skills/fit.rs` hands over the know-how for a request: a named stack brings its own skill,
an app without one the skill `stack`. Pages of projects that are built (`is_built` in `agent/files/pages.rs`) are never opened
as plain files, because their raw source would only show faults that are none.

**What runs inside an answer** (diagrams, charts, small programs) sits in a sandboxed frame without network access.
Raw HTML of a model is never inserted into the app.

## The Android project

`dx` generates the Android project new on each build. The scripts then add the parts from
[`assets/android`](../assets/android/README.md):

| Script | Adds |
| --- | --- |
| `patch_android.sh` | Manifest, activity, services, Flora, native programs, icons; it calls the others |
| `patch_reach.py` | Sharing into the app, marked text, shortcuts, the widgets |
| `patch_voice.py` | The speech library, the voice service and the model for "Hey Flora" |
| `patch_splash.py` | The opening animation |
| `make_icons.py` | Launcher icons in all sizes |

## Tools of the terminal

`assets/setup` holds the installers that are more than one line, and `android-new.sh`, the start of a Kotlin app. Google builds
`aapt2` only for PCs, so on ARM it runs through QEMU. The [Tools workflow](../.github/workflows/tools.yml) tries all of them on
an ARM Ubuntu, with the projects on a disk that knows neither links nor programs, as on a phone.

## Settings of the program

`aureo.toml` holds limits, timeouts and thinking levels. `providers.toml` holds the provider presets with their sign-in
style, thinking parameters and error rules. A new provider with an OpenAI-compatible or Anthropic API usually needs only
an entry there.
