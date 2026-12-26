#!/bin/bash
# Programs that need links or start programs of their own go through "work", so they also run for
# projects in the phone's shared storage. Made anew whenever something was added or removed.
NAMES="node npm npx pnpm yarn bun deno vite ng nest tsc tsx eslint wrangler vercel netlify firebase cargo gradle mvn dotnet flutter dart"
D=/usr/local/lib/aureo/bin
mkdir -p "$D"
for n in $NAMES; do
  found=
  for at in /root/.cargo/bin /usr/local/bin /usr/bin; do [ -e "$at/$n" ] && found=1; done
  if [ -n "$found" ]; then
    printf '#!/bin/bash\nexec /usr/local/lib/aureo/work %s "$@"\n' "$n" > "$D/$n" && chmod 755 "$D/$n"
  else rm -f "$D/$n"; fi
done
