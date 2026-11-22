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
| M2.4 | National campus registry: WebVPN entry catalogue, school selection, derived 30-database entries | **Complete on core, WinUI, GTK, Android (and Electron 2.11).** Core 0.9.0 (177 tests) implements `campus.registry`, `campus.searchSchools`, `campus.school`, `campus.deriveEntry`, `campus.selectedSchool`, `campus.applySchool`; the 2,643,473 B registry (`sciark-campus-registry@1`, 3,278 schools / 835 WebVPN / 8,730 entries) is embedded at compile time and derived with the wengine AES-128-CFB formula, validated against both protocol token vectors. WinUI, GTK and Android each ship a school picker, a current-school card, and 33 catalogue entries resolved from the derived `templates` (WebVPN badge). Android runtime: search `qust` → 2 schools → 青岛科技大学 (`wvpn.qust.edu.cn · 30`), `campus.school` persisted in `settings.json` and restored after force-stop. GTK ran the same flow against the real core in a WSLg `--capture` smoke. |
| M2.5 | Gate M4 page schemas + in-app campus page bridge: `campus.proposePageSchema`, `campus.pageSchemas/savePageSchema/deletePageSchema`, shared `sciark-campus-page@1` bridge | **Complete.** Core 0.9.0 ships the heuristic proposer and schema persistence (`campus.pageSchemas`, UUID ids, 100-row cap, 400-char selectors, 0.2–0.9 confidence, provenance). WinUI and Android embed an in-page WebView campus browser that injects the shared bridge: `提取文献` maps DOM records into `papers.import` (tag `campus`) and `分析页面结构` proposes/saves/deletes rules. GTK deliberately has no in-app browser (no GTK4 WebKit Rust binding; `webkit2gtk` is GTK3-only) and instead offers the school picker, derived entries via the system browser, and a page-rules dialog that accepts paste/file probes and saves validated schemas. Honest gap: no live WebVPN/CARSI session was available, so real-record DOM extraction was not observed end to end on any client; mapping/dedupe/import routing are covered by tests. |
| M3.1 | Real Tectonic compile + preview: `latex.status`, `latex.compile` | Complete on Windows (WebView2 in-app PDF) and Linux (external viewer); Android reports desktop-only and never fakes a preview. |
| M3.2 | Templates, version snapshots/restore, autosave, citation insertion | Core 0.5.0 complete; WinUI and GTK exercised against the real core; Android runtime verified for project creation, template creation, autosave and snapshot dialog. Citation insertion and restore were not yet driven to completion on the emulator. |
| M4 | AI, jobs, LAN | Not started |
| M5 | Packaging, signing, updates | Not started |

## Platform evidence

| Platform | Build | Runtime evidence | Honest gaps |
| --- | --- | --- | --- |
| Windows / WinUI 3 + Windows App SDK 1.8 | `dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` → **0 warnings / 0 errors**; unpackaged self-contained x64 | Probe **120/120** with `SCIARK_PROBE_LIBRARY=1 SCIARK_PROBE_DEMO=1` (default read-only run **69/69**), including M2.2 PDF, M2.3a RIS import/dedupe/Campus tag, the 33-source catalogue, and 21 M2.4/M2.5 campus checks (school search/ranking/access, `campus.school` 33 templates + `not_found` + invalid filter, synthetic probe → proposer, confidence clamp/login-wall penalty, `applySchool` → `selectedSchool`, save/upsert/normalize/list/delete). Real window launch verified the 「校园接入」 card; the WebView2 overlay itself was not driven live. | Default `%APPDATA%` writes blocked by local security software (recovery panel exists); duplicate/oversize/wrong-header error UI not yet driven; WebView2 campus-browser overlay, live extract/probe and save/delete clicks not exercised in the running app; core 0.9.0 exposes no `clearSchool`, so clearing a school is window-local until relaunch. |
| Android / Kotlin + Compose | `gradlew testDebugUnitTest assembleDebug` → **129 JVM tests** (115 baseline + 14 campus contract tests), APK 43,123,030 B SHA256 `D7E27D995EEAECB4842A453FF9C61A5688D9480E638D9074655B655A68036F95`, JNI 0.9.0 dual ABI (Gradle-stripped 9.4/10.0 MB) | M2.2 SAF PDF import + `PdfRenderer` preview, M2.3a RIS SAF import, M2.3 catalogue, and M2.4/M2.5 on API 35 x86_64 (`emulator-5556`): school search → apply → persisted `campus.school` (33 templates / 30 entries) → derived campus sources → in-app WebView browser → page-structure analysis (10 selectors, confidence 0.20, Chinese notes) → save/delete `campus.pageSchemas`; screenshots `platforms/android/docs/screenshots/m2_{4,5}-*.png`. | No ARM64 device; no live WebVPN/CARSI session, so real-record extraction returned 「0 条」 with an honest bridge warning (CNKI captcha page) rather than mocked data; M3 tab re-entry/citation/restore still manual. |
| Linux / GTK 4 + Rust | `cargo build --offline` 0 warnings; `cargo test --offline` **93 passed** (79 baseline + 14 campus/schema tests); real-core integration test executes `campus.searchSchools/applySchool/selectedSchool/proposePageSchema/savePageSchema/deletePageSchema` with no `method_not_found` skips | Real core 0.9.0: M2.3a RIS import (`新增 2 · 重复 0`), M2.2 PDF import (609 B) + external viewer, M3.2 templates/versions/citation, and the M2.4/M2.5 school picker (`papers-school-picker`), derived entries in the 33-source dialog (badge `WebVPN 派生`), and page-rules dialog (`papers-page-schemas`); `--capture` produced all 12 screenshots from a real run, with `screenshots/library.png` refreshed. | WSLg only; PDF is **external viewer**, not in-app; no embedded campus browser by design (no GTK4 WebKit binding); the new campus dialogs were not clicked through by the capture script — behaviour is covered by the real-core integration test. |
| Core / Rust | Fedora `cargo test --offline` **177 passed** (60 unit + contract 14 + ffi 7 + m2_1 9 + m2_2 9 + m2_3 8 + m2_4 10 + m2_5 9 + m2_literature 7 + m2_papers 5 + m2_storage 8 + m3_1 5 + m3_2 13 + m3_drafts 13); `cargo fmt --check` + clippy `-D warnings` clean; Windows MinGW build; Android NDK r27 JNI (0.9.0) | `sciark_core.dll` 15,270,129 B SHA256 `92F56E5CE6FC2C902EDE61D7CF346D8AEE953426D07BB118D33F0B9D3C8D341C`; CLI 15,341,925 B; JNI arm64 11,820,968 B SHA256 `FC933EE7CE801D4B2098F119EEA454C0FA2F09BE47F82CE265A82B61C71C8A27`, x86_64 11,647,048 B SHA256 `DDB80C211B71B8C29776203912CA9E74477A600B7BAD9B841CA57741A1A9B4E8`; RIS parser accepts CR/LF/CRLF, caps 10 MiB/500 records, dedupes DOI/title; page-schema proposer caps 100 rules, 400-char selectors, deterministic `page-<fnv1a>` ids | Campus login/auth is not captured; only browser-downloaded RIS handoff and client-side in-page bridges are supported. |

