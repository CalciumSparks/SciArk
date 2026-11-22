# SciArk native migration — parity ledger

Status date: 2026-11-22. This is the M0–M2.3a + M3.2 handoff ledger, not a claim of feature parity with Electron 2.10.0.

## Gates

| Gate | Meaning | Status |
| --- | --- | --- |
| M0 | Shared Rust core, JSON contract, C ABI/JNI surface, tests | Complete: core 0.6.0 / contract 1; desktop ABI and Android JNI rebuilt |
| M1 | Native launcher per platform: launch → project intake → workspace shell | Complete: three clients build; Windows storage recovery and core-backed project flow verified |
| M2 | Literature radar + import | Complete on all three clients for Crossref/OpenAlex search + `papers.import` |
| M2.1 | Native stored-paper library: `papers.list` + post-import count/list | Complete on all three clients with live evidence; Android runtime verified on an API 35 x86_64 emulator (Crossref/OpenAlex search → import 1 → `papers.list` count 1) |
| M2.2 | PDF import/storage/read: `papers.importPdf`, `papers.pdf`, `hasPdf/pdfSize` | Core 0.6.0 complete and tested. **WinUI M2.2 runtime import + WebView2 viewer verified** (FileOpenPicker fixture 591 B → `PDF · 591 B` → viewer; Probe 88/88); **GTK M2.2 runtime import + external viewer verified** (609 B sample, 2-paper list with PDF badge); **Android M2.2 runtime import + `PdfRenderer` preview verified on API 35 x86_64 emulator** (`test.pdf` 6,015 B → `PDF · 5.9 KB` → 1/1 page). Campus/authenticated sources deliberately deferred to M2.3. |
| M3 foundation | Draft storage (`drafts.list/get/save`) + LaTeX-source writing cabin | Complete on all three clients with live save/reload evidence; Android runtime verified on emulator. |
| M2.3a | Authenticated-source RIS handoff: `papers.importRis`, `literature.campusSources` | Core 0.7.0 complete and tested (147 total); WinUI/GTK/Android clients consume the same contract. WinUI Probe 101/101 includes a real 0.7.0 RIS round-trip and a 33-source campus catalogue (browser-launch buttons, no cookies captured); GTK runtime imported 2 RIS records with `campus`/`Campus`, refreshed the library, and now exposes the same 33-source campus catalogue (system-browser open, no cookies); Android API 35 x86_64 emulator runtime-verified a SAF RIS import (1 record → `新增 1 条文献`, tags `Campus/SciArk/WOS`, library 3). Campus login remains in the user’s browser by design — no credentials/tokens are captured. |
| M2.3 catalogue | Cross-client 33-source campus directory, browser hand-off only | **Complete on WinUI/GTK/Android.** WinUI and GTK expose the catalogue from `literature.campusSources`; Android adds `CampusSourcesSection` + “查看校园源” dialog, opens entries in the system browser, and displays manual/automatic grouping without capturing cookies. Android runtime evidence: `docs/screenshots/native/android-campus-sources.png`. | Real login/session bridge not started; catalogue is a directory, not an authenticated search path. |
| M3.1 | Real Tectonic compile + preview: `latex.status`, `latex.compile` | Complete on Windows (WebView2 in-app PDF) and Linux (external viewer); Android reports desktop-only and never fakes a preview. |
| M3.2 | Templates, version snapshots/restore, autosave, citation insertion | Core 0.5.0 complete; WinUI and GTK exercised against the real core; Android runtime verified for project creation, template creation, autosave and snapshot dialog. Citation insertion and restore were not yet driven to completion on the emulator. |
| M4 | AI, jobs, LAN | Not started |
| M5 | Packaging, signing, updates | Not started |

## Platform evidence

