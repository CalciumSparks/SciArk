# SciArk native migration — parity ledger

Status date: 2026-11-22. This is the M0–M2.2 + M3.2 handoff ledger, not a claim of feature parity with Electron 2.10.0.

## Gates

| Gate | Meaning | Status |
| --- | --- | --- |
| M0 | Shared Rust core, JSON contract, C ABI/JNI surface, tests | Complete: core 0.6.0 / contract 1; desktop ABI and Android JNI rebuilt |
| M1 | Native launcher per platform: launch → project intake → workspace shell | Complete: three clients build; Windows storage recovery and core-backed project flow verified |
| M2 | Literature radar + import | Complete on all three clients for Crossref/OpenAlex search + `papers.import` |
| M2.1 | Native stored-paper library: `papers.list` + post-import count/list | Complete on all three clients with live evidence; Android runtime verified on an API 35 x86_64 emulator (Crossref/OpenAlex search → import 1 → `papers.list` count 1) |
| M2.2 | PDF import/storage/read: `papers.importPdf`, `papers.pdf`, `hasPdf/pdfSize` | Core 0.6.0 complete and tested. **WinUI M2.2 runtime import + WebView2 viewer verified** (FileOpenPicker fixture 591 B → `PDF · 591 B` → viewer; Probe 88/88); **GTK M2.2 runtime import + external viewer verified** (609 B sample, 2-paper list with PDF badge); **Android M2.2 runtime import + `PdfRenderer` preview verified on API 35 x86_64 emulator** (`test.pdf` 6,015 B → `PDF · 5.9 KB` → 1/1 page). Campus/authenticated sources deliberately deferred to M2.3. |
| M3 foundation | Draft storage (`drafts.list/get/save`) + LaTeX-source writing cabin | Complete on all three clients with live save/reload evidence; Android runtime verified on emulator. |
| M3.1 | Real Tectonic compile + preview: `latex.status`, `latex.compile` | Complete on Windows (WebView2 in-app PDF) and Linux (external viewer); Android reports desktop-only and never fakes a preview. |
| M3.2 | Templates, version snapshots/restore, autosave, citation insertion | Core 0.5.0 complete; WinUI and GTK exercised against the real core; Android runtime verified for project creation, template creation, autosave and snapshot dialog. Citation insertion and restore were not yet driven to completion on the emulator. |
| M4 | AI, jobs, LAN | Not started |
| M5 | Packaging, signing, updates | Not started |

## Platform evidence

| Platform | Build | Runtime evidence | Honest gaps |
| --- | --- | --- | --- |
| Windows / WinUI 3 + Windows App SDK 1.8 | `dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` → **0 warnings / 0 errors**; unpackaged self-contained x64 | Probe **88/88** with `SCIARK_PROBE_LIBRARY=1 SCIARK_PROBE_DEMO=1` (PDF import/new paper, DOI dedupe, `hasPdf/pdfSize`, `papers.pdf`, unknown-paper error); FileOpenPicker + WebView2 viewer runtime-verified ([m22-import](platforms/windows/docs/screenshots/m22-import.png), [m22-library](platforms/windows/docs/screenshots/m22-library.png), [m22-viewer](platforms/windows/docs/screenshots/m22-viewer.png)) | Default `%APPDATA%` writes blocked by local security software (recovery panel exists); duplicate/oversize/wrong-header error UI not yet driven. |
| Android / Kotlin + Compose | `gradlew testDebugUnitTest assembleDebug` → **97 JVM tests**, APK 30,330,147 B SHA256 `D88FFDBFE28E4A4ED16EBEC1FEA1508AA62CB1550F19953276B3558D152D1ABC`, versionCode 7 / 0.6.0, JNI 0.6.0 dual ABI | Emulator-verified launch, NativeCore project creation, M2 search/import, M3 template/autosave/snapshot, and M2.2 SAF PDF import + in-app `PdfRenderer` preview (`test.pdf` 6,015 B → `PDF · 5.9 KB`, 1/1 page). | No ARM64 device; M3 tab re-entry/citation/restore still manual; duplicate/oversize/wrong-header PDF paths not UI-driven. |
| Linux / GTK 4 + Rust | `cargo build --offline`; `cargo test --offline` **71 passed**; `--no-default-features` **69 passed**; fixture build 0 | Real core 0.6.0: M2.2 PDF import via file chooser (`数字转型田野笔记` 609 B, duplicate=false), `papers.list` shows 2 papers with PDF badge, and `打开 PDF` hands the real attachment to the system viewer (external-viewer label). M3.2 templates/versions/restore/citation covered by unit tests and real SQLite round-trip; screenshots `platforms/linux/sciark-gtk/screenshots/{library,library-pdf,writing-template,writing-versions,writing-citation,writing-compile}.png` | WSLg only; PDF is **external viewer**, not in-app; Tectonic bundle must be installed/warmed; cold-cache timeout reported honestly; template/citation/restore click paths were not all driven through GTK UI. |
| Core / Rust | Fedora `cargo test --offline` **139 passed** (including 9 `m2_2_pdf` tests); Windows MinGW cross-build; Android NDK JNI 0.6.0 | `sciark_core.dll` 12,053,658 B SHA256 `CB24BCD9F66E5C78F4ECBF48B265B721D99BB48E8E8ADCE58FE346ADEFA46938`; JNI arm64 8,693,096 B / x86_64 8,463,736 B; PDF copy validates `%PDF-`, max 50 MB, stores under `dataDir/attachments`, and never mutates the source file | M2.2 runtime import/open verified on WinUI, GTK and Android; DLL size grows to 12 MB. |

