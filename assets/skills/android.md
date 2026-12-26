# Android app in Kotlin
A real, installable app: Kotlin, Jetpack Compose, Material 3 as the base and a look of its own on top. It is built here.

## Tools and start
`aureo add android` brings the SDK, Gradle and a compiler setup for this processor (with the libraries of the first build about 2 GB on disk; run it with background="yes"). Then:
```
android-new . "Name people see" com.name.app
gradle assembleRelease
```
`android-new` makes a project whose versions are known to build together: keep `gradle/libs.versions.toml` as it is and add to it only what you need, versions looked up (`curl -s https://dl.google.com/dl/android/maven2/GROUP/ARTIFACT/maven-metadata.xml`). Use `gradle`, not `./gradlew`: it works in shared storage too. The first build takes some minutes, so start it in the background and write code meanwhile. The finished file lands in `out/app-release.apk`; hand it over with <aureo:file path="out/app-release.apk"/>. The person taps it to install.
Never use the debug build to show the app: Compose is several times slower in it.

## Structure
`MainActivity` (edge to edge, theme, nothing else), `ui/App.kt` (navigation), `ui/theme`, `feature/NAME/` with `NameScreen.kt`, `NameViewModel.kt` and its parts, `data/` (repository, storage, network), `model/`. One activity. Constructor parameters instead of a dependency framework until the app is large.
- State: one immutable `data class UiState` per screen, in a `StateFlow` in the ViewModel, read with `collectAsStateWithLifecycle()`. Events go up as functions. `rememberSaveable` for what a turn of the phone must not lose.
- Navigation: `navigation-compose` with `@Serializable` types as routes. Back always works and keeps the scroll position.
- Data: small settings in DataStore; lists and records in Room (add KSP in the version that belongs to the Kotlin version) or one JSON file written whole; network with Ktor or Retrofit, always with a timeout and a kept copy for no connection. Never block the main thread.
- Work that must happen later: WorkManager. Notifications ask for their permission when they are first useful.

## Design
Think of the three best apps of this kind and be as good. Decide a palette from the subject and set all roles for light and dark in `Theme.kt`; Material You colours only as a choice. A type scale with one real font in `res/font` where it helps the character. Corner sizes, spacing and one motion curve as tokens.
- One clear main action per screen, in reach of the thumb. Touch targets of 48 dp. Top bar, bottom bar for 3 to 5 places, sheets for short choices.
- Every list: loading in the shape of the content, empty with a first step, error with "Try again", undo in a snackbar after deleting.
- Edge to edge with `Scaffold` insets, `imePadding()` for fields, predictive back, large fonts up to 200%, right to left, TalkBack names on icons.
- Motion that explains: `AnimatedContent`, `animateItem()`, shared elements between list and detail, 200 to 300 ms. `HapticFeedback` for switches and finished drags.
- An icon of its own: `res/drawable/icon_front.xml` as one simple strong form within the middle 66 of 108 units, a colour behind it, and a splash screen in the same colour.

## Speed
Stable `key`s and `contentType` in lazy lists, lambdas instead of values for what changes each frame (`Modifier.offset { }`), `derivedStateOf` for values out of scrolling, pictures with Coil in the size they are shown, no work in composition. R8 is on in the template: add keep rules only for what a crash names.

## Check
`gradle testReleaseUnitTest assembleRelease`, all warnings about your own code gone. Unit tests for ViewModels, sums and dates (`kotlinx-coroutines-test`). Then try it on this very phone: `<aureo:look path="out/app-release.apk"/>` installs it (the person confirms that once), opens it and shows you its first screen; fix what you see and look again. It needs Flora's screen access; without it, or when the person does not confirm, go on without. For the other screens read each screen's code once more as someone who taps through it, at 360 dp width, with an empty and a very long list, and tell the person honestly which screens nobody has seen yet. When they send a screenshot or an error, fix the cause.
Store release: a key of their own, made with `keytool` and kept outside the project and Git, then `gradle bundleRelease`.
