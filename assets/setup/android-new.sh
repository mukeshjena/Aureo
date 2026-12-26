#!/bin/bash
# Starts an Android app in Kotlin with Compose: versions that were built together on this kind of system.
#   android-new FOLDER "App name" com.example.app
set -e
[ $# -eq 3 ] || { echo 'usage: android-new FOLDER "App name" com.example.app' >&2; exit 2; }
dir=$1 name=$2 id=$3
[[ $id =~ ^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$ ]] || { echo "The last word is an id such as com.example.app" >&2; exit 2; }
[ ! -e "$dir/settings.gradle.kts" ] || { echo "There is a project in $dir already." >&2; exit 1; }
xml=$(printf %s "$name" | sed "s/&/\&amp;/g; s/</\&lt;/g; s/'/\\\\'/g")
src=$dir/app/src/main/java/${id//.//}
res=$dir/app/src/main/res
mkdir -p "$src/ui" "$res/values" "$res/drawable" "$res/mipmap-anydpi-v26" "$dir/gradle/wrapper" "$dir/app/src/test/java/${id//.//}"
cat > "$dir/settings.gradle.kts" <<END
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "$(printf %s "$name" | tr -cd 'A-Za-z0-9 _-')"
include(":app")
END
cat > "$dir/gradle/libs.versions.toml" <<'END'
[versions]
agp = "8.13.0"
kotlin = "2.2.20"
bom = "2025.09.01"
core = "1.17.0"
activity = "1.11.0"
lifecycle = "2.9.4"
navigation = "2.9.5"
datastore = "1.1.7"
serialization = "1.9.0"
coroutines = "1.10.2"

[libraries]
bom = { module = "androidx.compose:compose-bom", version.ref = "bom" }
ui = { module = "androidx.compose.ui:ui" }
ui-preview = { module = "androidx.compose.ui:ui-tooling-preview" }
ui-tooling = { module = "androidx.compose.ui:ui-tooling" }
material3 = { module = "androidx.compose.material3:material3" }
icons = { module = "androidx.compose.material:material-icons-extended" }
core = { module = "androidx.core:core-ktx", version.ref = "core" }
activity = { module = "androidx.activity:activity-compose", version.ref = "activity" }
lifecycle = { module = "androidx.lifecycle:lifecycle-runtime-compose", version.ref = "lifecycle" }
viewmodel = { module = "androidx.lifecycle:lifecycle-viewmodel-compose", version.ref = "lifecycle" }
navigation = { module = "androidx.navigation:navigation-compose", version.ref = "navigation" }
datastore = { module = "androidx.datastore:datastore-preferences", version.ref = "datastore" }
serialization = { module = "org.jetbrains.kotlinx:kotlinx-serialization-json", version.ref = "serialization" }
coroutines-test = { module = "org.jetbrains.kotlinx:kotlinx-coroutines-test", version.ref = "coroutines" }
junit = { module = "junit:junit", version = "4.13.2" }

[plugins]
android = { id = "com.android.application", version.ref = "agp" }
kotlin = { id = "org.jetbrains.kotlin.android", version.ref = "kotlin" }
compose = { id = "org.jetbrains.kotlin.plugin.compose", version.ref = "kotlin" }
serialization = { id = "org.jetbrains.kotlin.plugin.serialization", version.ref = "kotlin" }
END
cat > "$dir/build.gradle.kts" <<'END'
plugins {
    alias(libs.plugins.android) apply false
    alias(libs.plugins.kotlin) apply false
    alias(libs.plugins.compose) apply false
    alias(libs.plugins.serialization) apply false
}
END
cat > "$dir/app/build.gradle.kts" <<END
plugins {
    alias(libs.plugins.android)
    alias(libs.plugins.kotlin)
    alias(libs.plugins.compose)
    alias(libs.plugins.serialization)
}

android {
    namespace = "$id"
    compileSdk = 36
    defaultConfig {
        applicationId = "$id"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "1.0"
    }
    buildTypes {
        release {
            // Small and fast. The test key lets it be installed; a store needs a key of its own.
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.getByName("debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    lint { checkReleaseBuilds = false }
}

kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies {
    implementation(platform(libs.bom))
    implementation(libs.ui)
    implementation(libs.ui.preview)
    implementation(libs.material3)
    implementation(libs.icons)
    implementation(libs.core)
    implementation(libs.activity)
    implementation(libs.lifecycle)
    implementation(libs.viewmodel)
    implementation(libs.navigation)
    implementation(libs.datastore)
    implementation(libs.serialization)
    debugImplementation(libs.ui.tooling)
    testImplementation(libs.junit)
    testImplementation(libs.coroutines.test)
}
END
: > "$dir/app/proguard-rules.pro"
printf '%s\n' 'android.useAndroidX=true' 'android.nonTransitiveRClass=true' 'kotlin.code.style=official' > "$dir/gradle.properties"
printf '%s\n' '.gradle/' '.kotlin/' 'build/' 'out/' 'local.properties' '*.jks' '*.keystore' > "$dir/.gitignore"
cat > "$dir/app/src/main/AndroidManifest.xml" <<'END'
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application
        android:icon="@mipmap/ic_launcher"
        android:label="@string/app_name"
        android:supportsRtl="true"
        android:theme="@style/Theme.App">
        <activity android:name=".MainActivity" android:exported="true" android:windowSoftInputMode="adjustResize">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
END
printf '<resources>\n    <string name="app_name">%s</string>\n</resources>\n' "$xml" > "$res/values/strings.xml"
printf '<resources>\n    <style name="Theme.App" parent="android:Theme.Material.Light.NoActionBar" />\n</resources>\n' > "$res/values/themes.xml"
printf '<resources>\n    <color name="icon_back">#1F3A34</color>\n</resources>\n' > "$res/values/colors.xml"
cat > "$res/mipmap-anydpi-v26/ic_launcher.xml" <<'END'
<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/icon_back" />
    <foreground android:drawable="@drawable/icon_front" />
    <monochrome android:drawable="@drawable/icon_front" />
</adaptive-icon>
END
cat > "$res/drawable/icon_front.xml" <<'END'
<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="108dp" android:height="108dp" android:viewportWidth="108" android:viewportHeight="108">
    <path android:fillColor="#F4E9D8" android:pathData="M54,34a20,20 0 1,0 0.1,0z" />
</vector>
END
cat > "$src/MainActivity.kt" <<END
package $id

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import $id.ui.App
import $id.ui.AppTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent { AppTheme { App() } }
    }
}
END
cat > "$src/ui/Theme.kt" <<END
package $id.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Replace these with the colours of this app's own subject.
private val Light = lightColorScheme(
    primary = Color(0xFF1F3A34), onPrimary = Color(0xFFFFFFFF),
    background = Color(0xFFFBF8F3), surface = Color(0xFFFBF8F3), onSurface = Color(0xFF1B1D1B),
)
private val Dark = darkColorScheme(
    primary = Color(0xFFA9D0C5), onPrimary = Color(0xFF10231F),
    background = Color(0xFF121413), surface = Color(0xFF121413), onSurface = Color(0xFFE6E4DF),
)

@Composable
fun AppTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (dark) Dark else Light, content = content)
}
END
cat > "$src/ui/App.kt" <<END
package $id.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import $id.R

@Composable
fun App() {
    Scaffold { space ->
        Box(Modifier.fillMaxSize().padding(space), Alignment.Center) {
            Text(stringResource(R.string.app_name), style = MaterialTheme.typography.headlineMedium)
        }
    }
}
END
if command -v gradle >/dev/null; then (cd "$dir" && gradle -q wrapper --gradle-version 8.14.3 --distribution-type bin); fi
echo "Ready in $dir. Build it with: gradle assembleRelease"
