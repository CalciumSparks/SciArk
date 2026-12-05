# SciArk core

Shared Rust core for the native SciArk clients (Windows/WinUI 3, Android/Kotlin,
Linux/GTK 4). It implements `protocol/native-core-v1.md`: one JSON dispatcher over a
local SQLite database, plus a C ABI for the desktop clients and a JNI wrapper for
Android.

```
core/
├── Cargo.toml            workspace
├── sciark-core/          the core (rlib + cdylib)
│   ├── src/              dispatch, store, models, paths, settings, C ABI,
│   │                     index (legacy desktop recent-projects fallback), papers,
│   │                     drafts, versions, templates, bibtex, latex
│   │                     (optional Tectonic), literature (Crossref/OpenAlex),
│   │                     annotations, citations, annotated_pdf (lopdf),
│   │                     storage errors
│   ├── tests/            contract, C ABI, M2/M3 integration tests + fixtures;
│   │                     M3.1 latex tests use a stub Tectonic executable;
│   │                     M3.2 tests cover templates, versions and BibTeX;
│   │                     M3.3 tests cover annotations, flattened PDFs and
│   │                     citation nodes;
│   │                     M2.2 tests cover PDF import, read and legacy schemas
├── scripts/              smoke-abi.ps1, smoke-m2.ps1, smoke-m2_2.ps1, smoke-m3.ps1,
│                         smoke-m3_2.ps1 (Windows C ABI round-trips)
├── sciark-cli/           `sciark-cli` harness for smoke tests
└── sciark-jni/           `sciark_jni` cdylib for Android
```

The core is the only writer of the SQLite database. Clients call methods; they never
open the database file themselves.

## Build

Requirements:

- Rust 1.77 or newer (edition 2021).
- A C compiler for the bundled SQLite (`rusqlite` `bundled` feature):
  - Linux/macOS: `cc` (gcc/clang) — usually already present.
  - Windows: build from Fedora/WSL and cross-compile with MinGW-w64 (below); a native
    Windows Rust toolchain is not required.

Tectonic is optional at runtime for M3.1 typesetting; it is not needed to build or test
the core. If it is absent, `latex.status` reports `available:false` with a reason and
`latex.compile` returns `engine_unavailable`, while the rest of the core keeps working.

On this machine the toolchain lives in the `FedoraLinux-43` WSL distribution:

```sh
wsl -d FedoraLinux-43 -- bash -lc 'cd /mnt/d/Users/wenyu/Documents/Dev/SciArk/core && cargo test'
```

Cross-compiling the Windows artifacts from the same Fedora environment:

```sh
# one-time setup (Fedora; gcc is also enough for the native Linux build)
sudo dnf install -y gcc mingw64-gcc mingw64-binutils
rustup target add x86_64-pc-windows-gnu

cd core
cargo test
cargo build --release --target x86_64-pc-windows-gnu
```

The Fedora cargo is configured with a crates.io mirror in `~/.cargo/config.toml`; if the
mirror lags behind `Cargo.lock`, `cargo update -p <crate> --precise <version>` is enough
to realign it (the lockfile currently pins the versions available there).

`cargo test` uses throwaway databases in the system temp directory and never touches the
real SciArk data.

Artifacts (from the cross build, `x86_64-pc-windows-gnu`):

| file | purpose |
| --- | --- |
| `target/x86_64-pc-windows-gnu/release/sciark_core.dll` | C ABI library for the WinUI 3 client |
| `target/x86_64-pc-windows-gnu/release/sciark-cli.exe` | command-line harness |
| `target/x86_64-pc-windows-gnu/release/libsciark_core.dll.a` | import library (MinGW linking) |
| `target/release/sciark_core.dll` | copy of the cross-built DLL that the WinUI client probe loads |

Linux: `target/release/libsciark_core.so` and `target/release/sciark-cli`.
Android: `target/<triple>/release/libsciark_jni.so`.

## Try it

```sh
cargo run -p sciark-cli -- core.version
cargo run -p sciark-cli -- projects.create '{"title":"Demo","researchType":"review"}'
cargo run -p sciark-cli -- projects.list --pretty
cargo run -p sciark-cli -- --db /tmp/sciark-test.db app.bootstrap
echo '{"id":"1","method":"app.bootstrap","params":{}}' | cargo run -p sciark-cli
```

The CLI exits with the C ABI status: `0` transported response (including `ok:false`),
`1` undecodable request, `2` usage error.

`literature.sources` is fully offline and useful for a quick sanity check:

```sh
cargo run -p sciark-cli -- literature.sources --pretty
```

`latex.status` is also offline and never opens the database:

```sh
cargo run -p sciark-cli -- latex.status --pretty
```

## M2: launcher fallback, literature and papers

M2 introduced `core.version` `0.2.0` (contract stays `1`; the additions are new methods
and new error detail). See `protocol/native-core-v1.md` for the exact shapes and
`platforms/shared/native-m2.sample.json` / `native-m2_1.sample.json` for reference
payloads.

- **Read-only launcher fallback.** `projects.list`/`app.bootstrap` merge the SQLite
  `projects` table with the legacy desktop `recent-projects.json` index and each entry's
  `.sciarkproj` descriptor. Database rows win; the index fills projects whose rows are
  gone (legacy database renamed) and is never written. `projects.open` also resolves
  index-only projects by id.
- **Actionable storage errors.** A database that exists but cannot be opened returns
  `storage_error` with `error.data = {dataDir, dbPath, storage:{kind, writable, dbExists},
  projects}` instead of an empty list, so the launcher can show the recoverable projects
  and offer a writable directory.
- **`literature.sources` / `literature.search`.** Crossref and OpenAlex via `reqwest`
  blocking with the rustls backend, 15 s timeout, descriptive `User-Agent`, no keys or
  cookies. Validation happens before any network I/O; provider failures are reported per
  source while the method still returns `ok: true`.
- **`papers.import`.** Writes the core's own `papers` table (created additively) or an
  existing legacy desktop-shaped `papers` table, filling `authors_json`/`created_at` and the
  legacy desktop-compatible `authors`/`added_at`/`updated_at` columns when present. Dedupe is
  by normalized DOI, then by normalized title.

The `reqwest` dependency is pinned to 0.11 with `rustls-tls` on purpose: 0.11 links
rustls 0.21 + ring, which cross-compiles with MinGW from Fedora. Newer reqwest versions
default to aws-lc-rs and expect a CMake/C toolchain that complicates the Windows/MinGW
cross build. `cargo test` never performs network I/O; the provider parsers are tested
against JSON fixtures in `sciark-core/tests/fixtures/`.

## M2.1: `papers.list`

M2.1 shipped `core.version` `0.3.0` (contract still `1`). `papers.list` reads one
project's paper library without writing or migrating anything:

