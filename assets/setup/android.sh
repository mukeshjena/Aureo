# The Android SDK for Kotlin apps. All of it is Java but aapt2, which Google builds only for PCs. The
# system's own aapt2 is too old for today's Android, so Google's runs through QEMU here.
AGP=8.13.0
TOOLS=13114758
TOOLS_SUM=7ec965280a073311c339e571cd5de778b9975026cfcbe79f2b1cdcb1e15317ee
GRADLE=8.14.3
ANDROID_API=36
pkg openjdk-21-jdk-headless unzip rsync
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
OWN=
if [ "$(dpkg --print-architecture)" != amd64 ]; then
  pkg qemu-user-static
  echo "Fetching aapt2"
  M=https://dl.google.com/dl/android/maven2/com/android/tools/build/aapt2
  V=$(curl -fsSL $M/maven-metadata.xml | grep -oE "<version>$AGP-[0-9]+</" | tr -dc '0-9.-')
  curl -fsSL -o aapt2.jar "$M/$V/aapt2-$V-linux.jar"
  mkdir -p $S/pc
  unzip -qo aapt2.jar aapt2 -d $S/pc && rm aapt2.jar && chmod +x $S/pc/aapt2
  # What it needs of a PC's system.
  U=http://archive.ubuntu.com/ubuntu/pool/main/g
  curl -fsSL -o c.deb $U/glibc/libc6_2.39-0ubuntu8_amd64.deb
  curl -fsSL -o g.deb $U/gcc-14/libgcc-s1_14-20240412-0ubuntu1_amd64.deb
  printf '%s\n' "af36c7ac770770fe3d3c10e85d6bc538e76e57570ba7db7d397fb9f654783ef3  c.deb" "a39efdcaa2245f026dc3254ce14fcff255fc430a17064632b6ba7c5da974a912  g.deb" | sha256sum -c -
  for d in c g; do dpkg-deb -x $d.deb $S/pc; rm $d.deb; done
  [ -e $S/pc/lib64 ] || ln -s usr/lib64 $S/pc/lib64
  [ -e $S/pc/lib ] || ln -s usr/lib $S/pc/lib
  mkdir -p $S/bin
  printf '#!/bin/bash\nexec qemu-x86_64-static -L %s/pc %s/pc/aapt2 "$@"\n' $S $S > $S/bin/aapt2
  chmod +x $S/bin/aapt2
  $S/bin/aapt2 version
  OWN="android.aapt2FromMavenOverride=$S/bin/aapt2"
fi
cat > /root/.gradle/gradle.properties <<END
# Written by aureo add android: builds that fit into the memory of a phone.
$OWN
org.gradle.jvmargs=-Xmx1536m -XX:+UseSerialGC -Dfile.encoding=UTF-8
org.gradle.daemon=false
org.gradle.workers.max=2
org.gradle.caching=true
org.gradle.vfs.watch=false
kotlin.compiler.execution.strategy=in-process
END
ln -sf /opt/gradle/bin/gradle /usr/local/bin/gradle
