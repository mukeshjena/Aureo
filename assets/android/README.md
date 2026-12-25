# The Android side of Aureo

`dx` generates the Android project; the scripts in `scripts/` add these parts to it on every build.

| Folder | What | Added by |
| --- | --- | --- |
| `files/` | Opening, sharing and saving made files, and drawing PDF pages | `patch_android.sh` |
| `lib/` | Native programs of the phone's Linux, for arm64-v8a and x86_64 | `patch_android.sh` |
| `pilot/` | Flora (`Pilot*.kt`), looking at pages unseen (`AureoEye*.kt`), the voice (`AureoVoice*.kt`) | `patch_android.sh`, `patch_voice.py` |
| `reach/` | Sharing into the app, marked text, shortcuts and the widget | `patch_reach.py` |
| `splash/` | The opening animation: the crescent draws itself while the app loads | `patch_splash.py` |
| `voice/` | Voice samples and what the speech library and the Hindi model need | `patch_voice.py` |

# Native programs of the phone's Linux

`scripts/patch_android.sh` packs these into the APK, for the processor it is built for. Android
only lets an app start programs that came with it, so they are stored as `lib*.so`.

They are the unmodified builds of the Termux project (https://github.com/termux/termux-packages);
only the names of the libraries they load were changed.

| File | Project | Licence |
| --- | --- | --- |
| `libproot.so`, `libproot-loader.so`, `libproot-loader32.so` | PRoot, https://github.com/termux/proot | GPL-2.0-or-later |
| `libtalloc.so` | talloc, https://talloc.samba.org | LGPL-3.0-or-later |
| `libandroid-shmem.so` | https://github.com/termux/libandroid-shmem | BSD-3-Clause |

They run as separate programs. The Linux itself (Ubuntu base) is downloaded from
https://cdimage.ubuntu.com when the user sets it up, and checked against its SHA-256.

# The Aureo voice

`scripts/patch_voice.py` adds the speech library to the app and `AureoVoice*.kt` (in `pilot`) uses it.
It speaks English and Hindi, each with a model of its own. `voice/aureo.wav` is the sample the English voice is
made from; its words stand in `AureoVoiceEngine.kt`. `voice/hindi.wav` is the sample for Hindi.

The voice needs arm64-v8a and 5 GB of memory (`LEAST_MEMORY`); other phones read with their own voice.
English is about 185 MB. Hindi is about 240 MB and is fetched when Hindi is first spoken.

| What | Project | Licence | How it gets there |
| --- | --- | --- | --- |
| `libsherpa-onnx-jni.so` 1.13.8 | sherpa-onnx, https://github.com/k2-fsa/sherpa-onnx | Apache-2.0 | fetched when the app is built, checked by SHA-256 |
| inside it: ONNX Runtime | https://github.com/microsoft/onnxruntime | MIT | part of the library |
| inside it: espeak-ng | https://github.com/espeak-ng/espeak-ng | GPL-3.0-or-later | part of the library |
| `voice/SherpaTts.kt` | shortened from sherpa-onnx's `Tts.kt` | Apache-2.0 | in the app |
| espeak-ng data (English) | https://github.com/espeak-ng/espeak-ng | GPL-3.0-or-later | fetched by the phone |
| ZipVoice distill model | https://github.com/k2-fsa/ZipVoice | Apache-2.0; it learned from the Emilia data, which is CC BY-NC 4.0 | fetched by the phone |
| Vocos vocoder, 24 kHz | https://github.com/gemelo-ai/vocos | MIT | fetched by the phone |
| Pocket TTS Hindi of Saryps Labs, adapted | https://huggingface.co/saryps-labs/pocket-tts-hindi | CC-BY-4.0 | fetched by the phone |

The Hindi files do not open in the speech library as they are. The phone turns them into ones that do with
`voice/hindi-decoder.patch`, `hindi-encoder.patch` and `hindi-main.patch`; `hindi-vocab.json` and
`hindi-scores.json` hold the model's word pieces.

Version 1.13.8 is needed: later ones (2.x) leave espeak-ng out and lose words. The files the phone
fetches are listed with their addresses and SHA-256 sums in `AureoVoiceFiles.kt`.
