# SciArk native migration — parity ledger

Status date: 2026-11-22. This is the M0–M3.2 handoff ledger, not a claim of feature parity with Electron 2.10.0.

## Gates

| Gate | Meaning | Status |
| --- | --- | --- |
| M0 | Shared Rust core, JSON contract, C ABI/JNI surface, tests | Complete: core 0.5.0 / contract 1; desktop ABI and Android JNI rebuilt |
| M1 | Native launcher per platform: launch → project intake → workspace shell | Complete: three clients build; Windows storage recovery and core-backed project flow verified |
| M2 | Literature radar + import | Complete on all three clients for Crossref/OpenAlex search + `papers.import` |
| M2.1 | Native stored-paper library: `papers.list` + post-import count/list | Complete on all three clients with live evidence; Android runtime verified on an API 35 x86_64 emulator (Crossref/OpenAlex search → import 1 → `papers.list` count 1) |
| M3 foundation | Draft storage (`drafts.list/get/save`) + LaTeX-source writing cabin | Complete on all three clients with live save/reload evidence; Android runtime verified on emulator. |
| M3.1 | Real Tectonic compile + preview: `latex.status`, `latex.compile` | Complete on Windows (WebView2 in-app PDF) and Linux (external viewer); Android reports desktop-only and never fakes a preview. |
| M3.2 | Templates, version snapshots/restore, autosave, citation insertion | Core 0.5.0 complete; WinUI and GTK exercised against the real core; Android runtime verified for project creation, template creation, autosave and snapshot dialog. Citation insertion and restore were not yet driven to completion on the emulator. |
| M4 | AI, jobs, LAN | Not started |
| M5 | Packaging, signing, updates | Not started |

## Platform evidence

| Platform | Build | Runtime evidence | Honest gaps |
| --- | --- | --- | --- |
| Windows / WinUI 3 + Windows App SDK 1.8 | `dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` → 0 warnings / 0 errors; unpackaged self-contained x64 | NativeCore probe **76/76** against 0.5.0: `drafts.templates` four-template order, snapshot → versions → restore full draft state, version history retention, `papers.bibtex` deterministic entries and `thebibliography`; real ctexart compile **43 KB / 1.5 s**, WebView2 renders PDF; failure path keeps last successful PDF and reports `第 3 行：Undefined control sequence`; screenshots `docs/screenshots/native/winui-writing-m32-{templates,citation,versions,restore,restored}.png` | Default `%APPDATA%`/`%TEMP%` blocked by host security software; the view uses a writable scratch chain and sets TMP/TEMP around P/Invoke. WebView2 runtime is required. |
| Android / Kotlin + Compose | Gradle Kotlin DSL, JDK 17, SDK 35; `gradle clean testDebugUnitTest assembleDebug` BUILD SUCCESSFUL; **81 JVM tests** | API 35 x86_64 emulator (`SciArk_API35`, `D:\Android\sdk`): `NativeCore` loaded (not DemoCore); launch → create project `Android Native Test` (`5be06295-642b-4980-ae48-cafd84befef8`) → M2 Crossref/OpenAlex search (10 deduped) → import 1 → M3 template creation (`中文期刊论文`, 6 sections, autosave “已保存”) → version dialog opened and snapshot created. Screenshots `docs/screenshots/native/android-{library-import,writing-template,writing-snapshot}.png`. Citation/restore were not driven to completion; no in-app typesetting (explicit desktop-only). JNI 0.5.0 arm64 8,635,288 B / x86_64 8,401,080 B; APK 23,499,723 B SHA256 `0446F4DE54C46523786F0E06EC32FD23B81B963B6FF93CBA86C4F4C90C973241`, versionCode 6 / 0.5.0 | Citation insertion and restore not yet exercised end-to-end; no ARM64 emulator run; 32-bit ABIs fall back to DemoCore. |
| Linux / GTK 4 + Rust | `cargo build --offline`; `cargo test --offline` **60 passed**; `--no-default-features` **59 passed**; fixture build 0 | Real core 0.5.0 + Tectonic 0.17.0: compile **1831 ms / 40,550 B** temp PDF, opens via system viewer; templates/versions/restore/citation paths covered by unit tests and a real SQLite round-trip; autosave chips verified at runtime; screenshots `platforms/linux/sciark-gtk/screenshots/{writing-template,writing-versions,writing-citation,writing-compile}.png` | WSLg only; PDF is **external preview**, not rendered in-app; Tectonic bundle must be installed/warmed; cold-cache timeout is reported honestly; template/citation/restore click paths were not all driven through the GTK UI. |
| Core / Rust | Fedora `cargo test --offline` **130 passed**; MinGW Windows cross-build; Android NDK JNI cross-build | `sciark_core.dll` 11,996,465 B SHA256 `8177A25D3860C481357552B147F9EA396BDE28CB453257D6E1D167F61D56934F`; JNI 0.5.0; smoke-m3_2 **48/48**; four templates compile with real Tectonic (article-en 15,911 B, ctexart-zh 21,559 B, report, IEEE) | DLL 12.0 MB. Offline dependency seeding environment-specific. Live providers have no gated contract test. CJK word count differs deliberately from Electron's non-whitespace count. A transient first-run test failure did not reproduce in three repeated runs. |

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

1. Make Windows default data directory writable (or add a first-run directory chooser that persists before the first core call); current recovery works but the default is blocked on this host.
2. Android runtime smoke is partially done: launch, project creation, M2 search/import, M3 template/autosave and snapshot dialog verified on API 35 x86_64. Still finish citation insertion/restore on emulator, decide 32-bit policy, and add ARM64 coverage.
3. M2.2: PDF import/reader and campus/authenticated sources (not fake-enabled).
4. M3.3: PDF-in-place editing, richer citation nodes, and a typeset preview on Android if a viable engine is chosen.
5. M4: AI, jobs, LAN.
6. M5: packaging/signing/installers for all three platforms, then update the root README.