- Params: `{ "projectId": string, "limit"?: number, "offset"?: number }`. `projectId`
  is required and non-empty; `limit` defaults to `50` and must be `1..=200`; `offset`
  defaults to `0` and must be `>= 0`. Anything else is `invalid_params`.
- Result: `{ "total": number, "papers": PaperSummary[] }`, where `total` is the
  project-wide count ignoring `limit`/`offset` and every paper carries
  `id,title,authors[],year,venue,doi,abstract,source,citationCount,tags[],addedAt,
  hasPdf,pdfSize`. `hasPdf`/`pdfSize` describe stored attachment metadata (`false`/`0`
  for legacy rows) and never probe the filesystem; see the M2.2 section.
- Ordering is stable: `added_at DESC, id ASC`; a native table without `added_at` uses
  its `created_at`. `total` comes from a count query on the same connection.
- The read is schema-tolerant. A missing database file or missing `papers` table is an
  empty page (`total: 0`, `papers: []`), never a schema migration. An legacy desktop-shaped
  table with extra columns is mapped without touching those columns; `authors`/`tags`
  JSON falls back to `[]`, and `citationCount` is always an integer (0 when the column
  is absent or `NULL`). A table missing `id`/`project_id`/`title` is `storage_error`.
- An unknown `projectId` is also an empty page rather than `not_found`: launcher
  index-only projects have no database row, and a valid project can legitimately have no
  papers yet.

`platforms/shared/native-m2_1.sample.json` holds reference request/response payloads.

## M3: `drafts.list`, `drafts.get` and `drafts.save`

M3 shipped `core.version` `0.4.0` (contract still `1`). It adds the writing-cabin surface
for the native clients; every earlier payload keeps its shape:

- **`drafts.list`** — `{ "projectId": string }` → `{ "drafts": DraftSummary[] }`, where
  every summary is `{id,title,updatedAt,templateId?,wordCount,sectionCount}`. Ordering is
  `updated_at DESC, id ASC`. A missing database/table or a project without drafts is an
  empty list (no schema is created); an unknown project is also empty, like
  `papers.list`, because launcher index-only projects have no native rows. There is no
  paging in M3: the writing cabin loads one project's drafts.
- **`drafts.get`** — `{ "projectId": string, "draftId"?: string }` → `DraftDocument`.
  With no `draftId` (or a blank one) the newest draft is returned; a missing database,
  table, draft or a draft owned by another project is `not_found`. Malformed stored
  `sections` JSON reads as `[]`, not an error.
- **`drafts.save`** — `{ "projectId": string, "draft": {id?,title,sections,latexSource?,templateId?} }`
  → the stored `DraftDocument`. `sections` is a required array (0..=200); an empty array
  is a valid blank draft. Section `key`/`title` are non-empty and ≤120/≤300 characters,
  `content` is ≤1,500,000 characters, `title` is ≤300 and blank becomes `未命名文稿`,
  `latexSource` is ≤8,000,000 characters, `templateId` is ≤120 and `id` is ≤80. A blank
  id generates a UUID v4; an id owned by another project is `invalid_params`. The project
  must exist in the native database, else `not_found`. Validation happens before the
  database is opened.
- **Storage.** The first save creates a minimal `drafts` table additively
  (`id,project_id,title,sections,latex_source,template_id,created_at,updated_at` plus
  `idx_sciark_drafts_project`); an existing legacy desktop-shaped table is extended with only
  the columns it lacks. No column or table is dropped. legacy desktop-only
  `template_name`/`template_plan`/`longform` are preserved untouched, and `created_at`
  is preserved on update. Omitting `templateId` clears `template_id`, matching legacy desktop
  `saveDraft`.
- **Word counts are computed by the core.** A CJK character counts as one, a maximal run
  of other alphanumeric characters counts as one, and whitespace/punctuation count as
  zero. Section `wordCount` counts its `content`; the summary `wordCount` is the sum over
  sections. LaTeX source is not counted, matching the legacy desktop writing page total. This
  intentionally differs from legacy desktop's renderer character count
  (`text.replace(/\s+/g, '').length`).

`platforms/shared/native-m3.sample.json` holds reference request/response payloads, and
`core/scripts/smoke-m3.ps1` exercises them through the C ABI.

## M3.1: `latex.status` and `latex.compile`

M3.1 shipped `core.version` `0.4.1` (contract still `1`). Typesetting is optional and
desktop-only; the draft remains the source of truth and compilation never mutates it:

- **`latex.status`** — `{}` → `{available,engine,binary,cacheDir,reason}`. `engine` is
  always `"tectonic"`. The binary comes from `SCIARK_TECTONIC` (must be an absolute,
  executable path) or `tectonic`/`tectonic.exe` on `PATH`; the cache directory comes from
  `SCIARK_TECTONIC_CACHE`, else `<dataDir>/tectonic-cache`. Missing or unusable engines
  return `available:false` with a human-readable `reason` and `binary:null`. The method
  never opens the database and has no side effects.
- **`latex.compile`** — `{source:string, documentId?:string}` → `LatexCompileResult`.
  `source` is required, must not be empty and is capped at 1,500,000 characters;
  `documentId` is accepted for correlation and ignored. Compilation spawns Tectonic
  directly (argv, never a shell) with `--keep-logs --outdir <tempdir> <tempdir>/main.tex`
  in a fresh `sciark-latex-<uuid>` directory, sets `TECTONIC_CACHE_DIR`, and removes the
  directory afterwards. It is serialized per process and times out after 75 seconds.
- **Success/failure.** A successful run returns `compiled:true`, a standard-base64
  `pdfBase64`, the combined stdout/stderr/`main.log` tail (30,000 characters), parsed
  `errors` and `durationMs`. A LaTeX error is still a successful transport:
  `ok:true, compiled:false` with the log and `{line?,message}` entries parsed from
  `main.tex:<line>:` and `! ...` lines (warnings filtered, deduped, ≤500 characters,
  ≤12 entries). `pdfBase64` is omitted when no PDF was produced.
- **Transport errors.** A missing/unusable binary is `engine_unavailable` with
  `data.reason`; exceeding the timeout is `compile_timeout`. Invalid source (empty or too
  long) is `invalid_params` before the engine is touched.
- **Android.** The target is hard-disabled at compile time via
  `cfg!(target_os = "android")` in addition to `SCIARK_NO_TECTONIC`; it reports
  `available:false, reason:"typesetting is desktop-only in M3.1"`, so clients keep the
  source editor usable instead of faking a preview.
- **No new C ABI or database surface.** Both methods travel through `sciark_core_invoke`
  like every other request; nothing is written to `sciark.db`, the project folder or the
  draft.

