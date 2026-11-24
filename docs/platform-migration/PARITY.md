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
| M2.3.0 | In-app login window spike (WinUI + Android): explicit 「在应用内登录」, origin allowlist, visible URL, client-local session state, exit-and-clear | **Spike complete on WinUI and Android; both verified end to end with a real institutional account (Android 2026-11-23, Windows 2026-11-24).** Each client hosts WebView2 / Android WebView with an isolated per-app profile; the user completes SSO/MFA there; no cookie, token or password crosses into the core, logs or SQLite. WinUI Probe **154/154** (50 new checks) and **104/104** default; on Windows the same CAS login → IEEE Xplore (`Access provided by: Qingdao University of Science and Technology`) → 「我已登录」 wrote `{"state":"signedIn","origin":"https://wvpn.qust.edu.cn","sourceId":"cnki","lastCheckedAt":…}` to the fallback data-dir copy, 「提取文献」 reported **识别 21 条，导入 21 条，重复 0 条**, and the project database held exactly 21 `campus` rows afterwards. Android **152 JVM tests** and on-device evidence: real CAS login inside the window → 数智青科 portal → IEEE Xplore through the WebVPN session → 21 DOM records → `papers.import`, library 3 → 24, all `campus`; session file kept exactly four keys and survived force-stop/reinstall; 「退出并清除」 removed session prefs and campus cookies. Real defects fixed: CAS ticket limit 2,048 → 8,192, `blob:`/`filesystem:` no longer off-site blocks, adapters now probe page structure before host (WebVPN rewrites the host), overlay rows were reshared (`Grid.Row` 0/1), WebView2 profile and session file fall back to the chosen data dir / temp when `%LOCALAPPDATA%` is denied, and 「登录墙」 now clears as soon as the page yields at least one mapped record (IEEE's personal sign-in form had caused a false block). | CNKI direct search hits a slider CAPTCHA and Wanfang/CQVIP direct links resolve to `about:blank` — extraction stops honestly there. GTK has no WebKitGTK 6.0 binding and keeps the system-browser + RIS fallback (M2.3.2). Expiry is a client-side 8 h heuristic; one global session record, not per source, and its `sourceId` stays the entry that was opened (a session can navigate across publishers). Both clients now apply the same 8 h display window, and Android's cold-start reconcile is display-only: an incomplete allowlist (catalogue loaded before the saved school) can no longer persist a false 「已过期」. |
| M2.4 | National campus registry: WebVPN entry catalogue, school selection, derived 30-database entries | **Complete on core, WinUI, GTK, Android (and Electron 2.11).** Core 0.9.0 (177 tests) implements `campus.registry`, `campus.searchSchools`, `campus.school`, `campus.deriveEntry`, `campus.selectedSchool`, `campus.applySchool`; the 2,643,473 B registry (`sciark-campus-registry@1`, 3,278 schools / 835 WebVPN / 8,730 entries) is embedded at compile time and derived with the wengine AES-128-CFB formula, validated against both protocol token vectors. WinUI, GTK and Android each ship a school picker, a current-school card, and 33 catalogue entries resolved from the derived `templates` (WebVPN badge). Android runtime: search `qust` → 2 schools → 青岛科技大学 (`wvpn.qust.edu.cn · 30`), `campus.school` persisted in `settings.json` and restored after force-stop. GTK ran the same flow against the real core in a WSLg `--capture` smoke. |
| M2.5 | Gate M4 page schemas + in-app campus page bridge: `campus.proposePageSchema`, `campus.pageSchemas/savePageSchema/deletePageSchema`, shared `sciark-campus-page@1` bridge | **Complete.** Core 0.9.0 ships the heuristic proposer and schema persistence (`campus.pageSchemas`, UUID ids, 100-row cap, 400-char selectors, 0.2–0.9 confidence, provenance). WinUI and Android embed an in-page WebView campus browser that injects the shared bridge: `提取文献` maps DOM records into `papers.import` (tag `campus`) and `分析页面结构` proposes/saves/deletes rules. GTK deliberately has no in-app browser (no GTK4 WebKit Rust binding; `webkit2gtk` is GTK3-only) and instead offers the school picker, derived entries via the system browser, and a page-rules dialog that accepts paste/file probes and saves validated schemas. Real end-to-end extraction was observed with a real account on WinUI and Android (IEEE Xplore → 21 records → `papers.import`); the bridge now normalizes seven fixed fields (`title/authors/year/venue/doi/abstract/url`) and ships an eight-source fixture checker, `pnpm campus:check`, which serves local fixtures to a hidden BrowserWindow and reports **8/8 PASS** (cnki, ieee, sciencedirect, wiley, webofscience, wanfang, cqvip, scholar). |
| M3.1 | Real Tectonic compile + preview: `latex.status`, `latex.compile` | Complete on Windows (WebView2 in-app PDF) and Linux (external viewer); Android reports desktop-only and never fakes a preview. |
| M3.2 | Templates, version snapshots/restore, autosave, citation insertion | Core 0.5.0 complete; WinUI and GTK exercised against the real core; Android runtime verified for project creation, template creation, autosave and snapshot dialog. Citation insertion and restore were not yet driven to completion on the emulator. |
| M4 | AI, jobs, LAN | Not started |
| M5 | Packaging, signing, updates | Not started |

## Platform evidence

| Platform | Build | Runtime evidence | Honest gaps |
| --- | --- | --- | --- |
| Windows / WinUI 3 + Windows App SDK 1.8 | `dotnet build platforms\windows\SciArk.Windows.sln -p:Platform=x64` → **0 warnings / 0 errors**; unpackaged self-contained x64 | Probe **154/154** with `SCIARK_PROBE_LIBRARY=1 SCIARK_PROBE_DEMO=1` (default read-only run **104/104**): M2.2 PDF, M2.3a RIS import/dedupe/Campus tag, 33-source catalogue, 21 M2.4/M2.5 campus checks, and 50 M2.3.0 checks (allowlist derivation/allow/block/non-http, seven-state login gate, 4-key session JSON plus no-credential assertions, expiry state machine, profile delete). **Real-account run (2026-11-24)**: school selection (search `qust` → 青岛科技大学 → 33 derived WebVPN entries) → 「在应用内登录」 → CAS inside WebView2 → IEEE Xplore authenticated (`Access provided by: …`) → 「我已登录」 recorded `state:"signedIn"` → 「提取文献」 21/21/0 → project database 21 `campus` papers; screenshot `docs/screenshots/m2_3-real-login-imported-21.png`. | Default `%APPDATA%` writes blocked by local security software (recovery panel exists; a writable `native-data-dir.txt` redirect works). The dedicated WebView2 profile under `%LOCALAPPDATA%\SciArk\campus-webview` is blocked on the test machine (`Access denied`, then `CoreWebView2` null), so both the profile and the session file now fall back to the chosen data dir / temp and the status line reports the folder actually used. Overlay interactions are verified for open / login / extract / import; blocked-navigation banner and 「退出并清除」 are probe-verified only. Allowlist is a conservative superset so CARSI IdP / publisher redirects are refused by design; expiry is a client-side heuristic. |
| Android / Kotlin + Compose | `gradlew testDebugUnitTest assembleDebug` → **155 JVM tests**, APK 43,123,030 B SHA256 `C7817D2EB591047BB97E5D05D94095B9359DB08AA35C4B5D7C47BF8043947DE8`, JNI 0.9.0 dual ABI | M2.2 SAF PDF, M2.3a RIS, M2.3 catalogue, M2.4/M2.5 (school apply persisted, derived entries, page-structure analysis, schema save/delete) and **M2.3.0 real-account login** on API 35 x86_64: CAS SSO inside the WebView → 数智青科 portal → IEEE Xplore through WebVPN → 21 records extracted → imported (3 → 24, `campus`), session = four keys, survived force-stop and reinstall; 「退出并清除」 deleted prefs and campus cookies; screenshots `m2_3-0{1..6}-*.png`, `m2_3-real-login-ieee-extract.png`, `m2_3-real-login-imported-24.png`. | No ARM64 device; CNKI slider CAPTCHA and Wanfang/CQVIP `about:blank` stop extraction honestly; expiry now has on-device evidence (a seeded 9 h-old record renders 「已过期」 with the 8 h window message and is not written back — screenshots `m2_3-session-cold-start-kept.png`, `m2_3-session-expired-window.png`); blocking covers top-level navigation, not sub-resources. |
| Linux / GTK 4 + Rust | `cargo build --offline` 0 warnings; `cargo test --offline` **93 passed** (79 baseline + 14 campus/schema tests); real-core integration test executes `campus.searchSchools/applySchool/selectedSchool/proposePageSchema/savePageSchema/deletePageSchema` with no `method_not_found` skips | Real core 0.9.0: M2.3a RIS import (`新增 2 · 重复 0`), M2.2 PDF import (609 B) + external viewer, M3.2 templates/versions/citation, and the M2.4/M2.5 school picker (`papers-school-picker`), derived entries in the 33-source dialog (badge `WebVPN 派生`), and page-rules dialog (`papers-page-schemas`); `--capture` produced all 12 screenshots from a real run. | WSLg only; PDF is **external viewer**; no embedded campus browser or login window by design (no GTK4 WebKit binding) — M2.3.2 deferred; the new campus dialogs were not clicked through by the capture script. |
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
4. M2.3 authenticated bridge — **M2.3.0 spike complete and verified end to end with a real account on both WinUI (2026-11-24: 21 records imported into `papers`) and Android (2026-11-23: 3 → 24)** (SSO → authenticated publisher page → 21 records → `papers.import`). Real defects fixed: CAS ticket length, `blob:`/`filesystem:` navigation, structure-first adapters, overlay row layout, WebView2 profile fallback, session-file fallback, content-aware login-wall rule. Next: per-source normalisation checks, expired-state runtime evidence, M2.3.2 GTK (needs a GTK4 WebKit binding) and M2.3.3 logout/error paths, screenshots and a written security review. The system-browser + RIS hand-off stays the fallback. See `M2.3-AUTH-BRIDGE.md`.
5. M3.3: PDF-in-place editing, richer citation nodes, and an Android typeset story if a viable engine is chosen.
6. M4: AI/jobs/LAN (wire client-side AI refinement into `campus.proposePageSchema`, then jobs and LAN). M5: packaging, signing, updates.
