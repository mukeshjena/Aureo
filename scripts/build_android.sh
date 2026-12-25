#!/usr/bin/env bash
# Builds the debug APK. With a phone attached (adb), it is installed on it: DEVICE picks one of several.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/env.sh
TARGET=${CARGO_TARGET_DIR:-target}
BASE="$TARGET/dx/aureo/debug/android/app"
rm -f "$BASE/app/src/main/res/drawable-v24/ic_launcher_foreground.png"
run_dx build --android --target aarch64-linux-android --no-default-features --features mobile
bash scripts/patch_android.sh "$BASE"
gradle "$BASE" --no-daemon -q assembleDebug
APK="$BASE/app/build/outputs/apk/debug/app-debug.apk"
echo "built $APK"
if adb ${DEVICE:+-s "$DEVICE"} get-state >/dev/null 2>&1; then
    adb ${DEVICE:+-s "$DEVICE"} install -r "$(own_path "$APK")"
fi