`platforms/shared/native-m3_1.sample.json` holds reference request/response payloads for
available/unavailable status, Android, compile success/failure and the two transport
errors. `sciark-core/tests/m3_1_latex.rs` exercises the real dispatcher with a stub
Tectonic executable, including success, parsed failure and timeout; the Rust test suite
does not require a real Tectonic installation.

## M3.2: templates, draft history and bibliography

M3.2 shipped `core.version` `0.5.0` (contract still `1`). The additions are read helpers
plus one additive table for history:

- **`drafts.templates`** — `{}` → `{templates:[DraftTemplate]}`. Always contains
  `article-en`, `ctexart-zh`, `report` and `ieee`, in that order, with complete static
  `latexSource` strings, `language` `en`/`zh` and an initial `sectionTitles` outline. No
  database or file-system access; all four compile with Tectonic without external files.
- **`drafts.versions`** — `{projectId,draftId}` → `{versions:DraftVersionSummary[]}`.
  Requires the draft to exist; a missing `draft_versions` table is an empty history.
  Newest first, at most 30 rows, with core-recomputed `wordCount`. Older legacy desktop rows
  (which have no `title`) fall back to the draft's current title.
- **`drafts.snapshot`** — `{projectId,draftId,label?}` → `{version}`. Stores the current
  title, sections JSON, `latexSource` and `templateId` under a UUID v4 id. The label is
  trimmed (≤120 characters, blank → `未命名快照`). It never mutates the draft.
- **`drafts.restore`** — `{projectId,draftId,versionId}` → `{draft}`. The version must
  belong to the draft. Restores title/sections/LaTeX/template id, recomputes section
  word counts, preserves `createdAt` and legacy desktop-only columns, refreshes `updatedAt`,
  and never deletes history. There is no implicit pre-restore snapshot; clients create
  one when they want an undo point.
- **`papers.bibtex`** — `{projectId,ids}` → `{entries:[{paperId,key,bibtex}],
  thebibliography}`. Accepts 0–200 ids (trimmed, deduped, order preserved), reads the
  existing `papers` table with legacy desktop/native tolerance, and returns deterministic
  keys (first-author surname + year + first title word, `a`/`b`/... on collision),
  complete `@article`/`@inproceedings` entries and a self-contained
  `thebibliography` block for `latex.compile`. All strings are LaTeX-escaped.

Schema additions are additive: `draft_versions` gets the native `title` column when an
older legacy desktop table lacks it, plus an index; existing legacy desktop columns
(`template_name`, `template_plan`, `longform`) are never dropped or rewritten. Reference
payloads are in `platforms/shared/native-m3_2.sample.json`; tests are in
`sciark-core/tests/m3_2.rs`. A cold Tectonic bundle download can exceed the 75-second
compile budget; pre-warm `SCIARK_TECTONIC_CACHE` before the first in-app compile.

## M3.3: annotations, flattened PDFs and citation nodes

M3.3 shipped `core.version` `0.10.0` (contract still `1`). PDF flattening uses `lopdf`
pinned to `0.36` with default features off — `0.36` is the newest release whose MSRV
(1.74) still fits this workspace, and the default `chrono`/`jiff`/`rayon`/`time`
features are not needed.

- **`papers.annotations`** — `{projectId,paperId}` → `{annotations:PaperAnnotation[]}`.
  Ordered by page, then creation time, then id. A missing database, a missing table or an
  unknown paper is an empty list, never an error, so legacy profiles stay readable and
  read-only calls remain side-effect free.
- **`PaperAnnotation`** — `id`, `paperId`, `page` (1-based), `kind`
  (`highlight|ink|note|rect`), `color` (`#rrggbb`, default `#f2c14e`), `opacity`
  (default `0.35`, clamped to `0.05..1.0`), `rect {x,y,w,h}`, `quads [{x,y,w,h}]`,
  `points [{x,y}]`, `strokeWidth` (default `0.003`, clamped to `0.0005..0.02`),
  `note`, `quote`, `createdAt`, `updatedAt`. Geometry is normalized to the displayed page
  box (`0..1`, origin top-left), so it survives zoom and HiDPI rendering; `rect` is
  required for `highlight`/`rect`/`note` and stays `null` for `ink`, `quads` defaults to
  `[rect]`, and `points` is required for `ink` with 2–4000 finite points. `note`/`quote`
  are trimmed and capped at 2000 characters.
- **`papers.saveAnnotation`** — `{projectId,paperId,annotation}` → `{annotation,
  annotations}`. Upserts by `annotation.id` (an empty/absent id becomes a UUID v4) and
  keeps `createdAt` on update. The project and the paper must exist (`not_found`);
  malformed payloads are `invalid_params` and never write.
- **`papers.deleteAnnotation`** — `{projectId,paperId,id}` → `{deleted,annotations}`.
  Deleting an unknown id answers `deleted:false` idempotently and is never an error.
- **`papers.annotatedPdf`** — `{projectId,paperId}` → `{path,pages,annotations}`. Writes
  a copy to `<project dir>/exports/<paperId>-annotated.pdf` and never touches the stored
  attachment; the path is absolute, `pages` is the document page count and `annotations`
  counts the marks that were actually drawn (marks on pages the document does not have
  are skipped). Highlights and rects become translucent fills, ink becomes a polyline,
  notes get a small filled marker. Translation is rotation aware: it uses the inherited
  `/Rotate`, `CropBox`/`MediaBox` and origin offset, appends one uncompressed content
  stream per page, and adds the alpha only to that page's cloned `/Resources`
  (`/ExtGState`), so other pages are untouched. With no marks to draw the export is a
  byte-identical copy. A missing attachment is `not_found`; an unparsable or encrypted
  PDF is `internal_error` with an English message for logs/telemetry.
- **`drafts.citations`** — `{projectId,draftId}` → `{citations:CitationNode[]}`, oldest
  first. **`CitationNode`** — `id`, `paperId`, `marker`, `key`, `prefix`, `suffix`,
  `locator`, `createdAt`. **`drafts.saveCitation`** — `{projectId,draftId,citation}` →
  `{citation,citations}`. Upserts by `citation.id`; the draft and the paper must exist
  (`not_found`). When `marker` is omitted the core computes `[P<n>]`, where `n` is the
  paper's 1-based position in `papers.list`, so the client never has to agree on an
  ordering. `marker`/`key`/`prefix`/`suffix`/`locator` are trimmed and capped at 200
  characters. **`drafts.deleteCitation`** — `{projectId,draftId,id}` →
  `{deleted,citations}`, idempotent like annotations.

Schema additions are additive and created on first write only: `paper_annotations` and
`draft_citations` are separate tables, so no existing column is dropped or rewritten.
Reference payloads are in `platforms/shared/native-m3_3.sample.json`; tests are in
`sciark-core/tests/m3_3.rs` and build real PDFs with `lopdf` to reopen the export.

