#!/bin/bash
# Runs a command of a project that lies in the phone's shared storage. Links and programs do not
# work there, so npm, Gradle and others fail. The command runs in a copy inside of Linux instead:
# sources go in before it, changes come back while it runs and after it. Packages and what
# compilers leave behind stay in the copy.
#   work PROGRAM ARGUMENTS...
SHIMS=/usr/local/lib/aureo/bin
SHARED=${AUREO_SHARED:-/storage/emulated/0}
COPIES=${AUREO_COPIES:-/root/.work}
PATH=$(printf %s "$PATH" | tr ':' '\n' | grep -vxF "$SHIMS" | paste -sd:)
export PATH
[ $# -gt 0 ] || { echo "usage: aureo work COMMAND" >&2; exit 2; }

real() { case "$1" in /sdcard|/sdcard/*) printf %s "$SHARED${1#/sdcard}" ;; *) printf %s "$1" ;; esac; }
here=$(real "$PWD")
case "$here/" in "$SHARED"/*) ;; *) exec "$@" ;; esac
# Nothing of the project is needed for these.
case " $* " in *" -g "*|*" --global "*|*" --version "*|*" -v "*) exec "$@" ;; esac
has_above() { local d=$here; while [ "$d" != "$SHARED" ] && [ -n "$d" ]; do [ -e "$d/$1" ] && return; d=${d%/*}; done; return 1; }
[ "$1 $2" != "node --check" ] || exec "$@"
case "$1" in node|deno|bun|tsx) has_above package.json || has_above deno.json || exec "$@" ;; esac

# The whole project goes along, so folders in it find each other.
from=$(real "${AUREO_PROJECT:-$here}")
case "$here/" in "$from"/*) ;; *) from=$here ;; esac
[ "$from" != "$SHARED" ] || { echo "Work in a folder of its own, not in $SHARED itself." >&2; exit 1; }
to=$COPIES${from#"$SHARED"}
mkdir -p "$to" || exit 1
command -v rsync >/dev/null || { bash -ec '. /usr/local/lib/aureo/lib; pkg rsync' >&2 || exit 1; }

# Folders like "build" are left out only beside the file that says who makes them.
made() {
  printf '%s\n' '- node_modules/' '- .git/' '- .gradle/' '- .kotlin/' '- .cxx/' '- .next/' '- .nuxt/' \
    '- .output/' '- .svelte-kit/' '- .angular/' '- .astro/' '- .expo/' '- .dart_tool/' '- .turbo/' '- .parcel-cache/' '- *.apk' '- *.aab'
  local d
  for d in "$from" "$to"; do
    (cd "$d" && find . \( -name node_modules -o -name .git -o -name .gradle \) -prune -o -type f \( -name 'build.gradle*' \
      -o -name pubspec.yaml -o -name Cargo.toml -o -name pom.xml -o -name '*.csproj' -o -name '*.fsproj' \) -print) 2>/dev/null
  done | sort -u | while IFS= read -r f; do
    f=${f#.}; d=${f%/*}
    d=$(printf %s "$d" | sed 's/[][*?\\]/\\&/g')
    case "$f" in
      */build.gradle*|*/pubspec.yaml) echo "- $d/build/" ;;
      */Cargo.toml|*/pom.xml) echo "- $d/target/" ;;
      *) echo "- $d/bin/"; echo "- $d/obj/" ;;
    esac
  done | sort -u
}
# Times in shared storage are kept to a second or two only.
copy() { rsync -rt --modify-window=2 --omit-dir-times --no-perms --chmod=ugo=rwX --exclude-from="$rules" "$@" 2>/dev/null; }
rules=$(mktemp) mark=$(mktemp)
made > "$rules"
# A file that another command in the copy is just making is not taken away.
copy --delete "$from/" "$to/" || copy "$from/" "$to/"
find "$to" \( -name node_modules -o -name .git \) -prune -o -type f -name gradlew -exec chmod +x {} + 2>/dev/null
list=$(mktemp)
touch "$mark"

# Files written in the copy since the last look go back; the same content is not written again.
back() {
  local next; next=$(mktemp)
  [ -n "$(find "$to" \( -name node_modules -o -name .git -o -name .gradle \) -prune -o -type f -newer "$mark" -print -quit 2>/dev/null)" ] ||
    { mv "$next" "$mark"; return; }
  [ "$1" = all ] && made > "$rules"
  (cd "$to" && rsync -rn --exclude-from="$rules" --out-format=%n ./ "$list.none/" 2>/dev/null) | grep -v '/$' > "$list"
  while IFS= read -r f; do
    [ "$to/$f" -nt "$mark" ] || continue
    cmp -s "$to/$f" "$from/$f" && continue
    # What was changed on both sides stays as the person or the agent has it.
    [ "$from/$f" -nt "$to/$f" ] && continue
    mkdir -p "$(dirname "$from/$f")"
    cp -p "$to/$f" "$from/$f" 2>/dev/null || cat "$to/$f" > "$from/$f"
  done < "$list"
  mv "$next" "$mark"
}
# Finished apps are what all of it is for, so they come out of the folders left behind.
apps() {
  find "$to" -name node_modules -prune -o -type f \( -name '*.apk' -o -name '*.aab' \) -path '*/outputs/*' -newer "$start" -print 2>/dev/null |
    while IFS= read -r f; do
      case "$f" in *androidTest*|*unaligned*|*/intermediates/*) continue ;; esac
      mkdir -p "$from/out" && cp "$f" "$from/out/" && echo "Ready: ${from}/out/${f##*/}"
    done
}
start=$(mktemp)
live() { while sleep 2; do back; copy --update "$from/" "$to/"; done; }
live </dev/null >/dev/null 2>&1 &
loop=$!
end() {
  trap - EXIT
  kill "$loop" 2>/dev/null; wait "$loop" 2>/dev/null
  back all; apps
  rm -rf "$rules" "$mark" "$list" "$list.none" "$start"
}
trap end EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP
cd "$to${here#"$from"}" 2>/dev/null || cd "$to" || exit 1
AUREO_PROJECT=$to "$@"
code=$?
exit $code