## Core contract

- Contract: `protocol/native-core-v1.md` (contract 1, core 0.9.0).
- Header: `platforms/shared/sciark_core.h`.
- Methods implemented: `core.version`, `app.bootstrap`, `projects.list`, `projects.open`, `projects.create`, `settings.get`, `literature.sources`, `literature.search`, `literature.campusSources`, `papers.import`, `papers.importRis`, `papers.importPdf`, `papers.pdf`, `papers.list`, `papers.bibtex`, `drafts.list`, `drafts.get`, `drafts.save`, `drafts.templates`, `drafts.versions`, `drafts.snapshot`, `drafts.restore`, `latex.status`, `latex.compile`, `campus.registry`, `campus.searchSchools`, `campus.school`, `campus.deriveEntry`, `campus.selectedSchool`, `campus.applySchool`, `campus.pageSchemaContract`, `campus.proposePageSchema`, `campus.pageSchemas`, `campus.savePageSchema`, `campus.deletePageSchema`.
- Database policy: additive migrations only; no schema drops; no `PRAGMA journal_mode` changes; 5 s busy timeout.
- Electron data compatibility: core reads the Electron-shaped `projects` table and `recent-projects.json`/`.sciarkproj` index; a missing DB can still list projects. It does not create an empty DB silently on storage failure; it returns `storage_error` with `dataDir`, `dbPath`, `storage.kind`, and recent projects.
- M3.2 semantics: snapshots are explicit (no implicit backup on restore); restore recomputes word counts and preserves version history; `papers.bibtex` returns a self-contained `thebibliography` block and never edits `.bib` files.

## Build commands

Windows (from repo root; requires .NET 9 SDK):

```powershell
copy core\target\release\sciark_core.dll platforms\windows\SciArk.WinUI\
dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64
# Probe: use a scratch data dir, otherwise the default %APPDATA% path is denied by local policy
$env:SCIARK_PROBE_LIBRARY='1'; $env:SCIARK_PROBE_DEMO='1'; $env:SCIARK_DATA_DIR='<repo>\.research\probe-scratch'
dotnet run --project platforms\windows\SciArk.NativeCore.Probe -c Debug
```

Android:

```powershell
$env:JAVA_HOME='D:\Program Files\Java\jdk-21'
$env:ANDROID_HOME='D:\Android\sdk'
cd platforms\android
.\gradlew.bat --no-daemon testDebugUnitTest assembleDebug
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

1. M2.3 foundation: 33-source campus catalogue on all three clients **complete** (WinUI/GTK/Android; browser-launch only).
2. M2.4: national campus registry + school selection **complete** on core 0.9.0 and all three clients (Electron 2.11 as reference); 3,278 schools, 30 derived entries.
3. M2.5: Gate M4 page schemas + campus page bridge **complete** — core heuristic proposer/persistence, WinUI/Android in-app WebView bridge, GTK probe-paste + schema management (no embedded browser: WebKitGTK 6.0 is GTK4 but has no Rust binding; `webkit2gtk` 2.0 is GTK3-only). Revisit GTK when a GTK4 WebKit binding exists.
4. M2.3 authenticated bridge: log in inside the client (WebView2 / Android WebView) and let the page bridge extract from the authenticated page; requires a signed-in account and a real session, so it stays behind the user's consent. See `M2.3-AUTH-BRIDGE.md`.
5. M3.3: PDF-in-place editing, richer citation nodes, and an Android typeset story if a viable engine is chosen.
6. M4: AI/jobs/LAN (wire client-side AI refinement into `campus.proposePageSchema`, then jobs and LAN). M5: packaging, signing, updates.
