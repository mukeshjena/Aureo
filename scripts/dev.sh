#!/usr/bin/env bash
# Safe device helpers: every input is refused unless Aureo is the foreground app,
# so the phone's owner can use other apps without interference.
export MSYS_NO_PATHCONV=1
ADB="${ADB:-$(command -v adb || echo adb)}"
DEV="${DEVICE:?set DEVICE to the serial shown by adb devices}"
PKG=com.aureo.ai

foreground_is_aureo() {
  "$ADB" -s "$DEV" shell "dumpsys activity activities | grep topResumedActivity" | grep -q "$PKG"
}

guarded() {
  if foreground_is_aureo; then "$@"; else echo "refused: Aureo is not in the foreground" >&2; return 1; fi
}

tap()   { guarded "$ADB" -s "$DEV" shell input tap "$1" "$2"; }
text()  { guarded "$ADB" -s "$DEV" shell input text "$1"; }
key()   { guarded "$ADB" -s "$DEV" shell input keyevent "$1"; }
shot()  { guarded "$ADB" -s "$DEV" exec-out screencap -p > "$1"; }