## M2.2: PDF import and read

M2.2 extends the M2 paper surface with local PDF attachments. It ships in
`core.version` `0.6.0` (contract still `1`) after M3.2, so the section is kept next to the
paper docs rather than in release order:

- **`papers.importPdf`** — `{projectId,sourcePath,title?,authors?,year?,doi?}` →
  `{paperId,title,hasPdf,pdfSize,duplicate}`. `sourcePath` must be a readable,
  non-empty regular `.pdf` of at most 50 MiB. The file is copied to
  `<dataDir>/attachments/<uuid>.pdf` with a temporary file and atomic rename; the source
  is never moved or modified. The project must exist before anything is written.
- **Duplicates.** Matching is scoped to the project, DOI first and then a normalized
  title. A duplicate returns the existing id and title, rewrites only its attachment
  columns (`pdf_path`, `pdf_size`, and `updated_at` when present), and sets
  `duplicate: true`; bibliographic fields are preserved. A new paper is inserted with
  `source: "pdf"` and a UUID v4 id.
- **`papers.pdf`** — `{projectId,paperId}` → `{path,size,fileName}`. The paper must belong
  to the project and the attachment must still exist on disk; otherwise `not_found`. The
  path is absolute, `size` is the current on-disk size, and `fileName` is the stored
  `<uuid>.pdf` basename. It is a read-only call and never copies or changes a file.
- **Metadata.** `papers.list` always emits 13 keys, adding `hasPdf` (bool) and `pdfSize`
  (number, `0` when absent). Both come from the stored row, not a filesystem probe.
- **Storage.** `papers` gains `pdf_path TEXT` and `pdf_size INTEGER` additively; older
  legacy desktop/native tables are extended in place and every other column is preserved.
  Missing `id`/`project_id`/`title` still reports `storage_error`.

`platforms/shared/native-m2_2.sample.json` holds reference payloads;
`core/scripts/smoke-m2_2.ps1` exercises import, duplicate attach, read and the 13-key list
through the C ABI, and `sciark-core/tests/m2_2_pdf.rs` covers legacy/legacy desktop schemas,
invalid inputs and cleanup.

## M2.4: campus registry and WebVPN derivation

M2.4 bundles the national campus registry and exposes it over the same JSON-RPC surface;
`core.version` is `0.10.0` since M3.3 (it moved to `0.9.0` at M2.5; contract still `1`). Both `resources/campus/university-wvpn.json`
(3,278 schools, 30 platforms, 8,730 verified entries) and `database-map.json` are embedded
with `include_str!` and parsed once behind a `OnceLock`; no network or credentials are used.

- **`campus.registry`** — `{}` → `{schema,generatedAt,stats,platforms}`. The platform
  catalogue is complete; `stats` reports 3,278 schools, 835 with WebVPN, 291 with verified
  entries, 993 with CARSI and 8,730 entries.
- **`campus.searchSchools`** — `{query?,limit?,filter?}` → `{query,total,schools}`. Ranking
  is exact name 100, name prefix 80, name substring 60, exact alias 70, alias substring 40,
  root domain 30 and WebVPN-host substring 20, with ties by name. `filter` is
  `all`/`webvpn`/`carsi`/`none`; `limit` defaults to 30 and is clamped to 200.
- **`campus.school`** — `{name}` → `CampusSchoolDetail` with roots, aliases, CARSI, VPN,
  verified entries and `templates`. The templates map holds `campus-db-1`…`campus-db-30`
  plus `cnki`, `wanfang` and `scholar`; it is empty when the school has no WebVPN host.
  Unknown names are `not_found`.
- **`campus.deriveEntry`** — `{vpnHost,key?,target}` → `{url,token,host,path}`. The wengine
  token is derived in pure Rust (`core/sciark-core/src/campus/aes.rs`, AES-128 + CFB128, no
  new crates): `hex(key) + hex(AES-128-CFB(key=iv=key, target host))`. The key defaults to
  `wrdvpnisthebest!` and must be exactly 16 bytes.
- **`campus.selectedSchool` / `campus.applySchool`** — the first returns the persisted
  selection or `null`; the second derives all templates and stores the legacy desktop
  `CampusSchoolSelection` under `campus.school` in `settings.json`. Other settings keys are
  preserved and the write goes through a temporary file plus rename.
- **`campus.pageSchemaContract`** — `{}` → the Gate M4 vocabulary: the ten selector field
  names (`queryInputSelector`, `submitSelector`, `itemSelector`, `titleSelector`,
  `linkSelector`, `authorsSelector`, `yearSelector`, `venueSelector`, `abstractSelector`,
  `nextPageSelector`), the `heuristic|ai|user` provenance enum, and the 0–1 confidence range.
  legacy desktop does the DOM probe/AI refinement; the core only publishes the shape.

`platforms/shared/native-m2_4.sample.json` holds reference payloads;
`core/sciark-core/tests/m2_4.rs` covers the registry stats, the QUST templates, both token
vectors, search ranking/filter/limit, the unknown-school error, settings round-trip and the
page-schema vocabulary.

## M2.5: campus page schemas

M2.5 adds the persistence and deterministic half of Gate M4: `core.version` was `0.9.0`
at M2.5 and is `0.10.0` since M3.3 (contract still `1`, the M2.4 registry is unchanged). legacy desktop still owns the DOM probe and
the optional AI refinement; the native core turns a probe into a heuristic schema and
stores the result in `settings.json`.

- **`campus.proposePageSchema`** — `{probe}` → `{schema,confidence,notes}`. Deterministic:
  the first form with a search-like input (`name`/`placeholder`/`selector` containing
  keywords such as `query`, `search`, `检索`, `关键词`, or a standalone `q` token) supplies
  `queryInputSelector`/`submitSelector`; the candidate group with at least three items and
  the most sample titles supplies `itemSelector`; `titleSelector`/`linkSelector` point at
  the densest link inside it, and sibling-cell selectors are appended for
  authors/year/venue/abstract plus a pager selector for the next page. Confidence starts at
  0.15 with bonuses for a search input, a submit control, an item container and a title
  link, penalties for a login wall, a captcha and an empty probe, then is clamped to
  `0.2`–`0.9` and rounded to two decimals. `generatedBy` is always `heuristic`; the notes
  are Chinese sentences. A probe without `url` is `invalid_params`. The id is `page-` plus
  an FNV-1a hash of the URL, so re-probing a page upserts the same row.
- **`campus.pageSchemas` / `campus.savePageSchema` / `campus.deletePageSchema`** — read,
  upsert and delete schemas under `campus.pageSchemas` in `settings.json`, using exactly
  the legacy desktop `CampusPageSchema` keys. Saving strips unknown fields, trims every string,
  truncates selectors to 400 characters, generates a UUID when `id` is empty, upserts by
  `id`, and keeps the newest 100 entries. The write goes through the same
  temporary-file-plus-rename as `campus.applySchool` and preserves every other key;
  malformed settings are never overwritten (`storage_error`). Deleting a blank or missing
  `id` is `invalid_params`; deleting an unknown id reports `deleted:false`.