## Core contract

- Contract: `protocol/native-core-v1.md` (core 0.5.0).
- Header: `platforms/shared/sciark_core.h`.
- Methods implemented: `core.version`, `app.bootstrap`, `projects.list`, `projects.open`, `projects.create`, `settings.get`, `literature.sources`, `literature.search`, `papers.import`, `papers.list`, `drafts.list`, `drafts.get`, `drafts.save`, `drafts.templates`, `drafts.versions`, `drafts.snapshot`, `drafts.restore`, `papers.bibtex`, `latex.status`, `latex.compile`.
- Database policy: additive migrations only; no schema drops; no `PRAGMA journal_mode` changes; 5 s busy timeout.
- Electron data compatibility: core reads the Electron-shaped `projects` table and `recent-projects.json`/`.sciarkproj` index; a missing DB can still list projects. It does not create an empty DB silently on storage failure; it returns `storage_error` with `dataDir`, `dbPath`, `storage.kind`, and recent projects.
- M3.2 semantics: snapshots are explicit (no implicit backup on restore); restore recomputes word counts and preserves version history; `papers.bibtex` returns a self-contained `thebibliography` block and never edits `.bib` files.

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
$env:ANDROID_HOME='D:\Android\sdk'
cd platforms\android
& 'C:\Users\wenyu\.android-toolchain\gradle-8.10.2\bin\gradle.bat' --no-daemon testDebugUnitTest assembleDebug
```

Emulator (verified 2026-11-22):

```powershell
& 'D:\Android\sdk\emulator\emulator.exe' -avd SciArk_API35 -no-window -no-audio -no-boot-anim -gpu swiftshader_indirect -no-snapshot
& 'D:\Android\sdk\platform-tools\adb.exe' wait-for-device
& 'D:\Android\sdk\platform-tools\adb.exe' install -r platforms\android\app\build\outputs\apk\debug\app-debug.apk
& 'D:\Android\sdk\platform-tools\adb.exe' shell am start -n com.sciark.android/.MainActivity
```

APK: `platforms/android/app/build/outputs/apk/debug/app-debug.apk`.

Linux:

```powershell
wsl -d FedoraLinux-43 -- bash -lc 'cd /mnt/d/Users/wenyu/Documents/Dev/SciArk/platforms/linux/sciark-gtk && CARGO_HOME=/home/blueice/.cargo-sciark CARGO_TARGET_DIR=/home/blueice/.cache/sciark-gtk-target cargo build --offline && cargo test --offline'
```

## Next integration order

1. M2.2 error paths: drive duplicate/oversize/wrong-header PDF imports in WinUI, GTK, and Android against core 0.6.0.
2. M2.3: campus/authenticated sources behind explicit login; do not fake results.
3. M3.3: PDF-in-place editing, richer citation nodes, and an Android typeset story if a viable engine is chosen.
4. M4: AI/jobs/LAN. M5: packaging, signing, updates.
