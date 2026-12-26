# Building

The scripts run on Linux, macOS and Windows (in Git Bash).

## What you need

| | |
| --- | --- |
| Rust | 1.100 or newer, with `rustup target add aarch64-linux-android` |
| Dioxus CLI | 0.7.12: `cargo install dioxus-cli --version 0.7.12 --locked`, or its [ready build](https://github.com/DioxusLabs/dioxus/releases/tag/v0.7.12) |
| Android SDK | platform 34 and build tools; [Android Studio](https://developer.android.com/studio) brings both |
| Android NDK | 28.2.13676358 |
| JDK | 17 or newer |
| Python | 3.9 or newer, with `pip install -r scripts/requirements.txt` |

The tools are found by themselves in their usual places. Otherwise set `ANDROID_HOME`, `ANDROID_NDK_HOME` and
`JAVA_HOME`.

If you call `dx` yourself, it says that its version and that of Dioxus are incompatible. This pair works, and there is no
newer 0.7 of the library; the message can be ignored. The scripts leave it out.

## On a computer

Most work does not need a phone:

```sh
cargo run
cargo test
cargo clippy --all-targets -- -D warnings
```

On Linux the window needs some libraries, on Ubuntu:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev
```

No provider at hand? `python scripts/mock_provider.py` starts a small server that answers like one, with errors on
request. Add it in the app as a custom provider.

## On a phone

1. Turn on developer options and USB or wireless debugging, and connect the phone with `adb`.
2. `bash scripts/build_android.sh` builds a debug version and installs it. With several phones, set `DEVICE` to the serial
   that `adb devices` shows.

The first build also fetches the speech library (37 MB) and the small model for "Hey Flora", and checks their SHA-256.

A debug version and a release have different signatures, so Android does not install one over the other.

## A release build

```sh
bash scripts/release_android.sh
```

This writes the APK, the AAB, their check sums and the licences of all packages into `release/`. Without a signing key it
makes a test key. Such an app runs well, but cannot update an official one. The variables for a key of your own stand at
the top of the script.

Please change the app id in `Dioxus.toml`, the name and the icon before you publish a version of your own.

## Scripts

| Script | What for |
| --- | --- |
| `build_android.sh`, `release_android.sh` | Debug and release builds |
| `install_release.sh` | Installs a release from GitHub on the attached phone |
| `dev.sh` | Helpers for `adb` that act only while Aureo is in the foreground |
| `test_tools.sh` | Tries the installers of the terminal on ARM Linux; made for the CI, it changes the system |
| `licenses.py` | Licences of all Rust packages |
| `mock_provider.py`, `mock_agent.py` | Local servers that act like a model |
| `make_logo.py`, `make_marks.py`, `make_places.py`, `make_moves.py` | Make the logo, marks and animations from their artwork |