`platforms/shared/native-m2_5.sample.json` holds the probe fixture and reference payloads;
`core/sciark-core/tests/m2_5.rs` covers the selector heuristics, the login-wall/captcha
penalties, invalid params, persistence round-trip, upsert, the 100-entry cap, selector
trimming and the legacy desktop payload shape.

## Storage and environment

Resolution order for the database:

1. `SCIARK_DB_PATH` — explicit SQLite file.
2. `SCIARK_DATA_DIR` (or the legacy desktop-compatible alias `SCIARK_USER_DATA`) —
   `sciark.db` inside that directory.
3. Platform data directory, matching the legacy desktop client:
   - Windows: `%APPDATA%\SciArk`
   - macOS: `~/Library/Application Support/SciArk`
   - Linux: `$XDG_CONFIG_HOME/SciArk`, else `~/.config/SciArk`

`settings.json` is read from the data directory; `ui.theme`, `locale`, `onboarded` and the
optional `campus.school` selection are used. Unknown themes fall back to `voyage`, unknown
locales to `zh-CN`. Since M2.4, `campus.applySchool` writes the selection atomically while
preserving every other key; malformed or oversized settings are never overwritten. Since
M2.5 the same file carries `campus.pageSchemas` (at most 100 entries) written by
`campus.savePageSchema`/`campus.deletePageSchema`. Secrets (`secrets.bin`, OS keychain) are
never opened.

Typesetting has its own environment, independent of the database:

- `SCIARK_TECTONIC` — optional absolute path to the Tectonic executable. Without it, the
  core looks for `tectonic` (`tectonic.exe` on Windows) on `PATH`.
- `SCIARK_TECTONIC_CACHE` — optional cache directory; defaults to
  `<dataDir>/tectonic-cache`. The directory is created on the first compile.
- `SCIARK_NO_TECTONIC` — build-time switch that disables typesetting; Android is disabled
  even without it.

Schema policy (additive only):

- If the database has no `projects` table, the legacy desktop-compatible table is created.
- If it exists, missing columns are added with the same defaults the legacy desktop
  `SciArkDB.migrate()` uses (`ALTER TABLE ... ADD COLUMN`). Existing rows, indexes and
  other tables are never dropped, renamed or rewritten.
- A table without `id`/`title` is reported as `storage_error` instead of being rebuilt.
- The `drafts` table follows the same policy: created on the first save, extended only
  with missing columns, never dropped or rewritten. A `drafts` table without
  `id`/`project_id`/`title` is `storage_error`.
- `draft_versions` follows the same policy: created on the first snapshot, extended with
  the native `title` column when needed, and never rebuilt. legacy desktop-only columns
  (`template_name`, `template_plan`, `longform`) are preserved. A `draft_versions` table
  without `id`/`draft_id`/`label` is `storage_error`.
- The `papers` table follows the same policy: created on import, and extended with
  `authors_json`, `created_at`, `pdf_path`, `pdf_size` and the other shared columns when
  a legacy desktop table lacks them. Existing rows and legacy desktop-only columns are never
  rewritten; a table without `id`/`project_id`/`title` is `storage_error`.
- `PRAGMA journal_mode` is never changed; a 5 s busy timeout tolerates a running
  legacy desktop instance.

## C ABI

```c
int32_t sciark_core_invoke(const char *request_utf8, char **response_utf8_out);
void    sciark_core_free(char *response_utf8);
const char *sciark_core_version(void);
```

- `0` — a JSON response was written (including `ok:false` method errors).
- `1` — the request envelope could not be decoded; the response carries
  `invalid_request`.
- `2` — the core panicked; the response carries `internal_error`.

Callers must release the response with `sciark_core_free`, also when the status is
non-zero. `sciark_core_free(NULL)` is a no-op. The functions are thread-safe; each
invocation opens its own connection. `platforms/shared/sciark_core.h` carries the same
declarations.

Request/response shape and error codes: `protocol/native-core-v1.md`.

`core/scripts/smoke-abi.ps1` exercises this contract on Windows: it loads the DLL,
checks `sciark_core_version()`, then dispatches `projects.create`, `projects.list`,
`app.bootstrap` and a malformed request against a throwaway database.
`core/scripts/smoke-m2.ps1` adds the M2/M2.1 surface: `literature.sources`, a double
`papers.import` (import then duplicate), `papers.list` (mapping, ordering and paging) and
the typed `storage_error` payload. `core/scripts/smoke-m3.ps1` adds the M3 surface:
schema-tolerant empty reads, a blank draft, a CJK draft with computed section counts,
update round-trips, ordering, `get` with and without `draftId`, and invalid payloads.
M3.1 adds no new C ABI export: `latex.status`/`latex.compile` are exercised by
`sciark-core/tests/m3_1_latex.rs` through the same dispatcher, with a stub Tectonic
executable so the suite does not depend on a real installation.
`core/scripts/smoke-m3_2.ps1` adds the M3.2 surface through the same C ABI: the static
template catalogue, a draft snapshot, version listing, a restore that preserves
`createdAt`, import/list of papers and deterministic BibTeX output.
`core/scripts/smoke-m2_2.ps1` adds the PDF surface: a real PDF is imported, listed with
`hasPdf`/`pdfSize`, read back through `papers.pdf`, then attached to the same paper by DOI
(duplicate) and by normalized title; invalid sources and unknown projects are checked.

```powershell
pwsh core/scripts/smoke-abi.ps1
pwsh core/scripts/smoke-abi.ps1 -DllPath C:\build\sciark_core.dll
pwsh core/scripts/smoke-m2.ps1
pwsh core/scripts/smoke-m2_2.ps1
pwsh core/scripts/smoke-m3.ps1
pwsh core/scripts/smoke-m3_2.ps1
```

### C# (WinUI 3)

```csharp
using System;
using System.Runtime.InteropServices;

internal static class SciArkCore
{
    private const string Dll = "sciark_core";

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    private static extern int sciark_core_invoke(
        [MarshalAs(UnmanagedType.LPUTF8Str)] string requestUtf8,
        out IntPtr responseUtf8);

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    private static extern void sciark_core_free(IntPtr responseUtf8);

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr sciark_core_version();

    public static string Invoke(string requestJson)
    {
        var status = sciark_core_invoke(requestJson, out var pointer);
        if (pointer == IntPtr.Zero)
            throw new InvalidOperationException($"core status {status} returned no response");
        try
        {
            return Marshal.PtrToStringUTF8(pointer) ?? string.Empty;
        }
        finally
        {
            sciark_core_free(pointer);
        }
    }

    public static string Version() =>
        Marshal.PtrToStringUTF8(sciark_core_version()) ?? string.Empty;
}
```

