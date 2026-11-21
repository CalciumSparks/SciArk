# SciArk native migration — parity ledger

Status date: 2026-11-21. This is the M0/M1 handoff ledger, not a claim of feature parity with Electron 2.10.0.

## Gates

| Gate | Meaning | Status |
| --- | --- | --- |
| M0 | Shared Rust core, JSON contract, C ABI/JNI surface, tests | Core complete for desktop; JNI wrapper written but not built |
| M1 | Native launcher per platform: launch → project intake → workspace shell | Three clients build; shell validated; Windows project flow blocked by host security software |
| M2 | Literature radar + import + PDF reader | Not started |
| M3 | Writing cabin + LaTeX/typeset | Not started |
| M4 | AI, jobs, LAN | Not started |
| M5 | Packaging, signing, updates | Not started |

## Platform evidence

| Platform | Build | Runtime evidence | Honest gaps |
| --- | --- | --- | --- |
| Windows / WinUI 3 + Windows App SDK 1.8 | `dotnet build` 0 warnings / 0 errors; unpackaged self-contained x64 | `SciArk.NativeCore` probe 13/13; core `0.1.0`, contract 1, `core.version` + `app.bootstrap` with temp DB | Local HIPS/Controlled Folder blocks SQLite writes under `%APPDATA%\SciArk`; shipped default data dir fails on this machine. Project intake/workspace not end-to-end validated against a writable DB. Screenshot: `docs/screenshots/native/winui-launch-ready.png`. |
| Android / Kotlin + Compose | Gradle Kotlin DSL, JDK 17, SDK 35; `testDebugUnitTest assembleDebug` BUILD SUCCESSFUL (7m36s) | 14 JVM tests; APK 9,847,661 B | No emulator/device run; no JNI `libsciark_core.so` packaged; UI currently runs DemoCore. |
| Linux / GTK 4 + Rust | `cargo build --offline` 1.09 s, 0 warnings; `cargo test --offline` 21 passed | Real core via WSLg; creates `sciark.db`; title shows `native core · 契约 v1`; 3 screenshots | WSLg only, not a native Linux desktop session; no packaging. |
| Core / Rust | Fedora `cargo test` 34 passed (13 unit + 14 contract + 7 C ABI); Windows MinGW cross-build | `sciark_core.dll` 4,224,852 B; export list exactly three ABI functions; Windows P/Invoke smoke 12/12 | Cross-build is reproducible only with MinGW plus a manually installed rust-std target; no native Windows Rust toolchain here. |

## Core contract

- Contract: `protocol/native-core-v1.md`.
- Header: `platforms/shared/sciark_core.h`.
- Methods implemented: `core.version`, `app.bootstrap`, `projects.list`, `projects.open`, `projects.create`, `settings.get`.
- Database policy: additive migrations only; no schema drops; leases no `PRAGMA journal_mode` changes; 5 s busy timeout.
- Electron data compatibility: core opens the Electron-shaped `projects` table; if `%APPDATA%\SciArk\sciark.db` is absent, it creates a minimal table in a writable path.

## Build commands

Windows (from repo root; requires .NET 9 SDK):

```powershell
copy core\target\release\sciark_core.dll platforms\windows\SciArk.WinUI\bin\x64\Debug\net9.0-windows10.0.19041.0\win-x64\
dotnet build platforms\windows\SciArk.WinUI\SciArk.WinUI.csproj
```

The current `sciark_core.dll` is a MinGW cross-build from Fedora; the WinUI project itself builds with the native .NET toolchain.

Android:

```powershell
cd platforms\android
gradle --no-daemon testDebugUnitTest assembleDebug
```

APK: `platforms/android/app/build/outputs/apk/debug/app-debug.apk`.

Linux:

```powershell
wsl -d FedoraLinux-43 -- bash -lc 'cd /mnt/d/Users/wenyu/Documents/Dev/SciArk/platforms/linux/sciark-gtk && cargo build --offline && cargo test --offline'
```

## Next integration order

1. Decide the native project-listing strategy: DB `projects` vs Electron `recent-projects.json` index; the Electron legacy DB was renamed and may not contain current projects.
2. Make Windows storage failure actionable: choose a writable data directory or allowlist the app; never silently fall back to an empty library.
3. Build Android `libsciark_jni.so` with NDK and replace DemoCore; add emulator/device smoke.
4. Port M2 literature radar, then M3 writing/LaTeX, using the Electron 2.10.0 behavior as a reference only.