| Platform | Build | Runtime evidence | Honest gaps |
| --- | --- | --- | --- |
| Windows / WinUI 3 + Windows App SDK 1.8 | `dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` → **0 warnings / 0 errors**; unpackaged self-contained x64 | Probe **101/101** with `SCIARK_PROBE_LIBRARY=1 SCIARK_PROBE_DEMO=1` (M2.2 PDF, M2.3a RIS import/dedupe/Campus tag, and 33-source campus catalogue); `导入 RIS` FileOpenPicker UI compiled; FileOpenPicker + WebView2 viewer runtime-verified ([m22-import](platforms/windows/docs/screenshots/m22-import.png), [m22-library](platforms/windows/docs/screenshots/m22-library.png), [m22-viewer](platforms/windows/docs/screenshots/m22-viewer.png)) | Default `%APPDATA%` writes blocked by local security software (recovery panel exists); duplicate/oversize/wrong-header error UI not yet driven. |
| Android / Kotlin + Compose | `gradlew testDebugUnitTest assembleDebug` → **115 JVM tests**, APK 23,773,652 B SHA256 `DEA987C43A7A4F7001F0A4B20CE72A3E9AC740D6DB3C07859A90BC7D327D675D`, versionCode 7 / 0.6.0, JNI 0.7.0 dual ABI | M2.2 SAF PDF import + in-app `PdfRenderer` preview verified on API 35 x86_64 emulator; M2.3a RIS SAF import runtime-verified on API 35 x86_64 (`sample-m23.ris` 286 B → 1 record, tags `Campus/SciArk/WOS`, library 3; screenshot `docs/screenshots/native/android-ris-import.png`); M2.3 catalogue runtime-verified (33 entries, browser hand-off; screenshot `docs/screenshots/native/android-campus-sources.png`); JNI 0.7.0 rebuilt. | No ARM64 device; M3 tab re-entry/citation/restore still manual; duplicate/oversize/wrong-header PDF paths not UI-driven. |
| Linux / GTK 4 + Rust | `cargo build --offline`; `cargo test --offline` **79 passed**; `--no-default-features` **76 passed**; fixture build 0 | Real core 0.7.0: M2.3a RIS import (`新增 2 · 重复 0`, source `campus`, tag `Campus`, library 3) plus M2.2 PDF import (`数字转型田野笔记` 609 B), `papers.list` shows PDF badge, and `打开 PDF` hands the real attachment to the system viewer (external-viewer label). M3.2 templates/versions/restore/citation covered by unit tests and real SQLite round-trip; screenshots `platforms/linux/sciark-gtk/screenshots/{library,library-pdf,writing-template,writing-versions,writing-citation,writing-compile}.png` | WSLg only; PDF is **external viewer**, not in-app; Tectonic bundle must be installed/warmed; cold-cache timeout reported honestly; template/citation/restore click paths were not all driven through GTK UI. |
| Core / Rust | Fedora `cargo test --offline` **147 passed** (including 8 `m2_3` tests); `cargo fmt --check` + clippy `-D warnings` clean; Windows MinGW cross-build; Android NDK JNI 0.7.0 | `sciark_core.dll` 12,150,571 B SHA256 `5ABDCA9A7AC456DB1FB1CF20FE4F617F868B6F5663E13326E658C31D41DFC8D4`; JNI arm64 8,786,936 B / x86_64 8,550,832 B; RIS parser accepts CR/LF/CRLF, caps 10 MiB/500 records, dedupes DOI/title, adds tags/citation/institutions additively | Campus login/auth is not captured; only browser-downloaded RIS handoff is supported. |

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

1. M2.3 foundation: 33-source campus catalogue on all three clients **complete** (WinUI/GTK/Android; browser-launch only); next are catalogue/error-path polish and the M2.3 authenticated bridge.
2. M2.3: campus/authenticated sources behind explicit login; do not fake results. Security/implementation options are recorded in [M2.3-AUTH-BRIDGE.md](./M2.3-AUTH-BRIDGE.md); the in-app WebView2/Android WebView/WebKitGTK spike is the next gate.
3. M3.3: PDF-in-place editing, richer citation nodes, and an Android typeset story if a viable engine is chosen.
4. M4: AI/jobs/LAN. M5: packaging, signing, updates.