Ship `sciark_core.dll` next to `SciArk.WinUI.exe` (for unpackaged builds) and make sure
the build copies it for the target architecture.

### Android (JNI)

The JNI crate exports one function, `Java_com_sciark_core_NativeCore_invoke`:

```kotlin
package com.sciark.core

object NativeCore {
    init { System.loadLibrary("sciark_jni") }
    external fun invoke(request: String): String
}
```

Build the cdylib for the device ABI and package it as `libsciark_jni.so` (for example
under `app/src/main/jniLibs/arm64-v8a/`). The JNI entry point is
`cargo build --release -p sciark-jni --target aarch64-linux-android`; see
`core/sciark-jni/src/lib.rs` for the NDK linker notes. M3.1 typesetting is disabled for
Android both by `SCIARK_NO_TECTONIC=1` and by the `target_os = "android"` cfg:
`latex.status` returns `available:false` with the exact desktop-only reason, and the JNI
ABI is unchanged.

### Linux (GTK 4)

Link `sciark-core` as a crate (`sciark-core = { path = "../../core/sciark-core" }`) and
call `sciark_core::Core::from_env().dispatch(&request)`. No FFI boundary is needed, but
the JSON envelope stays identical so payload handling is shared with the other clients.

## Verification

Last verified on 2026-11-24 (M3.3) for the Rust test suite and clippy, and on 2026-11-22
(M2.5) for the cross builds, on Windows against the Fedora 43 WSL cross build (Rust 1.96):

| command | outcome |
| --- | --- |
| `cargo test --offline` | 211 passed, 0 failed (75 unit, 14 contract, 7 C ABI, 9 `papers.list`, 9 `m2_2_pdf`, 8 `m2_3`, 10 `m2_4`, 9 `m2_5`, 7 literature, 5 papers, 8 storage, 13 `drafts`, 5 `m3_1_latex`, 13 `m3_2`, 19 `m3_3`) |
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --offline --all-targets -- -D warnings` | clean |
| `cargo build --release --target x86_64-pc-windows-gnu` | `sciark_core.dll` (15,270,129 B), `sciark-cli.exe` (15,341,925 B), `libsciark_core.dll.a` (2,944 B) under `target/x86_64-pc-windows-gnu/release/`; the staged `target/release/sciark_core.dll` is byte-identical, SHA-256 `92F56E5CE6FC2C902EDE61D7CF346D8AEE953426D07BB118D33F0B9D3C8D341C` |
| `cargo build --release -p sciark-jni --target {aarch64,x86_64}-linux-android` | `libsciark_jni.so` 11,820,968 B (arm64-v8a) and 11,647,048 B (x86_64), NDK r27 API 26; SHA-256 `FC933EE7CE801D4B2098F119EEA454C0FA2F09BE47F82CE265A82B61C71C8A27` / `DDB80C211B71B8C29776203912CA9E74477A600B7BAD9B841CA57741A1A9B4E8`; both export `Java_com_sciark_core_NativeCore_invoke` |
| `pwsh core/scripts/smoke-abi.ps1` | all 12 ABI checks pass (version 0.6.0; status 0 round-trip; malformed request → status 1) |
| `pwsh core/scripts/smoke-m2.ps1` | catalogue, import dedupe, `papers.list` mapping/paging and typed `storage_error` checks pass through P/Invoke |
| `pwsh core/scripts/smoke-m2_2.ps1` | PDF import, duplicate attach by DOI/title, 13-key list, `papers.pdf`, blank-title fallback, unknown project/paper and missing-file handling pass through P/Invoke (38 checks) |
| `pwsh core/scripts/smoke-m3.ps1` | draft list/get/save, blank and CJK drafts, update/createdAt, ordering and invalid payloads pass through P/Invoke (35 checks) |
| `pwsh core/scripts/smoke-m3_2.ps1` | template catalogue, snapshot/versions/restore, identity preservation, BibTeX keys/ordering/escaping and invalid payloads pass through P/Invoke (48 checks) |
| WinUI `NativeCore` probe (M2 build) | `Ready 0.2.0 / contract 1`; `core.version` and `app.bootstrap` round-trip against a temp database |
| WinUI M2 client, live run | `literature.search("microplastic sedimentation", 2 sources, limit 10)` → 10 results after merging 5 duplicates, per-source reports Crossref ok/20 hits, OpenAlex ok/20 hits; `papers.import` → `imported:1, duplicates:0`; read-only `%APPDATA%\SciArk` DB → `storage_error` with `dataDir/dbPath/storage{kind,writable,dbExists}` + 5 index projects. Screenshots: `platforms/windows/docs/screenshots/{radar,radar-import,storage-error}.png` |

`x86_64-w64-mingw32-objdump -p sciark_core.dll` lists exactly the three exported
functions and only system-import DLLs (`kernel32`, `msvcrt`, `ntdll`, `WS2_32`,
`USERENV`, `advapi32`, `bcrypt`, `bcryptprimitives`, `api-ms-win-core-synch-l1-2-0`),
so no MSVC redistributable is required.

The M3.3 iteration re-ran `cargo test --offline` (211 passed, see above) and
`cargo clippy --offline --all-targets -- -D warnings` on 2026-11-24. The M3.4 iteration
re-ran the same commands (244 passed, 85 lib + 14 contract + 7 ffi + 9/9/8/10/9/7/5/8
per contract mate + 5/13/19/23/13 per milestone suite). The DLL/JNI rows
still describe the M2.5 artifacts; the M3.3/M3.4 `sciark_core.dll` and Android
`libsciark_jni.so` are rebuilt and re-checked separately, and neither milestone adds a
new C ABI export (annotations, citations, bibliography and renumbering travel through
the same JSON `dispatch` entry point).

## M3.4: annotation editing, bibliography and renumbering

M3.4 shipped `core.version` `0.11.0` (contract still `1`). No new crates: the
bibliography renderer reuses the existing `bibtex` helpers, which were widened to
`pub(crate)` and split into a lenient `fetch_papers_optional` loader.

- **`papers.annotatedPdf`** now takes optional `pages` (1-based, duplicates collapse to
  their first occurrence) and `includeNotes` (default `true`). `includedPages` reports
  the real output order — `[]` for a full export, `[3,1]` for a reordered subset. Page
  selection is best-effort: a flat `/Pages` parent is reordered as requested, a nested
  tree falls back to document order and `includedPages` still tells the truth. A
  zero-annotation full export remains a byte-for-byte copy of the attachment.
- **`drafts.bibliography`** — `{projectId,draftId}` → `{entries,latex,plainText,
  missingPapers}`. Entries are ordered by the first citation in the draft, repeated
  markers of one paper merge into `aliases`, authors beyond six are truncated, and the
  LaTeX block is `\begin{thebibliography}{99}` with `\bibitem` keys escaped (the older
  `papers.bibtex` keeps its `{200}` header). Caps: 500 entries, 2000 chars each.
  Unregistered `[P<n>]` markers are reported in `missingPapers` instead of failing.
- **`drafts.renumberCitations`** — `{projectId,draftId,text}` → `{text,changed,mapping,
  orphans}`. Rewrites only ASCII `[P<n>]` markers in first-appearance order, leaves
  fenced code blocks and `\cite{}` untouched, and is deliberately lenient for an
  unsaved draft (every marker becomes an `orphan`, the text is returned unchanged).
- Typesetting stays client-side: desktop uses `latex.compile`, Android uses its native
  `PdfDocument` and labels the output 「原生 PDF（非 LaTeX）」.

Verification: `cargo test --offline` 244 passed; `cargo fmt --all --check` and
`cargo clippy --offline --all-targets -- -D warnings` clean; `tests/m3_4.rs` (23 checks)
plus `platforms/shared/native-m3_4.sample.json` (4 requests / 8 responses / 6 errors)
pin the wire shapes. Lead re-verified through the CLI: `[P5]`→`[P1]` / `[P1]`→`[P2]`
rewrite with `changed=true`, alias merge into one entry, and a `pages:[3,1]` export that
`pdfinfo` reads as a 2-page A4 file.

## M4.1: AI settings without secrets or sockets

M4.1 shipped `core.version` `0.12.0` (contract still `1`). The core stays offline: it
stores only the non-secret shape of the chosen provider and never accepts, logs or
returns an API key. Each client owns the key (DPAPI / Android Keystore / a 0600 file)
and performs the HTTP call itself.

- **`ai.settings`** — `{}` → `{settings}`. Always complete: missing fields fall back to
  `deepseek` / `https://api.deepseek.com/v1` / `deepseek-chat` / `0.7` / `2048` /
  `false`.
