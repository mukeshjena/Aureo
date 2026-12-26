# Desktop programs
Ask nothing that the request answers: Windows, Mac and Linux at once is the usual wish.
- **Tauri 2** (Rust with a web interface): small and fast, for most apps. `npm create tauri-app@latest . -- --template react-ts --manager npm --yes`.
- **Electron**: when it needs much of Node or the same browser everywhere. `npm create @quick-start/electron@latest . -- --template react-ts`.
- **Avalonia** (C#): for .NET people. `dotnet new install Avalonia.Templates`, `dotnet new avalonia.mvvm -o .`.
- **WPF or WinUI**: only when they ask for Windows alone; they build only on Windows.

## Here and elsewhere
On a phone the interface can be built and seen as a web page (`npm run dev`, then look), logic and tests run, and `cargo check` or `dotnet build` works. The installers are made on each system, so write a GitHub Actions workflow with a matrix of windows-latest, macos-latest and ubuntu-latest (`tauri-apps/tauri-action`, `electron-builder`, `dotnet publish -r win-x64 --self-contained`). Say that plainly.

## Done well
- A desktop program, not a site in a window: menus with shortcuts, remembered window size, drag and drop, several files, undo, right-click menus, the system's light and dark theme.
- Safe bridge: in Electron `contextIsolation` on, `nodeIntegration` off, few named functions in the preload, checked input; in Tauri only the permissions that are used.
- Work off the interface thread, start in under a second, updates and a crash log.
- Dense and calm: 13 to 14 px, rows of 28 to 32 px, everything reachable by keyboard.
