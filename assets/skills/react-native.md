# React Native with Expo
For people who know React and want Android and iPhone. `npx create-expo-app@latest . --yes`, then `npx expo install NAME` for each package, which picks the fitting version. TypeScript, strict.

## What works on this phone
- `npx tsc --noEmit`, `npx expo-doctor`, tests with `jest-expo`.
- Web preview: `npx expo install react-dom react-native-web @expo/metro-runtime`, then `npx expo start --web --port 8081` with background="yes" and <aureo:look url="http://localhost:8081"/>.
- On the phone itself: with the Expo Go app installed, `npx expo start --port 8081` and the person opens `exp://127.0.0.1:8081` in Expo Go. This is the real app, live.
- The APK needs a PC: `npx eas-cli build -p android --profile preview` in Expo's cloud (their account), or a GitHub Actions workflow with `npx expo prebuild -p android` and `./gradlew assembleRelease`. Say so; do not try it here.

## Structure
`app/` with expo-router (files are routes, `(tabs)/_layout.tsx`), `features/`, `ui/` (Text, Button, Screen, Row with own tokens), `lib/`. Server data with TanStack Query, small shared state with zustand, settings in `expo-secure-store` (secret) or MMKV or AsyncStorage, records in `expo-sqlite`.

## Feel
- Lists with FlashList, never `.map` in a ScrollView for long ones. Pictures with `expo-image`.
- Movement with Reanimated and Gesture Handler on the UI thread; `Pressable` with a pressed state; `expo-haptics` for finished actions.
- `react-native-safe-area-context`, `KeyboardAvoidingView` or keyboard-controller, dark theme from `useColorScheme`, `accessibilityRole` and labels.
- Platform habits: ripple and back on Android, large titles and swipe back on iPhone.
- No inline objects in rows, stable callbacks, the React Compiler on when the template offers it.

## Check
Types, doctor, tests and lint without errors, then the web preview at phone width, light and dark. What only the phone can show (gestures, camera, notifications) is named to the person.
