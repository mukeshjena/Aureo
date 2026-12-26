# Third-party notices

Aureo itself is licensed under the [GNU General Public License, version 3 or later](LICENSE). It contains and uses
work of others, which keeps its own licence. The full texts are in [`licenses/`](licenses).

## In the app

| Part | Licence | Where from |
| --- | --- | --- |
| PRoot (`libproot.so` and its loaders) | GPL-2.0-or-later, [text](licenses/GPL-2.0.txt) | [termux/proot](https://github.com/termux/proot) |
| talloc (`libtalloc.so`) | LGPL-3.0-or-later, [text](licenses/LGPL-3.0.txt) | [talloc.samba.org](https://talloc.samba.org) |
| libandroid-shmem | BSD-3-Clause, [text](licenses/libandroid-shmem-BSD-3-Clause.txt) | [termux/libandroid-shmem](https://github.com/termux/libandroid-shmem) |
| sherpa-onnx 1.13.8, with shortened copies of its `Tts.kt`, `KeywordSpotter.kt`, `OnlineStream.kt` and `OnlineRecognizer.kt` | Apache-2.0, [text](licenses/Apache-2.0.txt) | [k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) |
| Keyword model `sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01`, for "Hey Flora" | Apache-2.0, [text](licenses/Apache-2.0.txt) | [k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx/releases/tag/kws-models) |
| ONNX Runtime, inside sherpa-onnx | MIT, [text](licenses/ONNX-Runtime-MIT.txt) | [microsoft/onnxruntime](https://github.com/microsoft/onnxruntime) |
| eSpeak NG, inside sherpa-onnx | GPL-3.0-or-later, [text](LICENSE) | [espeak-ng/espeak-ng](https://github.com/espeak-ng/espeak-ng) |
| xterm.js | MIT, [text](licenses/xterm.js-MIT.txt) | [xtermjs/xterm.js](https://github.com/xtermjs/xterm.js) |
| Mermaid | MIT, [text](licenses/Mermaid-MIT.txt) | [mermaid-js/mermaid](https://github.com/mermaid-js/mermaid) |
| Chart.js | MIT, [text](licenses/Chart.js-MIT.txt) | [chartjs/Chart.js](https://github.com/chartjs/Chart.js) |
| Lucide icons, in the design kit | ISC and MIT, [text](assets/kit/ICONS-LICENSE.txt) | [lucide.dev](https://lucide.dev) |
| Inter, Source Serif 4, Archivo and JetBrains Mono, as smaller fonts under other names | OFL-1.1, [text](assets/python/fonts/LICENSE.txt) | their authors, named in the text |
| Dioxus | MIT, [text](licenses/Dioxus-MIT.txt), or Apache-2.0 | [DioxusLabs/dioxus](https://github.com/DioxusLabs/dioxus) |
| Kotlin standard library and AndroidX | Apache-2.0, [text](licenses/Apache-2.0.txt) | [Kotlin](https://github.com/JetBrains/kotlin), [AndroidX](https://github.com/androidx/androidx) |
| About 400 Rust packages | MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, CDLA-Permissive-2.0 and others; a few [MPL-2.0](licenses/MPL-2.0.txt) | `Cargo.lock` |

Every [release](https://github.com/mukeshjena/Aureo/releases) comes with `THIRD_PARTY_LICENSES.txt`, which names each
Rust package with its licence, address and text. `python scripts/licenses.py release/THIRD_PARTY_LICENSES.txt` writes
the same file.

## Fetched by the phone

These are not part of the app. The phone downloads them from their publishers when a function needs them.

| Part | Licence | Used for |
| --- | --- | --- |
| [Ubuntu Base](https://cdimage.ubuntu.com/ubuntu-base/) | Canonical's and each package's own | The terminal |
| [Android SDK](https://developer.android.com/studio/terms) and `aapt2`, [Gradle](https://gradle.org) | Google's SDK licence, which adding the tool accepts; Apache-2.0 | Building Android apps |
| [QEMU](https://www.qemu.org), from Ubuntu | GPL-2.0 | Runs `aapt2` on ARM |
| [Flutter](https://flutter.dev), [Kotlin](https://kotlinlang.org), [.NET](https://dotnet.microsoft.com) | BSD-3-Clause; Apache-2.0; MIT | Building apps with them |
| [REA](https://github.com/morluto/rea) | MIT | Looking inside software |
| [ZipVoice](https://github.com/k2-fsa/ZipVoice), distilled model | Apache-2.0 | The English voice |
| [Vocos](https://github.com/gemelo-ai/vocos) vocoder | MIT, [text](licenses/Vocos-MIT.txt) | The English voice |
| eSpeak NG data | GPL-3.0-or-later | The English voice |
| [Pocket TTS Hindi](https://huggingface.co/saryps-labs/pocket-tts-hindi) of Saryps Labs | CC-BY-4.0, [text](licenses/CC-BY-4.0.txt) | The Hindi voice; the phone changes the files so that sherpa-onnx can open them |

> [!NOTE]
> The ZipVoice model learned from the Emilia data set, which is published under CC BY-NC 4.0. Whoever wants to use the
> English voice commercially should clear this up first.

## Services

Weather comes from [Open-Meteo](https://open-meteo.com), coin prices from [CoinGecko](https://www.coingecko.com),
exchange rates from [ExchangeRate-API](https://www.exchangerate-api.com) and version numbers from
[endoflife.date](https://endoflife.date). The free tiers of Open-Meteo and CoinGecko are for non-commercial use.

## Source code of the GPL and LGPL parts

The programs from Termux are unmodified builds of its packages; only the names of the libraries they load were
changed. Their source and build recipes are in
[termux/termux-packages](https://github.com/termux/termux-packages) (`packages/proot`, `packages/libtalloc`). The
source of eSpeak NG as used by sherpa-onnx 1.13.8 is named in that version's
[`cmake/espeak-ng-for-piper.cmake`](https://github.com/k2-fsa/sherpa-onnx/blob/v1.13.8/cmake/espeak-ng-for-piper.cmake).
If one of these addresses stops working, open an issue and the source will be provided.

## Names and artwork

The Aureo name, logo and the marks of its areas were made for this project. The code licence lets you change and share
the app; if you publish a changed version, please give it a name, an icon and an app id of its own, so that nobody
mistakes it for this one. Names of model providers and services belong to their owners.
