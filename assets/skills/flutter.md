# Flutter
One codebase for Android, iPhone and the web. `aureo add flutter` (background="yes", about 1.5 GB), then `flutter create --platforms=android,ios,web --org com.name --project-name name .`

## What works on this phone
- Writing, `flutter analyze`, `flutter test`, and the web build, which is the preview: `flutter build web --no-tree-shake-icons` or `flutter run -d web-server --web-port 8080 --web-hostname localhost` with background="yes", then look at it with <aureo:look url="http://localhost:8080"/>.
- The Android and iPhone packages need a PC or a Mac, because Flutter has no compiler for them on ARM Linux. Write `.github/workflows/build.yml` for that, and say so. Pushing needs the person's yes:
```yaml
on: workflow_dispatch
jobs:
  apk:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: subosito/flutter-action@v2
        with: {channel: stable}
      - run: flutter build apk --release --split-per-abi
      - uses: actions/upload-artifact@v4
        with: {name: apk, path: build/app/outputs/flutter-apk/*.apk}
```
When only Android is wanted, skill:android builds a real app right here and is the better way.

## Structure and state
`lib/main.dart` (theme, router), `lib/features/NAME/` (screen, controller, parts), `lib/data/`, `lib/ui/` (shared parts, tokens). Riverpod or plain `ChangeNotifier` for state, `go_router` for ways, `freezed` only when many models need it. Models are immutable. Storage: `shared_preferences` for settings, `drift` or `sqflite` for records. `dio` or `http` with timeouts.

## Design
`ThemeData` from own `ColorScheme`s for light and dark, own `TextTheme`, `ThemeExtension` for further tokens; never the untouched purple of the sample. Material on Android, Cupertino habits on iPhone (`.adaptive`, swipe back). `SafeArea`, `MediaQuery.textScalerOf`, layouts by width with `LayoutBuilder`. Loading, empty, error and long content for each list. Implicit animations first, `Hero` between list and detail.

## Speed
`const` wherever possible, small widgets instead of helper methods, `ListView.builder`, `RepaintBoundary` around what moves, pictures decoded at the size shown (`cacheWidth`), heavy work in `compute`.

## Check
`dart format .`, `flutter analyze` without a single issue, `flutter test` with widget tests for the main path, the web build seen at phone width in light and dark.