- **`ai.saveSettings`** — `{projectId?, settings}` → `{settings}`. `projectId` is
  optional and only format-checked (AI settings are global). The base URL is trimmed of
  a trailing slash, the model is trimmed, `temperature` is clamped to `0..2` and
  `maxTokens` to `1..32768`; a bad provider or URL answers `invalid_params` with
  `params.settings.<field>` in the message. Only the six `ai` keys are rewritten, so
  `ui`, `campus`, `searchUrls` and unknown keys survive, and the write is atomic.
- `settings.get` / `app.bootstrap` deliberately keep their three-key contract and do
  **not** include `ai`; clients read it through `ai.settings`.

Verification: `cargo test --offline` **261 passed** (88 lib + 14 contract + 7 ffi +
9/9/8/10/9/7/5/8 per contract mate + 5/13/19/23/14/13 per milestone suite);
`cargo fmt --all --check` and `cargo clippy --offline --all-targets -- -D warnings`
clean; `tests/m4_1.rs` (14 checks) plus `platforms/shared/native-m4_1.sample.json`
(2 requests / 4 examples / 2 errors) pin the wire shapes. Lead re-verified through the
CLI: partial `ai` input filled defaults, `custom` + `https://example.com/v1/` + model
`  x  ` + `temperature:5` + `maxTokens:999999` stored as `https://example.com/v1` /
`x` / `2.0` / `32768`, `provider:"nope"` returned
`params.settings.provider must be one of deepseek, openai, custom`, and `ui`, `campus`
and an unknown key were still in `settings.json` afterwards.

## M4.2: the compute-job ledger

M4.2 shipped `core.version` `0.13.0` (contract still `1`). The core is a **ledger**, not
a process supervisor: it stores job rows and has no RPC that starts, stops or observes
a process. Clients spawn scripts and write the outcome back through `jobs.update`.

- **`jobs.create`** — `{projectId, job}` → `{job}`. Validates `kind`
  (`python`/`r`/`shell`), the matching extension (`.py/.pyw`, `.r/.R`, `.sh/.ps1/.bat/.cmd`
  or none), ≤20 args of ≤300 chars, a `1..86400` s timeout (default `900`) and an
  optional project-relative artefacts directory; inserts `queued` with `exitCode:null`,
  `logBytes:0`, `artifacts:[]`.
- **`jobs.list` / `jobs.get`** — newest first, `limit` default `50` / max `200`; an
  unknown id is `not_found`.
- **`jobs.update`** — `{projectId, jobId, patch}` → `{job}`. Status may only move
  `queued → running|cancelled|failed|interrupted` or `running → succeeded|failed|cancelled|interrupted`;
  anything else is `invalid_params` (`job status cannot change from X to Y`) and a
  terminal row never changes again. `logChunk` appends ≤60000 chars per call, keeps at
  most 200000 characters and prefixes `[日志已截断，仅保留最后 200000 字符]\n` once
  truncation occurs, while `logBytes` counts every raw UTF-8 byte (including dropped
  ones). Artifact lists hold ≤200 entries of `{name, bytes}`.
- **`jobs.clear`** — without ids only terminal rows are deleted; **`jobs.reconcileInterrupted`**
  turns leftover `queued`/`running` rows into `interrupted` with
  「客户端上次退出时任务仍在运行」.

Verification: `cargo test --offline` **298 passed** (91 lib + 14 contract + 7 ffi +
9/9/8/10/9/7/5/8 per contract mate + 5/13/19/23/14/34/13 per milestone suite);
fmt/clippy clean; `tests/m4_2.rs` (34 checks) and
`platforms/shared/native-m4_2.sample.json` pin the wire shapes. Lead re-verified through
the CLI: title trimming and the 900 s default, a refused terminal transition, `logBytes`
12, `logBytes=240000` after 4×60000 chars with a 200024-char `logTail`, one reconciled
row, `limit:0` rejected, `clear` removing only terminal rows, `not_found` for an unknown
id, and `kind:"ruby"` / `python` + `.R` rejected with field-specific messages.

Artifacts for 0.12.0: `sciark_core.dll` 17,524,421 B SHA256
`d10486ce938abdf31bbbd031c4c519fe74f13b86d08d5ca03fde4721d92bc373`, CLI 17,596,208 B,
JNI arm64 12,957,160 B / x86_64 12,855,008 B. No new C ABI export: both methods travel
through `dispatch`.

## M4.3: LAN collaboration records

M4.3 shipped `core.version` `0.14.0` (contract still `1`). The core persists the durable
half of LAN collaboration only: discovery (UDP 47899), pairing
(`POST /sciark-lan/v1/pair`), the 32-byte pairing secret and the HMAC-signed reads stay
client-side, and no secret ever reaches this layer.

