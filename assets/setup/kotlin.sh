# The compiler from its makers; the system's own is years old and does not know today's Java.
V=2.2.20
pkg openjdk-21-jdk-headless unzip
cd /tmp
curl -fL --progress-bar -o kotlin.zip "https://github.com/JetBrains/kotlin/releases/download/v$V/kotlin-compiler-$V.zip"
echo "$(curl -fsSL "https://github.com/JetBrains/kotlin/releases/download/v$V/kotlin-compiler-$V.zip.sha256" | cut -c1-64)  kotlin.zip" | sha256sum -c -
rm -rf /opt/kotlinc
unzip -q kotlin.zip -d /opt && rm kotlin.zip
for p in kotlin kotlinc; do printf '#!/bin/bash\nexec /opt/kotlinc/bin/%s "$@"\n' $p > /usr/local/bin/$p; chmod +x /usr/local/bin/$p; done
kotlinc -version
