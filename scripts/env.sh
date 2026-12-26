# Finds the Android tools on Linux, macOS and Windows (Git Bash). To be sourced.
#   ANDROID_HOME      the Android SDK, when it is not in its usual place
#   JAVA_HOME         a JDK 17 or newer, when it is not the one of Android Studio
#   ANDROID_NDK_HOME  the NDK; without it the newest installed one is taken
case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) AUREO_WINDOWS=1 ;;
    *) AUREO_WINDOWS= ;;
esac

unix_path() { if [ -n "$AUREO_WINDOWS" ]; then cygpath -u "$1"; else printf '%s' "$1"; fi; }
own_path() { if [ -n "$AUREO_WINDOWS" ]; then cygpath -m "$1"; else printf '%s' "$1"; fi; }
first_dir() { local d; for d in "$@"; do if [ -n "$d" ] && [ -d "$d" ]; then printf '%s' "$d"; return; fi; done; }
need() { [ -n "$2" ] || { echo "error: $1 was not found; set $3" >&2; exit 1; }; }

SDK=$(first_dir "${ANDROID_HOME:+$(unix_path "$ANDROID_HOME")}" "${ANDROID_SDK_ROOT:+$(unix_path "$ANDROID_SDK_ROOT")}" \
    "${LOCALAPPDATA:+$(unix_path "$LOCALAPPDATA")/Android/Sdk}" "$HOME/Library/Android/sdk" "$HOME/Android/Sdk")
need "the Android SDK" "$SDK" ANDROID_HOME
JDK=$(first_dir "${JAVA_HOME:+$(unix_path "$JAVA_HOME")}" "/c/Program Files/Android/Android Studio/jbr" \
    "/Applications/Android Studio.app/Contents/jbr/Contents/Home" "/opt/android-studio/jbr")
need "a JDK" "$JDK" JAVA_HOME
NDK=$(first_dir "${ANDROID_NDK_HOME:+$(unix_path "$ANDROID_NDK_HOME")}" "$(ls -d "$SDK"/ndk/*/ 2>/dev/null | sort -V | tail -1)")
NDK=${NDK%/}
need "the Android NDK" "$NDK" ANDROID_NDK_HOME
TOOLS=$(ls -d "$SDK"/build-tools/*/ 2>/dev/null | sort -V | tail -1)
TOOLS=${TOOLS%/}
need "the Android build tools" "$TOOLS" ANDROID_HOME

export ANDROID_HOME="$(own_path "$SDK")" ANDROID_NDK_HOME="$(own_path "$NDK")" JAVA_HOME="$(own_path "$JDK")"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export PATH="$JDK/bin:$SDK/platform-tools:$PATH"

# Python 3 is called python3 on most systems, but on Windows that name is only a placeholder.
if ! python -c "import sys; sys.exit(sys.version_info < (3, 9))" >/dev/null 2>&1; then python() { python3 "$@"; }; fi

# The tools of the SDK have other endings on Windows.
sdk_tool() {
    local name=$1 end; shift
    for end in "" .exe .bat; do
        if [ -f "$TOOLS/$name$end" ]; then "$TOOLS/$name$end" "$@"; return; fi
    done
    echo "error: $name is not in $TOOLS" >&2; return 1
}

# dx 0.7.12 calls Dioxus 0.7.10 incompatible, although no newer 0.7 of the library exists and the two
# work together. This leaves that one message out; everything else is shown, and errors still count.
run_dx() {
    (set -o pipefail; dx "$@" 2>&1 | sed -u '/dx and dioxus versions are incompatible/,/dioxus versions:/d')
}

# Runs Gradle in the Android project given first.
gradle_once() {
    local dir=$1; shift
    (cd "$dir" && if [ -n "$AUREO_WINDOWS" ]; then ./gradlew.bat "$@"; else chmod +x gradlew && ./gradlew "$@"; fi)
}

# The library server sometimes answers "too many requests". What was fetched stays, so a later try gets further.
gradle() {
    local log try
    log=$(mktemp)
    for try in 1 2 3 4; do
        if (set -o pipefail; gradle_once "$@" 2>&1 | tee "$log"); then return 0; fi
        [ "$try" -lt 4 ] && grep -qE 'status code (429|5[0-9][0-9])|Read timed out|Connection reset' "$log" || return 1
        echo "The library server is busy. Next try in $((try * 60)) seconds." >&2
        sleep $((try * 60))
    done
}
