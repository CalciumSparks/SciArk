# SciArk native migration — parity ledger

Status date: 2026-11-21. This is the M0–M2 handoff ledger, not a claim of feature parity with Electron 2.10.0.

## Gates

| Gate | Meaning | Status |
| --- | --- | --- |
| M0 | Shared Rust core, JSON contract, C ABI/JNI surface, tests | Complete: core 0.2.0 / contract 1; desktop ABI and Android JNI built |
| M1 | Native launcher per platform: launch → project intake → workspace shell | Complete: three clients build; Windows storage recovery and core-backed project flow verified |
| M2 | Literature radar + import | Complete on all three clients for Crossref/OpenAlex search + `papers.import`; PDF import/reader remains |
| M3 | Writing cabin + LaTeX/typeset | Not started |
| M4 | AI, jobs, LAN | Not started |
| M5 | Packaging, signing, updates | Not started |

## Platform evidence

| Platform | Build | Runtime evidence | Honest gaps |
| --- | --- | --- | --- |
| Windows / WinUI 3 + Windows App SDK 1.8 | `dotnet build SciArk.WinUI.csproj -p:Platform=x64` → 0 warnings / 0 errors; solution 0/0; unpackaged self-contained x64 | NativeCore probe **26/26**; live `literature.search` 10 unique results (Crossref 20 + OpenAlex 20, 5 duplicates); `papers.import` imported=1; typed `storage_error` recovery panel + 5 recent projects; screenshots `platforms/windows/docs/screenshots/{radar,radar-import,storage-error}.png` | Default `%APPDATA%\SciArk` is blocked by host security software; recovery path is verified but the shipped default still needs a writable directory/allowlist. No `papers.list`, so post-import UI shows session totals. |
| Android / Kotlin + Compose | Gradle Kotlin DSL, JDK 17, SDK 35; `gradle testDebugUnitTest assembleDebug` BUILD SUCCESSFUL; 20 JVM tests | 64-bit `libsciark_jni.so` + `libsciark_env.so` packaged for arm64-v8a / x86_64; APK 22,146,223 B, versionCode 2 / 0.2.0; radar UI and import dispatch implemented | No online device/emulator: JNI and radar not exercised at runtime. 32-bit ABIs fall back to DemoCore; no online result import evidence yet. |
| Linux / GTK 4 + Rust | `cargo build --offline` 0 warnings; `cargo test --offline` **27 passed**; fixture build 0 | Real core via WSLg: `literature.search` Crossref ok 20 / 5540 ms + OpenAlex ok 20 / 2994 ms, 10 unique after dedupe; `papers.import` imported=1; corrupt DB → `storage_error` (`schema_missing`) recovery window; screenshots `platforms/linux/sciark-gtk/screenshots/{literature,literature-imported,storage-error}.png` | WSLg only, not a native Linux desktop session; no packaging. |
| Core / Rust | Fedora `cargo test` **66 passed**; MinGW Windows cross-build; Android NDK JNI cross-build | `sciark_core.dll` 11,615,410 B SHA256 `F1742DAF…A541BE`; Linux `libsciark_core.so`; JNI arm64 8,014,040 B / x86_64 7,802,304 B; ABI exports exactly three functions | DLL grew 4.2 → 11.6 MB (rustls/reqwest). Offline dependency seeding is environment-specific. Live providers have no gated contract test. |

## Core contract

- Contract: `protocol/native-core-v1.md`.
- Header: `platforms/shared/sciark_core.h`.
- Methods implemented: `core.version`, `app.bootstrap`, `projects.list`, `projects.open`, `projects.create`, `settings.get`, `literature.sources`, `literature.search`, `papers.import`.
- Database policy: additive migrations only; no schema drops; no `PRAGMA journal_mode` changes; 5 s busy timeout.
- Electron data compatibility: core reads the Electron-shaped `projects` table and `recent-projects.json`/`.sciarkproj` index; a missing DB can still list projects. It does not create an empty DB silently on storage failure; it returns `storage_error` with `dataDir`, `dbPath`, `storage.kind`, and recent projects.

## Build commands

Windows (from repo root; requires .NET 9 SDK):

```powershell
copy core\target\release\sciark_core.dll platforms\windows\SciArk.WinUI\bin\x64\Debug\net9.0-windows10.0.19041.0\win-x64\
dotnet build platforms\windows\SciArk.WinUI\SciArk.WinUI.csproj -p:Platform=x64
dotnet run --project platforms\windows\SciArk.NativeCore.Probe
```

Android:

```powershell
$env:JAVA_HOME='C:\Users\wenyu\.android-toolchain\jdk17'
$env:ANDROID_HOME="$env:LOCALAPPDATA\Android\Sdk"
cd platforms\android
& 'C:\Users\wenyu\.android-toolchain\gradle-8.10.2\bin\gradle.bat' --no-daemon testDebugUnitTest assembleDebug
```

APK: `platforms/android/app/build/outputs/apk/debug/app-debug.apk`.

Linux:

```powershell
wsl -d FedoraLinux-43 -- bash -lc 'cd /mnt/d/Users/wenyu/Documents/Dev/SciArk/platforms/linux/sciark-gtk && CARGO_HOME=/home/blueice/.cargo-sciark CARGO_TARGET_DIR=/home/blueice/.cache/sciark-gtk-target cargo build --offline && cargo test --offline'
```

## Next integration order

1. Make Windows default data directory writable (or add a first-run directory chooser that persists before the first core call); current recovery works but the default is blocked on this host.
2. Add Android runtime smoke on a device/emulator and verify JNI search/import; add 32-bit decision or doc.
3. M2.1: PDF import/reader, `papers.list`, post-import stored count, and campus/authenticated sources (not fake-enabled).
4. M3 writing/LaTeX/typeset using Electron 2.10.0 behavior as reference only.
5. Packaging/signing/installers for all three platforms (M5), then update the root README.
