# SciArk native migration — parity ledger

Status date: 2026-11-21. This is the M0–M3.1 handoff ledger, not a claim of feature parity with Electron 2.10.0.

## Gates

| Gate | Meaning | Status |
| --- | --- | --- |
| M0 | Shared Rust core, JSON contract, C ABI/JNI surface, tests | Complete: core 0.4.1 / contract 1; desktop ABI and Android JNI rebuilt |
| M1 | Native launcher per platform: launch → project intake → workspace shell | Complete: three clients build; Windows storage recovery and core-backed project flow verified |
| M2 | Literature radar + import | Complete on all three clients for Crossref/OpenAlex search + `papers.import` |
| M2.1 | Native stored-paper library: `papers.list` + post-import count/list | Complete on core, WinUI and GTK with live evidence; Android client built, runtime still unverified |
| M3 foundation | Draft storage (`drafts.list/get/save`) + LaTeX-source writing cabin | Complete on core, WinUI and GTK with live save/reload evidence; Android client built but runtime unverified. |
| M3.1 | Real Tectonic compile + preview: `latex.status`, `latex.compile` | Complete on Windows (WebView2 in-app PDF) and Linux (external viewer); Android reports desktop-only and never fakes a preview. |
| M4 | AI, jobs, LAN | Not started |
| M5 | Packaging, signing, updates | Not started |

## Platform evidence

| Platform | Build | Runtime evidence | Honest gaps |
| --- | --- | --- | --- |
| Windows / WinUI 3 + Windows App SDK 1.8 | `dotnet build SciArk.Windows.sln -p:Platform=x64` → 0 warnings / 0 errors; unpackaged self-contained x64 | NativeCore probe **64/64** against 0.4.1 (papers 12, drafts 11, latex.status + empty-source rejection + real article/ctexart compile); real UI compile **PDF 43 KB, 1.5 s**, WebView2 renders it, Chinese ctexart pages; failure path keeps the previous PDF and shows `第 3 行：Undefined control sequence`; screenshots `platforms/windows/docs/screenshots/writing-compile.png` | Default `%APPDATA%`/`%TEMP%` blocked by host security software; the view uses a writable scratch chain and sets TMP/TEMP around P/Invoke. WebView2 runtime is required. |
| Android / Kotlin + Compose | Gradle Kotlin DSL, JDK 17, SDK 35; `gradle clean testDebugUnitTest assembleDebug` BUILD SUCCESSFUL; **54 JVM tests** | `latex.status` state card: Android core reports `available:false, reason:"typesetting is desktop-only in M3.1"`; button disabled, no fake PDF; JNI 0.4.1 arm64 8,471,288 B / x86_64 8,223,288 B; APK 23,011,071 B, versionCode 5 / 0.4.1 | No online device/emulator: runtime not exercised. 32-bit ABIs fall back to DemoCore. |
| Linux / GTK 4 + Rust | `cargo build --offline`; `cargo test --offline` **45 passed**; `--no-default-features` **44 passed**; fixture build 0 | Real core 0.4.1 + Tectonic 0.17.0: compile **2396 ms**, generated 40,548 B temp PDF, opens via system viewer; actual log/error display; cold-cache timeout shown honestly; screenshots `platforms/linux/sciark-gtk/screenshots/writing-compile.png` | WSLg only; PDF is **external preview**, not rendered in-app; Tectonic bundle must be installed/warmed; no packaging. |
| Core / Rust | Fedora `cargo test` **108 passed**; MinGW Windows cross-build; Android NDK JNI cross-build | `sciark_core.dll` 11,820,822 B SHA256 `2DDC5D61121B1BF8B8A7E2996EDF5007710A6F536D8985B400223D21B125EF90`; JNI 0.4.1; smoke-abi **12/12**; real ctexart compile via Windows Tectonic 0.15.0 (`compiled:true`, PDF 3.28 KiB) | DLL 11.8 MB. Offline dependency seeding environment-specific. Live providers have no gated contract test. CJK word count differs deliberately from Electron's non-whitespace count. |

## Core contract

- Contract: `protocol/native-core-v1.md`.
- Header: `platforms/shared/sciark_core.h`.
- Methods implemented: `core.version`, `app.bootstrap`, `projects.list`, `projects.open`, `projects.create`, `settings.get`, `literature.sources`, `literature.search`, `papers.import`, `papers.list`, `drafts.list`, `drafts.get`, `drafts.save`, `latex.status`, `latex.compile`.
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
2. Add Android runtime smoke on a device/emulator and verify JNI search/import/list/drafts; add 32-bit decision or doc.
3. M2.2: PDF import/reader and campus/authenticated sources (not fake-enabled).
4. M3.2: snapshots/versions, template picker, autosave, citation insertion; M3.1 preview is source-refresh only and does not resolve citations.
5. Packaging/signing/installers for all three platforms (M5), then update the root README.
