# SciArk native migration — parity ledger

Status date: 2026-11-21. This is the M0–M3 foundation handoff ledger, not a claim of feature parity with Electron 2.10.0.

## Gates

| Gate | Meaning | Status |
| --- | --- | --- |
| M0 | Shared Rust core, JSON contract, C ABI/JNI surface, tests | Complete: core 0.4.0 / contract 1; desktop ABI and Android JNI rebuilt |
| M1 | Native launcher per platform: launch → project intake → workspace shell | Complete: three clients build; Windows storage recovery and core-backed project flow verified |
| M2 | Literature radar + import | Complete on all three clients for Crossref/OpenAlex search + `papers.import` |
| M2.1 | Native stored-paper library: `papers.list` + post-import count/list | Complete on core, WinUI and GTK with live evidence; Android client built, runtime still unverified |
| M3 foundation | Draft storage (`drafts.list/get/save`) + LaTeX-source writing cabin | Complete on core, WinUI and GTK with live save/reload evidence; Android client built but runtime unverified. Typeset/PDF preview M3.1 |
| M4 | AI, jobs, LAN | Not started |
| M5 | Packaging, signing, updates | Not started |

## Platform evidence

| Platform | Build | Runtime evidence | Honest gaps |
| --- | --- | --- | --- |
| Windows / WinUI 3 + Windows App SDK 1.8 | `dotnet build SciArk.WinUI.csproj -p:Platform=x64` → 0 warnings / 0 errors; solution 0/0; unpackaged self-contained x64 | NativeCore probe **54/54** against 0.4.0, including drafts save→list→get→update; UI writing cabin empty→create→edit→save→restart reload (80 字, 1 draft); radar/library regression OK; screenshots `platforms/windows/docs/screenshots/{radar,library,writing,storage-error}.png` | Default `%APPDATA%\SciArk` blocked by host security software; recovery path verified. No compile/PDF/typeset. |
| Android / Kotlin + Compose | Gradle Kotlin DSL, JDK 21/17-compatible, SDK 35; `gradle clean testDebugUnitTest assembleDebug` BUILD SUCCESSFUL; 43 JVM tests | `drafts.*` client + writing cabin, stored library; 64-bit JNI 0.4.0 (arm64 8,377,240 B / x86_64 8,123,120 B) packaged; APK 22,848,655 B, versionCode 4 / 0.4.0 | No online device/emulator: JNI/editor not exercised at runtime. 32-bit ABIs fall back to DemoCore. |
| Linux / GTK 4 + Rust | `cargo build --offline` 0 warnings; `cargo test --offline` **40 passed**; fixture build 0 | Real core: writing cabin loaded newest draft, empty→save→reopen 62 字/3 sections; DB row verified; library 1 after reopen; screenshots `platforms/linux/sciark-gtk/screenshots/{literature,library,writing,storage-error}.png` | WSLg only, not a native Linux desktop session; no packaging. No compile/preview. |
| Core / Rust | Fedora `cargo test` **94 passed**; MinGW Windows cross-build; Android NDK JNI cross-build | `sciark_core.dll` 11,761,026 B SHA256 `DE48E926…8F3F`; JNI arm64 8,377,240 B / x86_64 8,123,120 B; smoke-m3 **35/35**; ABI exports exactly three functions | DLL 11.8 MB. Offline dependency seeding environment-specific. Live providers have no gated contract test. CJK word count differs deliberately from Electron's non-whitespace count. |

## Core contract

- Contract: `protocol/native-core-v1.md`.
- Header: `platforms/shared/sciark_core.h`.
- Methods implemented: `core.version`, `app.bootstrap`, `projects.list`, `projects.open`, `projects.create`, `settings.get`, `literature.sources`, `literature.search`, `papers.import`, `papers.list`, `drafts.list`, `drafts.get`, `drafts.save`.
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
4. M3.1: LaTeX compile/typeset preview, snapshots/versions, template picker; reuse Tectonic behavior from Electron 2.10.0 as reference only.
5. Packaging/signing/installers for all three platforms (M5), then update the root README.
