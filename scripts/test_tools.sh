#!/usr/bin/env bash
# shellcheck disable=SC1091
# Tries the installers of assets/setup on a real ARM Ubuntu, as on a phone. For the CI: it changes the system.
# Projects lie on a disk without links and programs, as the shared storage of a phone is.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
export AUREO_SHARED=/storage/emulated/0 ANDROID_HOME=/opt/android
export PATH=/usr/local/lib/aureo/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin
mkdir -p /usr/local/lib/aureo/bin "$AUREO_SHARED"
sed -n '/^pub const LIB/,/^"#;/p' src/terminal/setup/tools.rs | sed '1s/.*r#"//; $d' > /usr/local/lib/aureo/lib
echo 'aureo() { :; }' >> /usr/local/lib/aureo/lib
install -m 755 assets/setup/work.sh /usr/local/lib/aureo/work
install -m 755 assets/setup/android-new.sh /usr/local/bin/android-new
printf 'APT::Install-Recommends "false";\nAPT::Get::Assume-Yes "true";\n' > /etc/apt/apt.conf.d/99aureo
if ! mountpoint -q "$AUREO_SHARED"; then
    truncate -s 3G /tmp/phone.img && mkfs.vfat -F 32 /tmp/phone.img >/dev/null
    mount -o loop,noexec,utf8 /tmp/phone.img "$AUREO_SHARED"
fi
add() { bash -ec ". /usr/local/lib/aureo/lib; . $ROOT/assets/setup/$1.sh"; }
shim() { bash "$ROOT/assets/setup/shims.sh"; }
place() { export AUREO_PROJECT=$AUREO_SHARED/Documents/$1; mkdir -p "$AUREO_PROJECT"; cd "$AUREO_PROJECT"; }
case "$1" in
web)
    shim npm npx node
    place "My Shop"
    ! ln -s a b 2>/dev/null || { echo "this disk knows links; the test would prove nothing"; exit 1; }
    npm create vite@latest . -- --template react-ts --no-interactive </dev/null
    [ -f src/App.tsx ]
    npm install
    [ ! -e node_modules ] && [ -f package-lock.json ]
    npm run build && ls dist/index.html
    npm run dev -- --port 5199 > /tmp/dev.log 2>&1 &
    for _ in $(seq 40); do curl -sf localhost:5199/src/App.tsx >/tmp/a && break; sleep 1; done
    sed -i 's/<h1>[^<]*/<h1>Changed while it runs/' src/App.tsx && grep -q 'Changed while' src/App.tsx
    sleep 7
    curl -sf localhost:5199/src/App.tsx | grep -q 'Changed while it runs'
    pkill -f 5199 || true; sleep 2
    rm src/App.css && sed -i '/App.css/d' src/App.tsx
    npm run build; [ ! -e src/App.css ]; grep -q 'Changed while' src/App.tsx
    echo "web: good" ;;
android)
    add android
    shim gradle
    place Tally
    android-new . "Tally & Co" com.example.tally
    time gradle assembleRelease --console=plain
    ls -la out; du -sh /opt/android /opt/gradle /root/.gradle; [ -f out/app-release.apk ]
    $ANDROID_HOME/bin/aapt2 dump badging out/app-release.apk | grep -E 'package:|application-label:|sdkVersion|launchable'
    echo "android: good" ;;
flutter)
    add flutter
    shim flutter dart
    place Trail
    flutter create --platforms=web,android --project-name trail .
    flutter analyze && flutter test
    flutter build web; ls build/web/index.html 2>/dev/null || ls /root/.work/Documents/Trail/build/web/index.html
    echo "flutter: good" ;;
rea)
    npm install -g --no-audit --no-fund rea-agents
    mkdir -p /tmp/seen && echo 'fetch("https://api.example.test/save",{method:"POST"})' > /tmp/seen/main.js && echo '{"name":"seen","main":"main.js"}' > /tmp/seen/package.json
    rea analyze-javascript-application /tmp/seen --detail complete --json > /tmp/seen.json; grep -q api.example.test /tmp/seen.json
    rea inspect-artifact "$ROOT/assets/android/lib/arm64-v8a/libtalloc.so" --json > /tmp/so.json; grep -q arm64 /tmp/so.json
    echo "rea: good" ;;
dotnet)
    bash -ec '. /usr/local/lib/aureo/lib; pkg dotnet-sdk-10.0'
    export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
    shim dotnet
    place Orders
    dotnet new blazor -n Orders -o . --interactivity Server
    dotnet build -c Release
    (dotnet run --urls http://localhost:5188 > /tmp/dn.log 2>&1 &)
    for _ in $(seq 60); do curl -sf localhost:5188 >/tmp/page && break; sleep 1; done
    grep -qi '<html' /tmp/page; [ ! -e obj ]
    add kotlin; echo 'fun main() = println("kotlin runs")' > /tmp/k.kt; kotlinc /tmp/k.kt -include-runtime -d /tmp/k.jar 2>/dev/null; java -jar /tmp/k.jar
    echo "dotnet: good" ;;
esac
