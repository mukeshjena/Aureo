# The Android SDK for Kotlin apps. Google builds aapt2 only for PCs; Ubuntu's own runs here.
TOOLS=13114758
TOOLS_SUM=7ec965280a073311c339e571cd5de778b9975026cfcbe79f2b1cdcb1e15317ee
GRADLE=8.14.3
ANDROID_API=36
pkg openjdk-21-jdk-headless aapt unzip rsync
S=/opt/android
mkdir -p $S/cmdline-tools /root/.gradle
cd /tmp
echo "Fetching the Android tools"
curl -fL --progress-bar -o tools.zip "https://dl.google.com/android/repository/commandlinetools-linux-${TOOLS}_latest.zip"
echo "$TOOLS_SUM  tools.zip" | sha256sum -c -
rm -rf $S/cmdline-tools/latest cmdline-tools
unzip -q tools.zip && mv cmdline-tools $S/cmdline-tools/latest && rm tools.zip
echo "Fetching Gradle $GRADLE"
F=gradle-$GRADLE-bin.zip
curl -fL --progress-bar -o $F "https://services.gradle.org/distributions/$F"
echo "$(curl -fsSL "https://services.gradle.org/distributions/$F.sha256")  $F" | sha256sum -c -
rm -rf /opt/gradle /opt/gradle-$GRADLE
unzip -q $F -d /opt && mv /opt/gradle-$GRADLE /opt/gradle && rm $F
export ANDROID_HOME=$S
yes 2>/dev/null | $S/cmdline-tools/latest/bin/sdkmanager --licenses >/dev/null || true
$S/cmdline-tools/latest/bin/sdkmanager "platforms;android-$ANDROID_API" >/dev/null
cat > /root/.gradle/gradle.properties <<'END'
# Written by aureo add android: builds that fit into the memory of a phone.
android.aapt2FromMavenOverride=/usr/bin/aapt2
org.gradle.jvmargs=-Xmx1536m -XX:+UseSerialGC -Dfile.encoding=UTF-8
org.gradle.daemon=false
org.gradle.workers.max=2
org.gradle.caching=true
org.gradle.vfs.watch=false
kotlin.compiler.execution.strategy=in-process
END
ln -sf /opt/gradle/bin/gradle /usr/local/bin/gradle
