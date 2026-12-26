# Flutter's stable branch, which fetches the engine for this processor by itself.
pkg git unzip xz-utils curl rsync
[ -d /opt/flutter/bin ] || git clone --depth 1 -b stable https://github.com/flutter/flutter.git /opt/flutter
/opt/flutter/bin/flutter config --no-analytics --enable-web >/dev/null
/opt/flutter/bin/flutter precache --web --no-android --no-ios --no-linux
for p in flutter dart; do printf '#!/bin/bash\nexec /opt/flutter/bin/%s "$@"\n' $p > /usr/local/bin/$p; chmod +x /usr/local/bin/$p; done
flutter --version
