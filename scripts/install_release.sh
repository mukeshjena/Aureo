#!/usr/bin/env bash
# Fetches a release from GitHub, checks its SHA-256 and installs it on the phone attached with adb.
#   bash scripts/install_release.sh           the newest release
#   bash scripts/install_release.sh v1.0.0    a certain one
#   DEVICE    picks one of several phones
#   REPLACE   app id of another app that is uninstalled once the new one is in place, WITH ALL ITS DATA
set -euo pipefail
TAG=${1:-}
REPO=${AUREO_REPO:-mukeshjena/Aureo}
APP=com.aureo.ai
ADB=${ADB:-$(command -v adb || true)}
[ -n "$ADB" ] || { echo "error: adb is not in PATH; it is in platform-tools of the Android SDK" >&2; exit 1; }
phone() { "$ADB" ${DEVICE:+-s "$DEVICE"} "$@"; }
[ "$(phone get-state 2>/dev/null)" = device ] || { echo "error: no phone found, see: adb devices" >&2; exit 1; }

OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT
gh release download ${TAG:+"$TAG"} --repo "$REPO" --pattern '*.apk' --pattern SHA256SUMS.txt --dir "$OUT"
cd "$OUT"
grep -F .apk SHA256SUMS.txt | sha256sum -c -
phone install -r "$(ls ./*.apk)"
phone shell dumpsys package "$APP" | grep -m1 versionName
if [ -n "${REPLACE:-}" ] && [ "$REPLACE" != "$APP" ]; then phone uninstall "$REPLACE"; fi
