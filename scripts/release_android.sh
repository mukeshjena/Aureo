#!/usr/bin/env bash
# Builds the signed release into release/: Aureo-VERSION.apk, Aureo-VERSION.aab, THIRD_PARTY_LICENSES.txt
# and SHA256SUMS.txt.
#   AUREO_KEYSTORE, AUREO_KEYSTORE_PASSWORD, AUREO_KEY_ALIAS  the signing key, which is never part of
#       the repository. Without one a test key is made: such an app cannot update an official one.
#   AUREO_LTO    thin (default) or off, which compiles faster
#   SKIP_BUILD=1 only signs what was built last
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/env.sh
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
TARGET=${CARGO_TARGET_DIR:-target}
BASE="$TARGET/dx/aureo/release/android/app"
OUT=release
# Fat LTO makes the NDK linker mangle backslash paths on Windows.
export CARGO_PROFILE_RELEASE_LTO=${AUREO_LTO:-thin}
export RUSTFLAGS="-C link-arg=-Wl,--pack-dyn-relocs=android -C link-arg=-Wl,--icf=all"

if [ -z "${SKIP_BUILD:-}" ]; then
    rm -f "$BASE/app/src/main/res/drawable-v24/ic_launcher_foreground.png"
    # dx leaves files of earlier builds here, and they would end up in the APK.
    rm -rf "$BASE/app/src/main/assets" "$BASE/app/src/main/jniLibs" "$BASE/app/build/outputs"
    # dx may fail in its own packing, which is done again below, but not in compiling.
    run_dx bundle --android --release --target aarch64-linux-android --no-default-features --features mobile || true
    [ -n "$(find "$BASE/app/src/main/jniLibs" -name libmain.so 2>/dev/null)" ] || { echo "error: the app was not compiled" >&2; exit 1; }
    bash scripts/patch_android.sh "$BASE"
    gradle "$BASE" --no-daemon -q assembleRelease bundleRelease \
        -x lintVitalAnalyzeRelease -x lintVitalReportRelease -x lintVitalRelease
fi

if [ -z "${AUREO_KEYSTORE:-}" ]; then
    echo "note: no signing key is set (AUREO_KEYSTORE), so a test key is used"
    AUREO_KEYSTORE="$TARGET/aureo-test.jks" AUREO_KEYSTORE_PASSWORD=aureo-test AUREO_KEY_ALIAS=aureo
    [ -f "$AUREO_KEYSTORE" ] || keytool -genkeypair -keystore "$(own_path "$AUREO_KEYSTORE")" -storepass "$AUREO_KEYSTORE_PASSWORD" \
        -alias "$AUREO_KEY_ALIAS" -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=Aureo test build" 2>/dev/null
fi
export AUREO_KEYSTORE_PASSWORD
KEYS=$(own_path "$AUREO_KEYSTORE")
APK="$OUT/Aureo-$VERSION.apk" AAB="$OUT/Aureo-$VERSION.aab"
mkdir -p "$OUT"
rm -f "$APK" "$AAB"
sdk_tool zipalign -f -p 4 "$BASE/app/build/outputs/apk/release/app-release-unsigned.apk" "$OUT/aligned.apk"
sdk_tool apksigner sign --ks "$KEYS" --ks-key-alias "${AUREO_KEY_ALIAS:-aureo}" --v4-signing-enabled false \
    --ks-pass env:AUREO_KEYSTORE_PASSWORD --key-pass env:AUREO_KEYSTORE_PASSWORD --out "$APK" "$OUT/aligned.apk"
rm -f "$OUT/aligned.apk"
cp "$BASE/app/build/outputs/bundle/release/app-release.aab" "$AAB"
jarsigner -keystore "$KEYS" -storepass:env AUREO_KEYSTORE_PASSWORD -keypass:env AUREO_KEYSTORE_PASSWORD "$AAB" "${AUREO_KEY_ALIAS:-aureo}" >/dev/null

# What is handed out must be whole: signed, with the program and the speech library in it.
sdk_tool apksigner verify "$APK"
for part in libmain.so libsherpa-onnx-jni.so libproot.so; do
    unzip -l "$APK" | grep -q "lib/arm64-v8a/$part" || { echo "error: $part is missing in the APK" >&2; exit 1; }
done
python scripts/licenses.py "$OUT/THIRD_PARTY_LICENSES.txt"
(cd "$OUT" && sha256sum "$(basename "$APK")" "$(basename "$AAB")" >SHA256SUMS.txt && cat SHA256SUMS.txt)