- **`lan.identity` / `lan.saveIdentity`** — `{}` → `{device, account}` creates the local
  device row on the first call (default name `SciArk`) and returns the single account
  label or `null`; `{name}` renames it with a `1..60` character trimmed name.
- **`lan.saveAccount` / `lan.clearAccount`** — the single `{email, displayName}` label
  (`email` must match `^[^@\s]+@[^@\s]+\.[^@\s]+$` and be ≤200 chars, `displayName` may
  be empty and is ≤60); clearing and re-saving are both idempotent.
- **`lan.createInvite`** — `{projectId, role, ttlMinutes?}` → `{invite}`. Only
  `role:"participant"` is accepted (one owner), the TTL is `5..1440` minutes (default
  `10`) and the eight-character code is drawn from
  `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`, returned exactly once: the table stores only the
  SHA-256 hex of the normalised code.
- **`lan.redeemInvite`** — `{inviteId, code, peer:{deviceId, name, account?}}` →
  `{grant, projectId, projectTitle}`. Codes are upper-cased and stripped of spaces and
  dashes before a constant-time comparison; expired, wrong and already-used codes are
  `invalid_params` with `invite code expired` / `invite code does not match` /
  `invite code already used`, in that order. A successful redemption marks the invite
  used, inserts the `participant` grant and appends `invite.redeemed` in one transaction.
- **`lan.importGrant` / `lan.grants`** — the guest's local copy of a host grant; a
  re-import refreshes the project/title/role/device fields but keeps `createdAt`,
  `revokedAt` and `lastSeenAt`. `lan.grants` is newest first and optionally scoped to one
  project.
- **`lan.revokeGrant` / `lan.transferOwnership`** — revocation stamps `revokedAt` once
  and is idempotent. A transfer must be requested by the project's current owner for an
  active grant in the same project; the target becomes `owner`, every other owner row
  becomes `participant`, and `{ownerGrantId, previousOwnerGrantId}` is returned.
- **`lan.audit`** — newest first, `limit` default `50` / max `200`. Events are
  `invite.created`, `invite.redeemed`, `grant.imported`, `grant.revoked` and
  `ownership.transferred`; details name ids and roles only, never codes or hashes.

Five additive tables carry the records: `lan_identity`, `lan_account` (one row),
`lan_invites`, `lan_grants` and `lan_audit`, created lazily by the write paths like the
other milestones. `lastSeenAt` stays `null` in M4.3 because no heartbeat RPC exists yet.

Verification: `cargo test --offline` **344 passed** (97 lib + 14 contract + 7 ffi +
9/9/8/10/9/7/5/8 per contract mate + 5/13/19/23/14/34/13/40 per milestone suite);
`cargo fmt --all --check` and `cargo clippy --offline --all-targets -- -D warnings`
clean; `tests/m4_3.rs` (40 checks) and
`platforms/shared/native-m4_3.sample.json` pin the wire shapes. The only new crate is
`sha2 0.10` (already in the lockfile) for the invite-code hash; the C ABI is unchanged.

## M5.1: read-only release manifest and update check

M5.1 shipped `core.version` `0.15.0` (contract still `1`). The core owns exactly one
persisted update setting and one read-only check; it never downloads, installs or starts
anything.

- **`app.updateSettings`** — returns `{"settings":{"manifestUrl":"…"}}`; a project without
  the key reports an empty string, and a malformed row degrades to the same JSON shape
  instead of failing the caller.
- **`app.saveUpdateSettings`** — `{manifestUrl}` (empty or missing clears it) trims the
  value, requires an existing absolute local path or an `http(s)` URL of ≤500 characters,
  stores it under `update.manifestUrl` and rewrites no other settings key. It replies with
  `{settings:{manifestUrl}}` holding the value it actually stored.
- **`app.checkUpdate`** — `{manifestUrl?, platform?}` reads the saved URL when the argument
  is absent, accepts a bare local absolute path or `http(s)://…`, caps the manifest at
  `65536` bytes and parses a strict `sciark-release@1` record (`version`, `channel`,
  `assets[platform] = {file, bytes, sha256}`). Versions are compared numerically segment by
  segment, so `0.15.10` > `0.15.9`, and one trailing `.0` does not fabricate an upgrade.
  The result is `{available, current, latest, channel, notes, checkedAt, asset|nil}` with the asset's
  `file`/`bytes`/`sha256` passed through verbatim; `platform` accepts `windows`, `linux` and
  `android` (a manifest without that asset still answers with `asset:null`).
- **Errors** — an unknown platform is `invalid_params` naming the three allowed values; a
  missing local manifest is `not_found`, while an unreadable body, a non-2xx response, a
  DNS/TLS failure or the 10 s timeout map to `network_error` with a Chinese, user-facing
  message.

The ledger is a single `update.manifestUrl` string inside the existing `settings.json`
(no new table). `platforms/shared/native-m5_1.sample.json` pins the request/response
shapes and `tests/m5_1.rs` (21 checks) covers defaults, clear/replace, local file reads,
version ordering, platform mapping, size cap, bad schema and a missing manifest.

Verification: `cargo test --offline` **368 passed** (100 lib + 14 contract + 7 ffi +
9/9/8/10/9/7/5/8 per contract mate + 5/13/19/23/14/34/40/13 per milestone suite + 21
M5.1); `cargo fmt --all --check` and `cargo clippy --offline --all-targets -- -D warnings`
clean. Artifacts: `sciark_core.dll` 18,048,954 B SHA256
`edb3ca106a493a96bcc2bbeee3a3b2b0163465a7fb05f1d92de47f6fa283a9dc`, CLI 18,121,769 B
SHA256 `186e67d6a3296d6ba979dd33afadb88fc56835d65e57a13f269ec71d271a1198`,
JNI arm64 13,410,824 B SHA256
`8f8536986e414a1e8921d7443ac5a23ce56f5aac6f507ec5da215c39b9be31af` and x86_64
13,375,248 B SHA256
`a4c58f91116aef69859cae74427444fcefddb3820e8d778749948d0fe06aa628`. The C ABI is
unchanged; the three methods travel through `dispatch`.

### Environment caveat

On this development machine the local security software (Huorong HipsTray and
Defender) blocks SQLite writes to `%APPDATA%\SciArk` and to freshly built executables
under `%TEMP%` (SQLite reports `unable to open database file`, directory creation
reports `access denied`). Databases under the repository/temp working directories work
normally, and the DLL loaded by an already trusted host process is unaffected. When
running the CLI locally, point it at a writable path:

```powershell
core\target\x86_64-pc-windows-gnu\release\sciark-cli.exe --db .\sciark-test.db projects.list
```

This is a host policy issue, not a core bug; clients should surface `storage_error`
and let the user pick a writable data directory or allowlist the application.
