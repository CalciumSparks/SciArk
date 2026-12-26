# SciArk Native Core Contract v1

This contract is the boundary between the native clients and the shared core. The core is
deliberately transport-neutral: the Windows client calls the Rust `cdylib` through a C ABI,
and Android calls the same core through a thin JNI wrapper. The former Linux/GTK client was
removed in 0.22.0; historical references below describe legacy compatibility only.

## Invocation

```c
int32_t sciark_core_invoke(const char *request_utf8, char **response_utf8_out);
void    sciark_core_free(char *response_utf8);
const char *sciark_core_version(void);
```

- `request_utf8` is a UTF-8 JSON object.
- The return value is `0` on a transported response (including a JSON-level error),
  non-zero only if the request could not be decoded or the core panicked.
- `response_utf8_out` is a heap string allocated by the core and must be released with
  `sciark_core_free`.

Request:

```json
{ "id": "caller-generated-id", "method": "projects.list", "params": {} }
```

Response:

```json
{ "id": "caller-generated-id", "ok": true, "result": {} }
```

Error:

```json
{ "id": "caller-generated-id", "ok": false, "error": { "code": "not_found", "message": "..." } }
```

## Methods (phase 1)

| method | params | result |
| --- | --- | --- |
| `core.version` | `{}` | `{ "version": "0.7.0", "contract": 1 }` |
| `app.bootstrap` | `{}` | `{ "projects": ProjectSummary[], "settings": Settings, "dataDir": string }` |
| `projects.list` | `{}` | `ProjectSummary[]` |
| `projects.open` | `{ "id": string }` | `ProjectSummary` |
| `projects.create` | `{ "title", "field", "question", "summary", "researchType", "stage" }` | `ProjectSummary` |
| `settings.get` | `{}` | `Settings` |
| `literature.campusSources` | `{}` | `{ "sources": CampusSource[] }` |
| `drafts.list` | `{ "projectId": string }` | `{ "drafts": DraftSummary[] }` |
| `drafts.get` | `{ "projectId": string, "draftId"?: string }` | `DraftDocument` |
| `drafts.save` | `{ "projectId": string, "draft": DraftSaveInput }` | `DraftDocument` |
| `drafts.templates` | `{}` | `{ "templates": DraftTemplate[] }` |
| `drafts.versions` | `{ "projectId": string, "draftId": string }` | `{ "versions": DraftVersionSummary[] }` |
| `drafts.snapshot` | `{ "projectId": string, "draftId": string, "label"?: string }` | `{ "version": DraftVersionSummary }` |
| `drafts.restore` | `{ "projectId": string, "draftId": string, "versionId": string }` | `{ "draft": DraftDocument }` |
| `papers.import` | `{ "projectId": string, "records": SearchRecord[] }` | `{ "imported": number, "duplicates": number }` |
| `papers.importRis` | `{ "projectId": string, "ris": string, "source"?: string, "tags"?: string[] }` | `{ "imported": number, "duplicates": number }` |
| `papers.list` | `{ "projectId": string, "limit"?: number, "offset"?: number }` | `{ "total": number, "papers": PaperSummary[] }` |
| `papers.importPdf` | `{ "projectId": string, "sourcePath": string, "title"?: string, "authors"?: string[], "year"?: number, "doi"?: string }` | `{ "paperId": string, "title": string, "hasPdf": boolean, "pdfSize": number, "duplicate": boolean }` |
| `papers.pdf` | `{ "projectId": string, "paperId": string }` | `{ "path": string, "size": number, "fileName": string }` |
| `papers.bibtex` | `{ "projectId": string, "ids": string[] }` | `{ "entries": BibtexEntry[], "thebibliography": string }` |

The phase-2 `papers.*` additions landed in M2 (`papers.import`) and M2.1 (`papers.list`);
M3 adds `drafts.list`, `drafts.get` and `drafts.save` (see the M3 section). M3.1 adds
`latex.status` and `latex.compile`. M3.2 adds templates, draft history and bibliography
helpers (see the M3.2 section). M2.2 adds PDF attachments to the paper surface
(`papers.importPdf`, `papers.pdf`, and `hasPdf`/`pdfSize` on `papers.list`), shipping in
`core.version` 0.6.0; see the M2.2 section. M2.3a adds RIS import and the campus source
catalogue (`papers.importRis`, `literature.campusSources`), shipping in `core.version`
0.7.0; see the M2.3a section. `chat.*` and `jobs.*` remain future.

## Shared types

`ProjectSummary`

```json
{
  "id": "uuid",
  "title": "string",
  "field": "string",
  "question": "string",
  "summary": "string",
  "researchType": "empirical|review|theoretical|secondary|case",
  "stage": "question|literature|design|data|writing|done",
  "filePath": "string|null",
  "updatedAt": "ISO-8601"
}
```

`Settings` (only fields the native launcher needs):

```json
{
  "theme": "voyage",
  "locale": "zh-CN",
  "onboarded": true
}
```

## Storage and upgrade policy

- The core owns the local SQLite database. The existing legacy desktop schema is the reference;
  phase 1 reads the `projects` table and creates a minimal compatible schema if absent.
  M3 adds a `drafts` table on the first `drafts.save`; reads never create or migrate it.
  M3.2 adds a `draft_versions` table on the first `drafts.snapshot`; its reads also never
  create it, and the native `title` column is added additively to older legacy desktop tables.
  M2.3a adds `tags_json`, `citation_count`, `institutions_json` and `accession` to
  `papers` on the first RIS import; its `papers.list` reads stay additive and never
  migrate a legacy table.
- Never write credentials, API keys, cookies, or WebVPN tokens into the repository or logs.
- Native clients must not read/write the SQLite file directly.

## Error codes

`error.code` is stable for contract v1: clients branch on it and must not parse
`error.message` (English, for logs only; it may contain local file paths but never
credentials).

| code | meaning |
| --- | --- |
| `invalid_request` | The envelope is not valid UTF-8 JSON, is not an object, or has no non-empty string `method`. |
| `invalid_params` | `params` is missing a required member or fails the method schema (for example an unknown `researchType`). |
| `unknown_method` | `method` is not part of contract v1. |
| `not_found` | The requested project, draft, draft version or paper does not exist. |
| `storage_error` | The SQLite database could not be opened, migrated, or queried. |
| `engine_unavailable` | `latex.compile` was called but no usable Tectonic binary was found. |
| `network_error` | `app.checkUpdate` could not reach an `http(s)` manifest (transport failure, non-2xx status, or a response over 65536 bytes). |
| `compile_timeout` | `latex.compile` exceeded its 75-second limit. |
| `internal_error` | Unexpected core failure; also used when a panic crosses the C ABI. |

## C ABI status values

| status | meaning |
| --- | --- |
| `0` | A JSON response was written, including `ok: false` errors. |
| `1` | The request envelope could not be decoded; the response carries `invalid_request`. |
| `2` | The core panicked; the response carries `internal_error`. |

When the output pointer is non-null it is always written, so callers must free the
response with `sciark_core_free` even for non-zero statuses. A request that decodes
successfully but calls an unknown method is still status `0`.

## Storage resolution (reference implementation)

The Rust core resolves its database as follows; other hosts must not diverge:

1. `SCIARK_DB_PATH` — explicit SQLite file.
2. `SCIARK_DATA_DIR` (alias `SCIARK_USER_DATA`) — `sciark.db` in that directory.
3. Platform data directory matching the legacy desktop client (`%APPDATA%\SciArk`,
   `~/Library/Application Support/SciArk`, `$XDG_CONFIG_HOME/SciArk`).

Migrations are additive: `CREATE TABLE IF NOT EXISTS projects (...)` plus
`ALTER TABLE projects ADD COLUMN` for columns the legacy desktop reference app added over
time. Existing rows and unrelated tables are never dropped or rewritten. `settings.get`
reads only `ui.theme`, `locale` and `onboarded` from `settings.json`; secret material is
never read.

## Platform mappings

- **Windows / WinUI 3**: C# `NativeCore` P/Invoke wrapper around `sciark_core.dll`
  (`platforms/shared/sciark_core.h` has the declarations, and
  `platforms/shared/native-bootstrap.sample.json` is a reference `app.bootstrap`
  payload).
- **Android / Kotlin**: `NativeCore` object with `external fun invoke(request: String): String`,
  backed by the JNI function `Java_com_sciark_core_NativeCore_invoke` in
  `core/sciark-jni`.
- **Legacy removed client (Linux/GTK)**: removed in 0.22.0 along with its packaging; do not
  expect a client in this repository to link the crate directly.

## M2 additions (`core.version` 0.2.0, contract still 1)

The contract version stays `1`: the methods below are additive and existing payloads do
not change shape. `core.version` reported `{"version":"0.2.0","contract":1}` when M2
shipped; M2.1 bumps it to `{"version":"0.3.0","contract":1}` (see below).

### Launcher fallback: read-only `recent-projects.json`

A profile migrated by the legacy desktop app keeps its project documents in per-project
folders and `recent-projects.json`; its SQLite `projects` table may be empty or the old
`userData/sciark.db` was renamed to `sciark.legacy-<ts>.db`. `projects.list` and
`app.bootstrap` therefore merge the database with the legacy desktop index:

1. The database is authoritative while it can be opened and has rows.
2. Entries of `<dataDir>/recent-projects.json` fill projects the database does not know.
   The descriptor at `entry.filePath` is read when present and contributes the richer
   fields (title, field, stage, researchType); a missing descriptor degrades to the index
   stub.
3. Rows are de-duplicated by id (case-insensitive) and then by normalized path.
4. The index and the descriptors are **never** written, moved, or created by the core.
5. A database that exists but cannot be read is a `storage_error`, never a silent empty
   list.

`projects.open` also finds index-only projects by id (case-insensitive), so the launcher
can open a library even when no database row exists.

### `literature.sources`

Result: `{ "sources": [ { "id", "name", "enabled", "campus", "reason"? } ] }`.

All ids are listed. All nine free, keyless providers are enabled and queried in parallel by
default; the three campus channels remain disabled in the core because they need the user's
own institutional browser session:

| id | enabled | notes |
| --- | --- | --- |
| `crossref` | yes | Crossref REST API |
| `europepmc` | yes | Europe PMC REST search (life sciences) |
| `arxiv` | yes | arXiv Atom API (preprints) |
| `pubmed` | yes | NCBI E-utilities (esearch + esummary + efetch abstract) |
| `openalex` | yes | OpenAlex API (including OA locations) |
| `doaj` | yes | Directory of Open Access Journals API |
| `semanticscholar` | yes | Semantic Scholar Graph API (429 reported as a source error) |
| `google-scholar` | yes | Public Google Scholar result HTML; CAPTCHA/challenge pages stop with a clear error |
| `google-research` | yes | Google institution papers via OpenAlex institution filter |
| `campus-cnki`, `campus-wanfang`, `campus-scholar` | no, `campus: true` | require an institutional browser session; use `literature.campusSources` |

`reason` is a short English string on disabled entries. No provider credentials, API keys,
cookies or scraping bypasses are used.

### `literature.search`

Params: `{ "query": string, "sources"?: string[], "limit"?: number }`.

- `query` must contain at least 2 and at most 500 characters, else `invalid_params`.
- `sources` defaults to all nine enabled free providers (`crossref`, `europepmc`, `arxiv`,
  `pubmed`, `openalex`, `doaj`, `semanticscholar`, `google-scholar`, `google-research`);
  only enabled providers are accepted, and an unknown or disabled id is `invalid_params`.
- `limit` defaults to 10 and must be an integer in `1..=50`, else `invalid_params`.
- Validation happens before any network I/O.
- Selected providers are queried in parallel with a 15 s per-request timeout and a descriptive
  `User-Agent`; no credentials, cookies, or API keys are sent or stored.
- Query cleanup strips Boolean/field operators and stopwords and adapts syntax for arXiv and
  DOAJ. Each source reports `ok`, `empty` or `error`; a partial failure never fails the method.

Result:

```json
{
  "query": "hydrothermal vent",
  "results": [
    {
      "title": "Hydrothermal vent ecology",
      "authors": ["Ada Lovelace"],
      "year": 2024,
      "venue": "Deep Sea Letters",
      "doi": "10.1000/abc",
      "abstract": "Vents host microbial life.",
      "url": "https://doi.org/10.1000/abc",
      "source": "crossref"
    }
  ],
  "reports": [
    { "source": "crossref", "status": "ok", "count": 8, "ms": 412, "rateLimited": false },
    { "source": "openalex", "status": "error", "count": 0, "ms": 15002, "message": "…", "rateLimited": false, "suggestion": "该来源暂时不可用，可稍后重试或换用其他来源。" }
  ],
  "contributions": [
    { "source": "crossref", "beforeDedupe": 8, "unique": 6, "merged": 2 },
    { "source": "openalex", "beforeDedupe": 4, "unique": 2, "merged": 2 }
  ],
  "totalBeforeDedupe": 12,
  "totalUnique": 8,
  "duplicatesRemoved": 4
}
```

- `results` are normalized: markup removed, DOI lowercased and bare (no `https://doi.org/`
  prefix), abstracts rebuilt from OpenAlex's inverted index and capped at 8000 characters.
- De-duplication is by DOI first and then by a normalized title key; duplicates merge
  missing fields and keep the longer abstract.
- `reports[].status` is `"ok"`, `"empty"`, or `"error"`; `message` is only present for
  errors (sanitized, at most 300 characters). Every report carries `rateLimited`; error
  reports also carry a short `suggestion` classifying rate limits (HTTP 429 / "rate limit" /
  "too many requests") versus network/timeout versus other provider failures.
- `contributions[]` reports, per requested source in request order, how many records arrived
  before de-duplication (`beforeDedupe`), how many survived as unique rows (`unique`) and how
  many were merged into an earlier record (`merged`). `totalUnique` is the de-duplicated count
  before the `limit` truncation; `results` is truncated to `limit`.
- Provider failures do not fail the method: the response is still `ok: true` with the
  successful sources, so a partial result is usable offline-ish.
- `papers.import` accepts exactly these `results` records.

### `papers.import`

Params: `{ "projectId": string, "records": [SearchRecord...] }` (1..=500 records).

- The project must exist in the native database, else `not_found`.
- Each record's `title` must be non-empty; `year` is optional but must be `0..=3000`
  when present; `authors` must be an array of strings. Any violation is `invalid_params`.
- The core creates its own `papers` table additively when absent. If a legacy desktop-shaped
  `papers` table already exists, missing native columns are added and both the native
  (`authors_json`, `created_at`) and legacy desktop-compatible (`authors`, `added_at`,
  `updated_at`) columns are filled when present. No column is dropped or altered and no
  other table is touched.
- De-duplication is scoped to the project and checks an existing normalized DOI first,
  then the normalized title key.

Result: `{ "imported": number, "duplicates": number }`.

### `storage_error` details

Storage failures carry structured data so a native host can show an actionable message
and offer the recoverable project list:

```json
{
  "code": "storage_error",
  "message": "unable to open database file",
  "data": {
    "dataDir": "C:\\Users\\me\\AppData\\Roaming\\SciArk",
    "dbPath": "C:\\Users\\me\\AppData\\Roaming\\SciArk\\sciark.db",
    "storage": { "kind": "permission_denied", "writable": false, "dbExists": true },
    "projects": []
  }
}
```

`storage.kind` is one of `open_failed`, `permission_denied`, `schema_missing`, or
`query_failed`. `writable` reports whether the data directory accepts a probe file.
`projects` is the best-effort read-only index list, so the launcher can still show the
library. Hosts must not retry silently and must not delete or recreate the database.

## M2.1 additions (`core.version` 0.3.0, contract still 1)

M2.1 adds one read-only method. The contract version stays `1`, and every M2 payload
keeps its shape. `core.version` now reports `{"version":"0.3.0","contract":1}`.

### `papers.list`

Params: `{ "projectId": string, "limit"?: number, "offset"?: number }`.

- `projectId` is required and must be a non-empty string; missing, blank or non-string
  is `invalid_params`.
- `limit` defaults to `50` and must be an integer in `1..=200`, else `invalid_params`.
  Values are never clamped.
- `offset` defaults to `0` and must be an integer `>= 0`, else `invalid_params`.
- The call is a pure read. It never creates the database, the `papers` table or an
  index, and never migrates a legacy database.
- A missing database file, or a database without a `papers` table, is an empty page
  (`total: 0`, `papers: []`), not an error.
- An unknown `projectId` is also an empty page, not `not_found`: index-only launcher
  projects have no database row, and a valid project may simply have no papers yet.
- A `papers` table without `id`, `project_id` or `title` is `storage_error`. A database
  that exists but cannot be opened is `storage_error` with the usual `error.data`.

Result:

```json
{
  "total": 2,
  "papers": [
    {
      "id": "0b6f4c1e-9d2a-4a7b-8c3d-2f1e0a9b8c7d",
      "title": "Attention Is All You Need",
      "authors": ["Ada Lovelace", "Grace Hopper"],
      "year": 2017,
      "venue": "NeurIPS",
      "doi": "10.5555/attention",
      "abstract": "A transformer paper.",
      "source": "crossref",
      "citationCount": 42,
      "tags": ["nlp", "transformers"],
      "institutions": ["Stanford University"],
      "addedAt": "2026-03-04T05:06:07.000Z",
      "hasPdf": true,
      "pdfSize": 524288
    }
  ]
}
```

- `total` is the project-wide count, independent of `limit`/`offset`; it equals the
  number of rows the same request would return with a large enough limit.
- Every paper always carries all fourteen keys (the original eleven, the two M2.2 PDF
  keys, and `institutions` from M2.3a). `year` and `doi` are nullable.
- `hasPdf` and `pdfSize` describe the stored attachment metadata: they are `false`/`0`
  for legacy tables that predate the PDF columns and never probe the filesystem. See the
  M2.2 section for the attachment contract.
- `authors` comes from a non-empty `authors_json` when present, else from the legacy desktop
  `authors` JSON column; a malformed or non-array value yields `[]`. `tags` follows the
  same rule, reading `tags_json` first and falling back to the legacy desktop `tags` column.
  `institutions` reads `institutions_json` first, then a legacy desktop `institutions`
  column; absent or malformed values yield `[]`.
- `citationCount` is always an integer: `0` when the column is absent or `NULL`.
- `source` is `"manual"` when the column is absent or empty; `venue` and `abstract`
  default to `""`.
- `addedAt` is the stored timestamp string, preferring `added_at` and then `created_at`
  (native imports write ISO-8601 UTC with milliseconds); it is `""` only when neither
  column exists.
- Ordering is stable: `added_at DESC, id ASC`, with `id` as the tie-breaker. A native
  table without `added_at` uses `created_at`; when both columns are absent the time key
  is empty and ordering is `id ASC`.
- legacy desktop-only columns (`pdf_url`, `notes`, `reading_status`, `starred`, `metadata`,
  `full_text`, `updated_at`, ...) are preserved untouched; this method does not expose
  them.

## M3 additions (`core.version` 0.4.0, contract still 1)

M3 adds the three writing-cabin methods below. The contract version stays `1`; every M2
and M2.1 payload keeps its shape. `core.version` now reports
`{"version":"0.4.0","contract":1}`.

### Draft storage

`drafts.save` creates this table additively when it is absent:

```sql
CREATE TABLE IF NOT EXISTS drafts (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  sections TEXT NOT NULL DEFAULT '[]',
  latex_source TEXT,
  template_id TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sciark_drafts_project
  ON drafts(project_id, updated_at DESC, id ASC);
```

- An existing table is extended with only the columns it lacks (`project_id`, `title`,
  `sections`, `latex_source`, `template_id`, `created_at`, `updated_at`). No column is
  dropped, renamed or altered and no other table (including `draft_versions`) is touched.
- `id`, `project_id` and `title` are required. A table missing one of them is
  `storage_error` (`existing drafts table is missing required column(s): ...`).
- The legacy desktop table has additional `template_name`, `template_plan` and `longform`
  columns. They are preserved untouched on update and left `NULL` on insert; this
  contract does not expose them yet.
- Reads tolerate legacy tables: a missing `sections` column reads as `[]`, a missing
  `latex_source` reads as `""`, a missing `template_id` reads as absent, and a missing
  `updated_at` falls back to `created_at`.
- `sections` is stored as JSON with the core-computed `wordCount` on every section, so an
  legacy desktop client reading the same row sees valid counts. Client-supplied `wordCount`
  values are ignored and recomputed.

### `drafts.list`

Params: `{ "projectId": string }`.

- `projectId` must be a non-empty string, else `invalid_params`.
- The call is a pure read. A missing database file, a missing `drafts` table, or a
  project with no drafts is `{ "drafts": [] }`; it never creates the database or table.
- An unknown `projectId` is also an empty list, matching `papers.list`: an index-only
  launcher project simply has no native drafts.
- Ordering is stable: `updated_at DESC, id ASC`. A legacy table without `updated_at`
  orders by `created_at`; when both are absent the key is empty and ordering is `id ASC`.
- A database that exists but cannot be queried is `storage_error` with `error.data`.

Result:

```json
{
  "drafts": [
    {
      "id": "5e2b7c1a-0d4f-4a6e-9b3c-1f2d3e4a5b6c",
      "title": "未命名文稿",
      "updatedAt": "2026-03-04T05:06:07.000Z",
      "templateId": "paper-template",
      "wordCount": 1280,
      "sectionCount": 4
    }
  ]
}
```

`templateId` is present only when stored non-empty. `wordCount` is the sum of the
section word counts (LaTeX source is not counted) and `sectionCount` is the number of
sections.

### `drafts.get`

Params: `{ "projectId": string, "draftId"?: string }`.

- `projectId` must be a non-empty string; `draftId`, when present, is an optional string
  of at most 80 characters (blank is treated as absent). Violations are `invalid_params`.
- With `draftId`, the draft must belong to `projectId`. A missing database file, missing
  table, unknown draft or draft of another project is `not_found`.
- Without `draftId` (or with a blank one), the newest draft of the project is returned,
  using the same ordering as `drafts.list`. A project with no drafts is `not_found`.
- `sections` is always an array; malformed stored JSON degrades to `[]` instead of
  failing the read.

Result (and the `drafts.save` result) is a `DraftDocument`:

```json
{
  "id": "5e2b7c1a-0d4f-4a6e-9b3c-1f2d3e4a5b6c",
  "projectId": "0b6f4c1e-9d2a-4a7b-8c3d-2f1e0a9b8c7d",
  "title": "数字转型与创新生态",
  "sections": [
    {
      "key": "introduction",
      "title": "引言",
      "content": "数字转型改变了创新生态。",
      "wordCount": 11
    }
  ],
  "latexSource": "",
  "templateId": "paper-template",
  "createdAt": "2026-03-04T05:06:07.000Z",
  "updatedAt": "2026-03-04T05:06:07.000Z"
}
```

- `latexSource` is always a string (`""` when the column is absent or empty).
- `templateId` is omitted when absent; every other key is always present.
- There is no top-level `wordCount` on `DraftDocument`; clients may treat one as
  optional if their own model declares it.

### `drafts.save`

Params:

```json
{
  "projectId": "0b6f4c1e-9d2a-4a7b-8c3d-2f1e0a9b8c7d",
  "draft": {
    "id": "5e2b7c1a-0d4f-4a6e-9b3c-1f2d3e4a5b6c",
    "title": "数字转型与创新生态",
    "sections": [
      { "key": "introduction", "title": "引言", "content": "数字转型改变了创新生态。" }
    ],
    "latexSource": "",
    "templateId": "paper-template"
  }
}
```

- The project must exist in the native database, else `not_found` (an index-only
  launcher project cannot own a draft). Validation happens before the database is
  opened; an invalid payload is `invalid_params` even when the project does not exist.
- `draft` must be an object; `sections` is required and must be an array of 0..=200
  section objects. An empty array is valid and creates a blank draft.
- Each section needs a non-empty `key` (<= 120 characters) and `title` (<= 300
  characters); `content` must be a string of at most 1,500,000 characters. `wordCount`
  in a section is accepted but ignored and recomputed. Duplicate keys are not rejected.
- `title` is optional: trimmed, at most 300 characters, and blank becomes the default
  `未命名文稿`.
- `latexSource` is optional (default `""`) and at most 8,000,000 characters.
- `templateId` is optional, trimmed, at most 120 characters; blank is treated as absent.
- `id` is optional, trimmed and at most 80 characters; blank is treated as absent.
  Without an id the core generates a UUID v4. An id already owned by a different project
  is `invalid_params` (`draft id is already used by another project: ...`).
- Existing drafts keep their `created_at`; `updated_at` is always replaced with the
  server timestamp (ISO-8601 UTC with milliseconds). Client timestamps are not accepted.
  Omitting `templateId` on update clears `template_id`, matching legacy desktop `saveDraft`.
- The result is the stored `DraftDocument` read back from SQLite, not the request echo.

Word counting is CJK-aware and is always computed by the core:

- every CJK character counts as `1` (Han including Extensions A–F, Hiragana, Katakana
  including halfwidth forms, Hangul Jamo/compatibility/syllables);
- every maximal run of other alphanumeric characters counts as `1` word
  (`Hello, AI 驱动的世界!` → `2 + 5 = 7`);
- whitespace, punctuation and symbols count as `0`;
- `DraftDocument.sections[].wordCount` counts that section's `content`;
  `DraftSummary.wordCount` is the sum over sections. LaTeX source is not counted.

This differs from the legacy desktop renderer's character count
(`text.replace(/\s+/g, '').length`), which is intentionally not reproduced: the native
cabin reports word counts, not non-whitespace character counts.

Reference payloads: `platforms/shared/native-bootstrap.sample.json` (M1) and
`platforms/shared/native-m2.sample.json` (M2 literature/import); M2.1 payloads are in
`platforms/shared/native-m2_1.sample.json`; M3 draft payloads are in
`platforms/shared/native-m3.sample.json`; M3.1 payloads are in
`platforms/shared/native-m3_1.sample.json`; M3.2 payloads are in
`platforms/shared/native-m3_2.sample.json`.

## M3.1 additions (contract still 1)

M3.1 adds optional desktop typesetting. The source of truth stays `DraftDocument.latexSource`;
compilation never mutates the draft. Android does not bundle Tectonic in M3.1, so
`latex.status.available` is `false` there and clients must keep the LaTeX source editor
usable instead of faking a preview.

| method | params | result |
| --- | --- | --- |
| `latex.status` | `{}` | `LatexStatus` |
| `latex.compile` | `{ "source": string, "documentId"?: string }` | `LatexCompileResult` |

`LatexStatus`:

```json
{
  "available": true,
  "engine": "tectonic",
  "binary": "/path/to/tectonic",
  "cacheDir": "/path/to/tectonic-cache",
  "reason": null
}
```

- Binary resolution order: `SCIARK_TECTONIC` (absolute path), then `tectonic` on `PATH`.
  The Android build is compiled with `SCIARK_NO_TECTONIC`, so it reports
  `available:false, reason:"typesetting is desktop-only in M3.1"`.
- Cache directory: `SCIARK_TECTONIC_CACHE`, else `<dataDir>/tectonic-cache`.
- The core spawns the binary directly (argv, never a shell), in a fresh temporary
  directory, with `TECTONIC_CACHE_DIR` set, and removes the directory afterwards.

`LatexCompileResult`:

```json
{
  "compiled": true,
  "engine": "tectonic",
  "pdfBase64": "JVBERi0...",
  "log": "note: ...\n",
  "errors": [{ "line": 12, "message": "Undefined control sequence." }],
  "durationMs": 3421
}
```

- `source` is required and capped at 1,500,000 characters; an empty source is
  `invalid_params`.
- `pdfBase64` is present only when `compiled` is `true`. It can be several megabytes;
  clients should stream/save it to a temporary file rather than keeping it in UI state.
- A LaTeX failure is a successful transport with `compiled:false`, the compiler log and
  parsed `main.tex:<line>:` errors. Clients show the log and keep the last good preview.
- A missing/unexecutable Tectonic binary is `error.code = "engine_unavailable"` with
  `data.reason`. A 75-second timeout is `error.code = "compile_timeout"`.
- Compilation is serialized per process. The method does not write the draft, does not
  touch the project folder, and must never log credentials or paper contents.

## M3.2 additions (contract still 1)

M3.2 adds writing-cabin helpers without changing the storage policy: templates are
static, version history is additive and bibliography output is derived from the existing
`papers` table. None of these methods mutates a project folder or the legacy desktop-only
`template_name`, `template_plan` and `longform` columns.

### `drafts.templates`

Params: `{}`. Result:

```json
{
  "templates": [
    {
      "id": "article-en",
      "name": "English Article",
      "description": "A compact single-column article for an English journal submission.",
      "language": "en",
      "latexSource": "\\documentclass[11pt]{article}\n...",
      "sectionTitles": ["Abstract", "Introduction", "Methods", "Results", "Discussion", "Conclusion"]
    }
  ]
}
```

- The result always contains, in this order, `article-en`, `ctexart-zh`, `report` and
  `ieee`. Every `latexSource` is a complete standalone document and compiles with
  Tectonic without external `.bib`, `.sty` or image files.
- `language` is `en` or `zh`; `sectionTitles` is only an initial outline, not a
  restriction on the draft's sections.
- The method is pure: no database or file-system access.

### `drafts.versions`

Params:

```json
{ "projectId": "0b6f4c1e-9d2a-4a7b-8c3d-2f1e0a9b8c7d", "draftId": "5e2b7c1a-0d4f-4a6e-9b3c-1f2d3e4a5b6c" }
```

Result:

```json
{
  "versions": [
    {
      "id": "d8b2d6c4-7c6e-4b7f-9d55-1f0a2b3c4d5e",
      "draftId": "5e2b7c1a-0d4f-4a6e-9b3c-1f2d3e4a5b6c",
      "label": "Before restructuring",
      "title": "数字转型与创新生态",
      "wordCount": 18,
      "createdAt": "2026-03-04T05:06:07.000Z"
    }
  ]
}
```

- The draft must belong to `projectId`; otherwise `not_found`. A missing
  `draft_versions` table is an empty history, not an error, and reads do not create it.
- Ordering is newest first (`created_at DESC`, then `id ASC`) with at most 30 rows.
- `title` is the title stored with the snapshot when the table has a native `title`
  column; for older legacy desktop rows it falls back to the draft's current title.
- `wordCount` is recomputed from the stored sections, never trusted from storage.

### `drafts.snapshot`

Params:

```json
{
  "projectId": "0b6f4c1e-9d2a-4a7b-8c3d-2f1e0a9b8c7d",
  "draftId": "5e2b7c1a-0d4f-4a6e-9b3c-1f2d3e4a5b6c",
  "label": "Before restructuring"
}
```

Result: `{ "version": DraftVersionSummary }` (same object as one `drafts.versions` row).

- `label` is optional and trimmed; blank or absent becomes `未命名快照`; the maximum is
  120 characters. The draft must exist, else `not_found`.
- The snapshot stores the draft's current `title`, sections JSON (with core-computed
  section `wordCount`s), `latexSource` and `templateId`, plus a UUID v4 id and a
  server-side `createdAt`. It does not mutate the draft.
- The native schema is
  `draft_versions(id, draft_id, label, title, sections, latex_source, template_id, created_at)`
  with an index on `(draft_id, created_at DESC, id ASC)`. Older legacy desktop tables already
  have `draft_id`, `label`, `sections`, `latex_source`, `template_id`, `template_name`,
  `template_plan`, `longform` and `created_at`; the core only adds the missing native
  columns and never drops or rewrites the legacy desktop-only ones.

### `drafts.restore`

Params:

```json
{
  "projectId": "0b6f4c1e-9d2a-4a7b-8c3d-2f1e0a9b8c7d",
  "draftId": "5e2b7c1a-0d4f-4a6e-9b3c-1f2d3e4a5b6c",
  "versionId": "d8b2d6c4-7c6e-4b7f-9d55-1f0a2b3c4d5e"
}
```

Result: `{ "draft": DraftDocument }`.

- Both the draft and the version must exist and belong together; a version owned by a
  different draft is `not_found`.
- Restores `title`, `sections` (recomputing section `wordCount`s), `latexSource` and
  `templateId`. It preserves the draft's `createdAt` and legacy desktop-only columns, replaces
  `updatedAt` with the server timestamp, and does not delete or truncate history.
- There is no implicit pre-restore snapshot. Clients that want an undo point must call
  `drafts.snapshot` first; this keeps the decision visible in the UI.

### `papers.bibtex`

Params:

```json
{
  "projectId": "0b6f4c1e-9d2a-4a7b-8c3d-2f1e0a9b8c7d",
  "ids": ["paper-id-1", "paper-id-2"]
}
```

Result:

```json
{
  "entries": [
    {
      "paperId": "paper-id-1",
      "key": "lovelace2024a",
      "bibtex": "@article{lovelace2024a,\n  title = {A Study of Things},\n...\n}"
    }
  ],
  "thebibliography": "\\begin{thebibliography}{200}\n\\bibitem{lovelace2024a} ...\n\\end{thebibliography}"
}
```

- `ids` is required and may contain 0..=200 paper ids. Each id is trimmed, must be
  non-empty and at most 80 characters; duplicates are removed while preserving the first
  occurrence. An empty array is valid and returns `{ "entries": [], "thebibliography": "" }`.
- Papers are read from the existing `papers` table with the same legacy desktop/native column
  tolerance as `papers.list` (`authors` or `authors_json`, optional year/venue/doi/url/
  abstract/metadata). Every requested paper must exist for the project, else `not_found`.
  Request order is preserved.
- Citation keys are deterministic. The base is the first author's surname + year (or
  `nd`) + the first title word, lowercased and reduced to `[a-z0-9]`; an empty surname
  becomes `anon`, an empty title word `untitled`, and collisions get `a`, `b`, ... suffixes
  in request order. Example: two "Ada Lovelace, 2024, A Study..." papers produce
  `lovelace2024a` and `lovelace2024aa`.
- `bibtex` is a complete `@article` or `@inproceedings` entry. Conference detection uses
  the venue or the paper metadata (`itemType`, `zoteroItemType`, `type`) with the same
  keywords as the legacy desktop exporter. Fields include title, author (` and ` separated),
  year, journal/booktitle, metadata volume/number/pages/publisher, doi, url and abstract;
  all text is single-line and LaTeX-escaped (`\\ & % $ # _ { } ~ ^`).
- `thebibliography` is a self-contained `thebibliography` block using the same keys,
  safe for `latex.compile` without external bibliography files. It is `""` when no
  papers are selected.

Reference payloads for M3.2 are in `platforms/shared/native-m3_2.sample.json`.

## M2.2 additions (`core.version` 0.6.0, contract still 1)

M2.2 extends the M2 paper surface with local PDF attachments. It ships after M3.2 in
`core.version` 0.6.0; the contract stays `1` and every earlier payload keeps its shape.
The additions are `papers.importPdf`, `papers.pdf`, two additive `papers` columns and two
new `papers.list` fields.

### `papers.importPdf`

Params:

```json
{
  "projectId": "0b6f4c1e-9d2a-4a7b-8c3d-2f1e0a9b8c7d",
  "sourcePath": "C:\\Users\\me\\Downloads\\attention.pdf",
  "title": "Attention Is All You Need",
  "authors": ["Ada Lovelace", "Grace Hopper"],
  "year": 2017,
  "doi": "10.5555/attention"
}
```

`sourcePath` is required. `title`, `authors`, `year` and `doi` are optional
bibliographic hints used only when a new paper row is created.

- The project must exist in the native database, else `not_found`. This is checked
  before the attachment directory is created.
- `sourcePath` must name a readable, non-empty regular `.pdf` file (the extension is
  case-insensitive) of at most 50 MiB. Missing files, directories, empty files and
  oversized files are `invalid_params`.
- The file is copied to `<dataDir>/attachments/<uuid>.pdf` through a temporary file and
  an atomic rename. The source file is never moved, modified or deleted. A failed
  database write removes the new attachment.
- A blank or missing `title` falls back to the source file stem, then to `未命名文献`.
  Blank author strings are dropped. A present `year` must be `0..=3000`. A blank DOI is
  stored as `NULL`.
- De-duplication is scoped to the project and checks a normalized DOI first, then a
  normalized title. With a match, the existing paper id and title are returned, and only
  its attachment columns (`pdf_path`, `pdf_size`, plus `updated_at` when present) are
  rewritten; title/authors/year/venue/metadata are preserved. With no match, a new row is
  inserted with `source: "pdf"` and a UUID v4 id.
- `pdfSize` is the stored byte count (a JSON number), `hasPdf` is always `true` on
  success, and `duplicate` reports whether an existing paper row was reused.

Result:

```json
{
  "paperId": "3f0f9b7c-4e2a-4a5e-8a1d-1c2b3d4e5f60",
  "title": "Attention Is All You Need",
  "hasPdf": true,
  "pdfSize": 524288,
  "duplicate": false
}
```

### `papers.pdf`

Params: `{ "projectId": string, "paperId": string }`.

- Both values are required non-empty strings, else `invalid_params`.
- The paper must belong to the project and must have a non-empty stored attachment path.
  A missing paper, a paper without an attachment, or an attachment that no longer exists
  on disk is `not_found`.
- This is a read-only method. It never creates the database or the `papers` table, and it
  never copies or modifies a file.
- The returned path is absolute; `size` is the current on-disk file size (not the stored
  `pdfSize`), and `fileName` is the stored `<uuid>.pdf` basename.

Result:

```json
{
  "path": "C:\\Users\\me\\AppData\\Roaming\\SciArk\\attachments\\3f0f9b7c-4e2a-4a5e-8a1d-1c2b3d4e5f60.pdf",
  "size": 524288,
  "fileName": "3f0f9b7c-4e2a-4a5e-8a1d-1c2b3d4e5f60.pdf"
}
```

### Storage and `papers.list`

- The core creates `papers` with `pdf_path TEXT` and `pdf_size INTEGER`, or adds both
  columns to an existing legacy desktop/native table. No column or row is dropped or rewritten.
  A `papers` table missing `id`/`project_id`/`title` remains `storage_error`.
- `papers.list` always emits the original eleven keys plus `hasPdf: boolean` and
  `pdfSize: number` (thirteen in `core.version` 0.6.0); M2.3a adds `institutions`, so
  current builds emit fourteen. `hasPdf` is true when the stored `pdf_path` is
  non-empty; `pdfSize` is the stored byte count and `0` when there is no attachment or the
  column is absent. Neither field probes the filesystem, so a deleted attachment can still
  appear as `hasPdf: true` until `papers.pdf` checks it.

Reference payloads are in `platforms/shared/native-m2_2.sample.json`; the Windows smoke
script is `core/scripts/smoke-m2_2.ps1`.

## M2.3a additions (`core.version` 0.7.0, contract still 1)

M2.3a closes the literature-import gap for the Windows client: RIS files exported from
Web of Science and other reference managers can be imported without the legacy desktop app,
and the 33 campus sources are discoverable from the native core. The contract stays `1`;
every earlier payload keeps its shape, and `papers.list` only gains one field.

### `papers.importRis`

Params:

```json
{
  "projectId": "0b6f4c1e-9d2a-4a7b-8c3d-2f1e0a9b8c7d",
  "ris": "TY  - JOUR\nTI  - Hard carbon anodes\nAU  - Zhang, San\nPY  - 2021\nAN  - WOS:001234567800001\nER  - \n",
  "source": "campus-db-1",
  "tags": ["imported"]
}
```

`projectId` and `ris` are required non-empty strings. `source` and `tags` are optional
metadata applied to every record in the payload; blank tags are dropped and duplicates
removed while order is preserved.

- The project must exist in the native database, else `not_found`; this is checked before
  any row is written.
- `ris` must be at most 10 MiB and contain between 1 and 500 importable records, else
  `invalid_params`. A record without a non-empty title is ignored (and does not count
  toward the limit), matching the legacy desktop importer.
- Line endings may be CRLF, LF or bare CR, mixed freely within one payload.
- A line matches a RIS tag when it starts with two uppercase letters/digits, then at least
  two spaces/tabs, then `-`; the value is the remainder with surrounding whitespace
  trimmed. A non-blank line that is not a tag continues the previous tag's value, joined
  with one space. Tags split records: `ER` flushes the current record; a final record is
  also flushed at end-of-input even without `ER`. Unknown tags are ignored. The first
  non-empty value of a scalar tag wins; repeated tags are all kept for authors,
  institutions and keywords.
- Field mapping: title `TI`/`T1`/`CT`/`BT`; authors `AU`/`A1`/`A2`/`A3` (each value also
  split on `;`/`；` and on the standalone ` and ` joiner); year `PY`/`Y1`/`DA`/`Y2` (first
  four-digit year in 1000..=2999); venue `JO`/`JF`/`T2`/`JA`/`J2`; DOI `DO`/`M3`; abstract
  `AB`/`N2`; URL `UR`/`L2`.
- Metadata mapping: Web of Science accession `AN`; citation count `TC`/`Z9` (all digits in
  the value, so `TC  - 37` and `TC  - 37 (Scopus)` both yield `37`), falling back to the
  first `Times Cited ...: N` number in `N1`; institutions `C3`/`AD` (each occurrence, in
  source order, de-duplicated); keywords `KW`/`K1` (split on `;`/`；`) become tags.
- Values are cleaned like the legacy desktop importer: `<...>` markup and HTML entities are
  decoded, LaTeX escapes (`\&`, `\%`, `\_`, `\#`, `\$`, `\{`, `\}`, `\textendash`,
  `\textemdash`) are unescaped, simple `\command{...}` wrappers are reduced to their
  argument, braces are removed and whitespace is collapsed. Multi-value scalars are joined
  with one space.
- Source and tags: a caller `source` always wins; otherwise a WOS accession (`AN` starting
  with `WOS:`, case-insensitive) sets `campus-db-1`, and any other record defaults to
  `campus`. Tags are caller tags first, then `KW`/`K1` keywords, then `WOS` for WOS
  records. `accession` is stored but never exposed by `papers.list`.
- A DOI is normalized like the legacy desktop importer (lowercased, DOI-URL/`doi:` prefixes
  removed, trailing `.,;` removed) and kept only when it has the shape
  `10.<4-9 digits>/<suffix>`; an unusable DOI is stored as `NULL`.
- De-duplication is the same as `papers.import`: normalized DOI first, then normalized
  title (case/punctuation-insensitive), against both the project's existing rows and the
  new batch. `imported` counts inserted rows, `duplicates` counts skipped ones.

Result:

```json
{ "imported": 1, "duplicates": 0 }
```

Storage additions are additive: `tags_json TEXT`, `citation_count INTEGER`,
`institutions_json TEXT` and `accession TEXT` are added to an existing `papers` table
when absent (nullable, so legacy desktop `tags`/`citation_count` values stay visible); no
column or row is dropped or rewritten. `papers.list` emits `tags` from `tags_json` first,
then the legacy desktop `tags` column, and `institutions` from `institutions_json` first, then
a legacy desktop `institutions` column, defaulting to `[]`.

### `literature.campusSources`

Params: `{}` (ignored). This is a pure, offline read: it never creates the database and
never touches the network.

Result:

```json
{
  "sources": [
    {
      "id": "campus-cnki",
      "label": "中国知网",
      "group": "channel",
      "searchUrl": "https://kns.cnki.net/kns8s/defaultresult/index?kw={q}&korder=SU",
      "manual": false
    },
    {
      "id": "campus-db-1",
      "label": "Web of Science",
      "group": "foreign",
      "searchUrl": "https://www.webofscience.com/wos/woscc/basic-search",
      "manual": true
    }
  ]
}
```

- Exactly 33 entries, in a stable order: the three built-in channels (`campus-cnki`,
  `campus-wanfang`, `campus-scholar`, group `channel`) followed by `campus-db-1` through
  `campus-db-30`.
- Database groups are `foreign` (campus-db-1..10), `chinese` (campus-db-11..20) and
  `trial` (campus-db-21..30), mirroring `src/shared/sources.ts`; labels are the database
  names from that catalogue.
- `searchUrl` is a template: `{q}` is replaced by the URL-encoded query. Database entries
  always carry their public entry or search URL; when the URL has no `{q}` placeholder it
  is only an entry page and `manual` is `true`.
- `manual` is `true` for the 14 sources whose URL has no `{q}` placeholder (entry-only
  pages): campus-db-1, -3, -10, -14, -15, -16, -20, -21, -22, -23, -25, -27, -29 and -30.
  For those, clients open the entry page and may fill/submit the site's own visible search box
  through `sciarkCampus.autoSearch(query)` inside the user's campus session. All other 19 entries
  substitute the URL-encoded query into `{q}`.
- The catalogue carries no credentials, cookies, institutional tokens or WebVPN
  material, and `literature.campusSources` performs no network request. The 30
  subscription databases may still require the user's own institutional network.

Reference payloads for M2.3a are in `platforms/shared/native-m2_3.sample.json`; the
Windows smoke script is `core/scripts/smoke-m2_3.ps1`.

## M2.4 additions (campus registry, contract still 1)

`core.version` 0.8.0 adds the bundled national WebVPN registry. The data lives in
`resources/campus/university-wvpn.json` (3278 schools, 30 platforms, 8730 verified
entries) and is embedded into the core at build time with `include_str!`; no network
access and no credentials are involved. `resources/campus/database-map.json` maps
SciArk's 30 campus databases to registry platforms plus the target host/path used to
derive a school-specific WebVPN URL.

| method | params | result |
| --- | --- | --- |
| `campus.registry` | `{}` | `{ schema, generatedAt, stats, platforms }` |
| `campus.searchSchools` | `{ query?, limit?, filter? }` | `{ query, total, schools: CampusSchoolSummary[] }` |
| `campus.school` | `{ name }` | `CampusSchoolDetail` |
| `campus.deriveEntry` | `{ vpnHost, key?, target }` | `{ url, token, host, path }` |
| `campus.selectedSchool` | `{}` | `{ school: CampusSchoolSelection \| null }` |
| `campus.applySchool` | `{ name }` | `{ school, settings }` |
| `campus.pageSchemaContract` | `{}` | `{ version, fields, generatedBy, sample }` |

### `campus.deriveEntry`

wengine (网瑞达 WebVPN) URL derivation:

```
token = hex(key) + hex(AES-128-CFB(key = iv = key, plaintext = target_host))
url   = "https://" + vpnHost + "/https/" + token + path + ("?" + query)
```

`key` defaults to `wrdvpnisthebest!`. `target` is either a bare host or an absolute
URL; the path/query come from the URL. AES-128 must be implemented inside the core
(no new third-party dependency) and validated against the two reference vectors:

- `www.webofscience.com` -> `77726476706e69737468656265737421e7e056d230356a5f781b8aa59d5b20301c1db852`
- `library.qust.edu.cn` -> `77726476706e69737468656265737421fcfe438e2622711e6f1d9ab8d6502720771750`

### `campus.searchSchools`

`limit` defaults to 30 and is clamped to 200. `filter` is `all` (default), `webvpn`,
`carsi` or `none`. Ranking: exact name 100, prefix 80, substring 60, exact alias 70,
alias substring 40, root domain 30, WebVPN host 20. Ties sort by name.

`CampusSchoolSummary` = `{ name, roots, vpnHost, vpnProduct, carsiIdp, entryCount, access }`
where `access` is `webvpn` (has `vpn.host`), `carsi` (has `carsi.idp`), `portal`
(has roots only) or `none`.

### `campus.school`

`CampusSchoolDetail` = `{ name, roots, aliases, jwc, carsi, vpn, entries, templates,
access, unsupported }`. `entries` is the verified platform-id -> URL map. `templates`
maps `campus-db-1` .. `campus-db-30` plus `cnki`, `wanfang` and `scholar` to a WebVPN
URL derived with the school's own `vpn.host` and `vpn.key`; it is `{}` when the school
has no WebVPN host. `scholar` targets `scholar.google.com/scholar?q=`. Unknown school
names return `CORE_NOT_FOUND`.

### `campus.selectedSchool` / `campus.applySchool`

The selection is stored in core settings under `campus.school` with the same shape as
legacy desktop's `CampusSchoolSelection` (`name`, `roots`, `vpnHost`, `vpnType`, `vpnLogin`,
`carsiIdp`, `templates`, `entries`, `derivedAt`). `applySchool` derives the templates,
persists them and returns `{ school, settings }`; `selectedSchool` returns the stored
value or `{ "school": null }`.

### `campus.pageSchemaContract` (Gate M4)

Static description of the extraction rule clients store per campus result page. It
carries `version: 1`, the ten selector fields (`queryInputSelector`, `submitSelector`,
`itemSelector`, `titleSelector`, `linkSelector`, `authorsSelector`, `yearSelector`,
`venueSelector`, `abstractSelector`, `nextPageSelector`), the allowed `generatedBy`
values (`heuristic`, `ai`, `user`) and a fully populated `sample`. The legacy desktop client
performs the DOM probe and optional AI refinement; the core only publishes the shape.

Reference payloads for M2.4 live in `platforms/shared/native-m2_4.sample.json`.

## M2.5 additions (campus page bridge + page schemas, contract still 1)

`core.version` 0.9.0 keeps the M2.4 registry and adds the persistence + heuristic half
of Gate M4, so all three native clients share one probe/rule implementation.

### Shared page bridge `sciark-campus-page@1`

`platforms/shared/campus-page.js` is embedded verbatim by WinUI (WebView2), Android
(`android.webkit.WebView`) and GTK 4 (WebKitGTK). It runs inside the campus page and
exposes a single global:

```js
window.sciarkCampus.probe()             // -> CampusPageProbe
window.sciarkCampus.extract(limit?)     // -> CampusExtractResult
window.sciarkCampus.fill(selector, value)  // -> boolean (login helper)
window.sciarkCampus.submit(selector)    // -> boolean (login helper)
```

`extract` results reuse the `papers.import` record shape:
`{ title, authors: string[], year: number, venue, doi, abstract, url }`.

Rules enforced by the bridge and by every client: read-only DOM inspection, no cookie
or password values are read or returned (`password` inputs report type only), and no
form is submitted automatically. Login state lives in the client's own browser profile.

### `campus.proposePageSchema`

| params | result |
| --- | --- |
| `{ probe: CampusPageProbe }` | `{ schema: CampusPageSchema, confidence: number, notes: string }` |

Deterministic heuristics from the probe payload: forms provide `queryInputSelector` /
`submitSelector`, the best candidate provides `itemSelector`, the densest link inside
it provides `titleSelector` / `linkSelector`, sibling cells provide authors/year/venue.
`generatedBy` is always `heuristic` and `confidence` is 0.2..0.9. AI refinement stays
client-side (Gate M4) and must set `generatedBy: "ai"` with the model id. A probe with
no `url` is `CORE_INVALID_PARAMS`.

### `campus.pageSchemas` / `campus.savePageSchema` / `campus.deletePageSchema`

| method | params | result |
| --- | --- | --- |
| `campus.pageSchemas` | `{}` | `{ schemas: CampusPageSchema[] }` |
| `campus.savePageSchema` | `{ schema }` | `{ schema, schemas }` |
| `campus.deletePageSchema` | `{ id }` | `{ deleted, schemas }` |

Schemas are stored in core `settings.json` under `campus.pageSchemas` using legacy desktop's
`CampusPageSchema` shape, so the legacy desktop and native builds share one rule list. Save is
an upsert by `id` (a UUID is generated when empty), capped at 100 entries; selectors are
trimmed to 400 characters and an empty `id` on delete is `CORE_INVALID_PARAMS`.

## M3.3 additions (annotations, citation nodes, typeset story, contract still 1)

This section freezes the contract for the M3.3 slice. Clients implement the UI; the core owns
storage and the flattened-PDF export so all three clients read the same records.

### `papers.annotations` / `papers.saveAnnotation` / `papers.deleteAnnotation`

| method | params | result |
| --- | --- | --- |
| `papers.annotations` | `{ projectId, paperId }` | `{ annotations: PaperAnnotation[] }` |
| `papers.saveAnnotation` | `{ projectId, paperId, annotation }` | `{ annotation, annotations }` |
| `papers.deleteAnnotation` | `{ projectId, paperId, id }` | `{ deleted, annotations }` |

`PaperAnnotation` (camelCase on the wire):

```json
{
  "id": "uuid",
  "paperId": "uuid",
  "page": 1,
  "kind": "highlight | ink | note | rect",
  "color": "#f2c14e",
  "opacity": 0.35,
  "rect": { "x": 0.12, "y": 0.20, "w": 0.40, "h": 0.02 },
  "quads": [{ "x": 0.12, "y": 0.20, "w": 0.40, "h": 0.02 }],
  "points": [{ "x": 0.5, "y": 0.5 }],
  "strokeWidth": 0.003,
  "note": "why this matters",
  "quote": "quoted text from the page",
  "createdAt": "2026-11-24T00:00:00Z",
  "updatedAt": "2026-11-24T00:00:00Z"
}
```

Rules the core enforces (invalid input is `CORE_INVALID_PARAMS`, never a silent write):

- `page` is 1-based; `kind` must be one of the four names; `color` must be `#rrggbb`.
- Geometry is **normalized to the page box** (`0..1`), so every renderer can scale freely.
  `rect` is required for `highlight`, `rect` and `note`; `points` (2..4000) is required for `ink`.
- `quads` describes multi-line highlights; when omitted the core stores `[rect]`.
- `opacity` is clamped to `0.05..1.0`, `strokeWidth` to `0.0005..0.02`.
- `note` and `quote` are trimmed and capped at 2,000 characters.
- Upsert is by `annotation.id`; an empty id produces a UUID. Delete of an unknown id is
  idempotent (`deleted: false`).

### `papers.annotatedPdf`

| method | params | result |
| --- | --- | --- |
| `papers.annotatedPdf` | `{ projectId, paperId }` | `{ path, pages, annotations }` |

Writes a **copy** of the stored PDF to `<project>/exports/<paperId>-annotated.pdf` with the
annotations flattened into the page content, so the file opens correctly in any viewer. The
stored original is never modified. Highlight/rect draw a translucent fill over the quad, ink draws
a polyline in normalized→page coordinates, note draws a small marker. Returns the absolute path,
the page count and how many annotations were drawn.

### Citation nodes

| method | params | result |
| --- | --- | --- |
| `drafts.citations` | `{ projectId, draftId }` | `{ citations: CitationNode[] }` |
| `drafts.saveCitation` | `{ projectId, draftId, citation }` | `{ citation, citations }` |
| `drafts.deleteCitation` | `{ projectId, draftId, id }` | `{ deleted, citations }` |

```json
{
  "id": "uuid",
  "paperId": "uuid",
  "marker": "[P3]",
  "key": "wang2024perovskite",
  "prefix": "see",
  "suffix": "",
  "locator": "p. 12",
  "createdAt": "2026-11-24T00:00:00Z"
}
```

A citation node is the structured sibling of the inline `[P#]` marker: the marker keeps working
in plain text, while the node carries the paper, the locator and any prose around it. `marker` is
optional and defaults to `[P<n>]` where `<n>` is the paper's 1-based position in `papers.list`.
Both ends trim to 200 characters; unknown `paperId` is `CORE_NOT_FOUND`.

### Typeset story (client-owned)

`typeset.capabilities` is **not** a core method. Each client reports what it can do:

- WinUI and GTK: LaTeX via the bundled Tectonic (`latex.compile`, unchanged) plus the M3.3
  `papers.annotatedPdf` export.
- Android: a native paginated PDF export (Android `PdfDocument`, serif body, headings, reference
  list, citation markers rendered inline). No TeX engine ships in the APK; the app says so
  instead of pretending. LaTeX sources can still be exported as text for a desktop build.

Clients must surface the engine actually used ("native PDF" vs "LaTeX") rather than a generic
"export" label.

## M3.4 additions (annotation editing, bibliography, contract still 1)

M3.4 deepens M3.3 without changing the wire shape of existing calls. Core `0.11.0`.

### Bibliography rendering

`drafts.bibliography {projectId, draftId}` → `{entries, latex, plainText, missingPapers}`

- `entries[]`: `{marker, paperId, key, authors, title, venue, year, doi, url, text, aliases}` —
  ordered by the **first appearance of the marker in the draft text** (`drafts.get`), falling back
  to insertion order for markers the text does not contain. Two nodes pointing at the same paper
  collapse into the first entry and the later markers land in `aliases`.
- `text`: `Authors. Title. Venue, Year.` Authors are the stored string; more than six authors are
  truncated to the first six plus `, et al.` Missing title → the paper id is used verbatim and the
  entry is listed in `missingPapers`; unknown papers are skipped from `entries`.
- `latex`: a complete `\begin{thebibliography}{99} … \end{thebibliography}` block using `\bibitem{key}`,
  key falling back to `p<paperId>` when the node has none; `\&`, `%`, `_`, `#` and `{}` are escaped.
- `plainText`: one numbered line per entry (`[1] …`) for DOCX / Markdown exports.
- Caps: 500 entries, 2 000 characters per rendered entry (truncated with `…`).

### Renumbering

`drafts.renumberCitations {projectId, draftId, text}` → `{text, changed, mapping, orphans}`

- Rewrites `[P<n>]` tokens so the numbers are contiguous from 1 in first-appearance order. Only
  ASCII `[P<digits>]` is matched; `[…](#…)`-style links, `\cite{}`, and text inside fenced code
  blocks are left untouched. `mapping[]` is `{id, from, to}`; `orphans[]` lists markers present in
  text but absent from the ledger (clients show them, never delete text silently).
- The client owns applying `text`: it calls `drafts.save` only after the user confirms.

### Annotation export options

`papers.annotatedPdf {projectId, paperId, pages?, includeNotes?}`

- `pages`: optional 1-based page subset (annotations on excluded pages are ignored, the copy keeps
  only those pages in order). `includeNotes`: default `true`; `false` renders geometry only.
- Response adds `includedPages: []`.

### Annotation editing

No new method: `papers.saveAnnotation` already upserts by `id`. Editing means re-sending the same
`id` with changed `kind`/`rect`/`color`/`opacity`/`note`/`points`; `updatedAt` is server time and
`createdAt` is preserved. Clients keep `createdAt` immutable and must send the annotation they
received, not a hand-built object.

### Typeset options (client-owned)

Android exposes `typeset.options { fontSizePt: 10..13, lineSpacing: 1.0..2.0, marginPt: 36..90,
includeToc: bool, pageNumbers: bool }` in its export sheet; the defaults stay 11 pt / 1.45 / 56 pt /
false / true. The PDF footer keeps the 「非 LaTeX」 label and the page count, and the UI still
offers LaTeX source export.

## M4.1 additions (AI settings, contract still 1)

Core performs no network I/O and never sees an API key. It persists only the non-secret shape of
the chosen provider so the three clients agree on what is configured; the key and the HTTP call
stay in the client process.

`AiSettings` (settings.json → `ai`):

```json
{
  "provider": "tokendance",
  "baseUrl": "https://tokendance.space/gateway/v1",
  "model": "deepseek-flash-latest",
  "temperature": 0.7,
  "maxTokens": 2048,
  "enabled": false
}
```

Defaults: `provider=tokendance`, `baseUrl=https://tokendance.space/gateway/v1`, `model=deepseek-flash-latest`,
`temperature=0.7`, `maxTokens=2048`, `enabled=false`.

- `ai.settings` → `{ settings }` — always returns a complete object (defaults filled in).
- `ai.saveSettings { settings }` → `{ settings }` — validates, clamps, persists under `ai` in
  `settings.json` while preserving every other key, and returns what was stored.

Validation: `provider` is one of `tokendance|deepseek|openai|custom`; `baseUrl` must be http(s) and at most
300 chars with a trailing slash trimmed; `model` is 1..120 chars, trimmed; `temperature` is clamped
to 0..2; `maxTokens` is clamped to 1..32768; `enabled` is a bool. Bad values answer
`invalid_params` with the field name (for example `params.settings.provider must be one of ...`).

### Client-side call shape (not a core method)

`ai.test` and every chat action are client actions because they need the key. All three clients use
the same request:

```
POST {baseUrl}/chat/completions
Authorization: Bearer <key>
Content-Type: application/json

{ "model": "<model>", "messages": [{ "role": "user", "content": "..." }],
  "temperature": <t>, "max_tokens": <n>, "stream": false }
```

Success reads `choices[0].message.content`. Failures map to Chinese messages: 401 密钥无效或未授权,
403 无权访问该模型, 404 地址或模型不存在, 429 请求过多, 5xx 服务端错误; the call times out at 60 s.
Keys are stored only by the platform: WinUI uses DPAPI (`ProtectedData`, CurrentUser) beside the
campus session file with the same candidate fallbacks; Android uses an Android Keystore AES/GCM key
with the ciphertext in SharedPreferences; GTK writes `ai-key` inside the data directory with 0600
permissions and the UI says plainly that it is a local file, not a system keychain.

### Gate M4 AI refinement (client-side)

`probe` summaries go to the model as strict JSON. The prompt carries the page title, URL, source,
up to 10 forms with selectors, up to 8 candidates with selectors and at most 3 sample titles, and
nothing else (≤ 2500 chars, never page text). The reply must be
`{ "fields": { <one of the ten names>: "<selector>" | null }, "notes": "..." }`. The client keeps
only selectors that actually appeared in the probe, keeps the heuristic value for anything missing,
and stores the result with `generatedBy: "ai"` and `aiModel` set to the model identifier.

Acceptance: `ai.test` pointed at a local stub on `127.0.0.1` must show the Authorization header and
request body and render the returned text; no automated test may call a paid endpoint.

## M4.2 additions (compute jobs, contract still 1)

The core owns the durable job ledger; the platform owns the process. A client creates the row before
spawning anything and writes every state change back, so the two desktop clients show the same
history and Android can read it while saying plainly that it cannot run scripts. No RPC in this
section starts, stops or observes a process.

### `jobs.create { projectId, job }` → `{ job }`

`job` input:

- `kind`: `"python" | "r" | "shell"`, required.
- `title`: 1..120 chars, required.
- `scriptPath`: 1..1000 chars, required. It is stored verbatim; the client resolves it inside the
  project folder before spawning. `python` expects `.py`/`.pyw`, `r` expects `.r`/`.R`; `shell`
  accepts `.sh`, `.ps1`, `.bat`, `.cmd` or no extension.
- `args`: array of 0..20 strings, each ≤ 300 chars.
- `timeoutSeconds`: integer 1..86400, default 900.
- `artifactsDir`: optional 0..1000 chars; the client normally passes the per-job folder it created.

The stored job starts as `status: "queued"` with `exitCode: null`, `message: ""`, `logTail: ""`,
`logBytes: 0`, `artifacts: []`, and `createdAt`/`updatedAt` set by the core.

### Job record

```json
{ "id": "uuid", "projectId": "uuid", "kind": "python", "title": "拟合 Langmuir",
  "scriptPath": "code/fit.py", "args": ["--data", "data.csv"], "timeoutSeconds": 900,
  "artifactsDir": "jobs/<jobId>", "status": "running", "exitCode": null,
  "message": "", "logTail": "...", "logBytes": 4213,
  "artifacts": [{ "name": "fit.png", "bytes": 20480 }],
  "createdAt": "2026-11-28T08:00:00Z", "startedAt": "2026-11-28T08:00:01Z",
  "finishedAt": null, "updatedAt": "2026-11-28T08:00:09Z" }
```

`status`: `queued | running | succeeded | failed | cancelled | interrupted`. Allowed transitions:
`queued → running | cancelled | failed | interrupted`; `running → succeeded | failed | cancelled |
interrupted`; everything else is rejected with `invalid_params`. Terminal rows keep their message
and log but reject further status changes.

### `jobs.update { projectId, jobId, patch }` → `{ job }`

`patch` accepts `status`, `exitCode` (integer −1..2147483647 or null), `message` (≤ 2000),
`startedAt`/`finishedAt` (ISO 8601), `artifacts` (≤ 200 items of `{name, bytes}` with
`name` 1..300 and `bytes` 0..1e12), and `logChunk` (≤ 60000 chars per call). `logChunk` is
appended to `logTail`; if the tail would exceed 200000 chars the core keeps the newest 200000 and
prepends `[日志已截断，仅保留最后 200000 字符]\n`. `logBytes` accumulates the number of raw bytes
the client reported (UTF-8 length of every chunk ever sent, including truncation drops).

### Other methods

- `jobs.list { projectId, limit? }` → `{ jobs }` newest first; `limit` 1..200, default 50.
- `jobs.get { projectId, jobId }` → `{ job }`; unknown id is `not_found`.
- `jobs.clear { projectId, jobIds? }` → `{ removed }`; without `jobIds` only terminal jobs are
  removed, with `jobIds` the listed rows are removed regardless of status.
- `jobs.reconcileInterrupted { projectId }` → `{ interrupted }`: every `queued`/`running` row becomes
  `interrupted` with message `客户端上次退出时任务仍在运行`, `finishedAt = now`.

### Client contract

Desktops detect runtimes themselves (`python --version`, `py -3 --version`, `Rscript --version`,
manual paths from settings), run at most one job per project at a time, stream output through
`jobs.update.logChunk` in batches of at most 4 Hz, enforce `timeoutSeconds` by terminating the child,
and scan `artifactsDir` for `{name, bytes}` after the process ends. Android lists and shows records
read-only: creating, running and cancelling stay desktop-only and the UI says so.

## M4.3 additions (LAN collaboration records, contract still 1)

M4.3 keeps the core offline: it owns the durable **non-secret** collaboration records (device
identity, account label, invites as hashes, grants, audit), while discovery, pairing transport and
the read-only summary endpoint live in each client. Secrets never reach the core or SQLite.

### Wire shapes

- `lan.identity {}` → `{ device, account }`. Creates the device row on first call:
  `device: { deviceId, name, createdAt, updatedAt }`, `account: { email, displayName, updatedAt } | null`.
- `lan.saveIdentity { name }` → `{ device }`; `name` 1..60 chars after trim.
- `lan.saveAccount { email, displayName }` → `{ account }`; `email` ≤200 and must match
  `^[^@\s]+@[^@\s]+\.[^@\s]+$`, `displayName` ≤60 (may be empty). The core stores this only because
  clients need a stable label for roles; it is never sent anywhere by the core.
- `lan.clearAccount {}` → `{ account: null }`.
- `lan.createInvite { projectId, role, ttlMinutes? }` → `{ invite }`:
  `invite: { inviteId, projectId, role, code, expiresAt }`. `role` must be `"participant"` (one
  owner only); `ttlMinutes` 5..1440, default 10. `code` is eight characters from the alphabet
  `ABCDEFGHJKLMNPQRSTUVWXYZ23456789` (no `I`, `O`, `0`, `1`), returned **once**; the core stores only
  its SHA-256 hex. Unknown project → `not_found`.
- `lan.redeemInvite { inviteId, code, peer: { deviceId, name, account? } }` → `{ grant, projectId,
  projectTitle }`. Codes compare in constant time after normalisation (upper-case, strip spaces and
  dashes); expired → `invalid_params` with `invite code expired`; wrong code → `invalid_params` with
  `invite code does not match`; already used → `invalid_params` with `invite code already used`.
  On success the invite is marked used and a grant row is created with role `participant`.
- `lan.importGrant { projectId, projectTitle, grant: { grantId, projectId, role, hostDeviceId,
  hostName, peerEmail? } }` → `{ grant }`: the guest's local copy after a successful pairing, so both
  sides can list the relationship. `role` is the guest's role on the host.
- `lan.grants { projectId? }` → `{ grants }`: newest first; each
  `{ grantId, projectId, projectTitle, role, deviceId, deviceName, accountEmail, createdAt,
  revokedAt, lastSeenAt }`.
- `lan.revokeGrant { projectId, grantId }` → `{ grant }`: sets `revokedAt`, idempotent.
- `lan.transferOwnership { projectId, toGrantId, actorDeviceId }` → `{ ownerGrantId, previousOwnerGrantId }`.
  The actor must be the current owner; the target grant must be active and in the same project; the
  previous owner becomes `participant`. Failures: `not_found`, `invalid_params` with
  `actor is not the owner` / `target grant is revoked`.
- `lan.audit { projectId?, limit? }` → `{ events }`: newest first, `limit` default 50 / max 200;
  `event: { eventId, at, event, projectId, deviceId, detail }`, with events
  `invite.created`, `invite.redeemed`, `grant.imported`, `grant.revoked`, `ownership.transferred`.

### Tables (additive)

`lan_identity(device_id TEXT PRIMARY KEY, name TEXT NOT NULL, created_at, updated_at)`,
`lan_account(email TEXT NOT NULL, display_name TEXT, updated_at)` (single row),
`lan_invites(id, project_id, role, code_hash, created_at, expires_at, used_at)`,
`lan_grants(id, project_id, project_title, role, device_id, device_name, account_email, created_at,
revoked_at, last_seen_at)`, `lan_audit(id, at, event, project_id, device_id, detail)`.

### Client-side discovery and pairing

- Discovery: UDP port **47899**, broadcast to `255.255.255.255` and the interface subnet every 3 s,
  packet `{ "proto": "sciark-lan@1", "deviceId", "name", "account"?, "app": "SciArk", "version",
  "pairPort", "projectCount" }` ≤1200 bytes; receivers ignore their own `deviceId` and drop peers
  unseen for 15 s. No project titles or content in the beacon.
- Pairing: the host shows the eight-character code from `lan.createInvite` for its `pairPort`;
  the guest sends `POST /sciark-lan/v1/pair` `{ code, device: { deviceId, name }, account? }`.
  The host validates through `lan.redeemInvite`, then answers
  `{ grantId, projectId, projectTitle, role, hostDevice: { deviceId, name }, secret }` with a random
  32-byte base64 secret. Both sides store the secret in their OS keystore
  (WinUI DPAPI, Android Keystore, GTK 0600 file); the core never sees it.
- Signed reads: `GET /sciark-lan/v1/summary?projectId=<id>` with headers `X-SciArk-Grant`,
  `X-SciArk-Timestamp` (unix seconds) and `X-SciArk-Signature` =
  `hex(HMAC-SHA256(secret, grantId + "\n" + timestamp + "\n" + method + "\n" + path))`, where `path` is the request target exactly as sent, including the query string (`/sciark-lan/v1/summary?projectId=<id>`). The host
  rejects timestamps outside ±300 s, unknown/revoked grants, and projects without a grant. Response:
  `{ project: { id, title, updatedAt }, counts: { papers, drafts, annotations, jobs },
  recentDrafts: [{ title, updatedAt }] }`. Read-only: no PDF bytes, no annotations, no writes.

### Honest boundaries

LAN transport is plain HTTP on the local network: pairing codes and summary responses can be observed
by a hostile device on the same segment, and the secret is handed over inside that exchange. The
beacon leaks a device name, an optional account label and a project count. Android only discovers,
joins and reads the summary; hosting stays desktop-only. No file or annotation sync yet.

## M5 additions (release manifest and update checks, contract still 1)

M5 is about shipping: repeatable packages, honest signing status and a read-only update check. The
core owns manifest parsing and version comparison so the three clients do not grow three different
semver parsers; it never downloads, installs or launches anything.

### Release manifest (`sciark-release@1`)

```json
{
  "schema": "sciark-release@1",
  "version": "0.15.0",
  "channel": "stable",
  "generatedAt": "2026-12-01T12:00:00Z",
  "notes": "short release notes, at most 2000 characters",
  "assets": {
    "windows": { "file": "SciArk-0.15.0-win-x64.zip", "bytes": 123, "sha256": "64 hex characters" },
    "linux":   { "file": "SciArk-0.15.0-linux-x64.tar.gz", "bytes": 456, "sha256": "..." },
    "android": { "file": "SciArk-0.15.0-android.apk", "bytes": 789, "sha256": "..." }
  }
}
```

- `version` is `MAJOR.MINOR.PATCH` with an optional `-suffix`; comparison is numeric on the three
  parts, and the suffix only breaks ties (`0.15.0` is newer than `0.15.0-rc1`).
- `assets` is optional per platform; unknown platform keys are ignored. `file` is 1..200 characters
  (no path separators), `bytes` is 0..1000000000000, `sha256` is 64 lowercase/uppercase hex.
- The manifest is at most 65536 bytes.

### RPCs

```
app.updateSettings                       -> { settings: { manifestUrl } }
app.saveUpdateSettings { manifestUrl }   -> { settings: { manifestUrl } }
app.checkUpdate { manifestUrl?, platform? } -> { current, latest, available, channel, notes, asset, checkedAt }
```

- `manifestUrl` may be empty (no configured source), an `http(s)` URL, or an absolute file path.
  It is at most 500 characters; empty is allowed and means "not configured".
- `app.checkUpdate` uses `manifestUrl` when non-empty, otherwise the stored value; when both are
  empty it fails with `invalid_params` and the message
  `params.manifestUrl must be set or configured through app.saveUpdateSettings`.
- `http(s)` sources get 10 s to respond and at most 65536 bytes; a non-2xx response or transport
  failure is `network_error`. A missing local file is `not_found`. Malformed JSON, a wrong schema,
  a bad version or a bad asset entry is `invalid_params` with a message naming the field.
- `platform` is `"windows" | "linux" | "android"`; when omitted or empty, `asset` is `null`.
  Otherwise `asset` is the manifest entry for that platform, or `null` when the manifest has none.
- `current` is the running core version, `latest` is the manifest version, `available` is
  `latest > current`, `checkedAt` is the moment the check finished. The call is read-only: it never
  writes the manifest to disk, never downloads an asset and never starts an installer.

### Clients

Each platform shows the stored URL (and optional GitHub repository), lets the user save it, runs a
check and displays latest/current plus the notes and the asset name, size and SHA-256. The check
itself never downloads or installs; clients may download a release asset over HTTPS and must verify
the manifest `bytes` and `sha256` before staging and installing. Installing always requires the
user's confirmation (Windows: install-and-relaunch prompt; Android: system package installer).

## Project workspace directory (0.24.0, contract still 1)

Every `ProjectSummary` returned by `app.bootstrap`, `projects.list`, `projects.open`,
`projects.create` and `projects.update` now carries `workspaceDir`: the absolute folder that owns
the project's on-disk materials (exports, attachments, compute-job artifacts). Resolution is:

- an explicit `workspaceDir` recorded for the project (stored in `projects.file_path`) when it is
  a directory;
- otherwise the parent directory of a legacy `.sciarkproj` descriptor path;
- otherwise `<dataDir>/projects/<projectId>`.

`projects.create` accepts an optional absolute `workspaceDir` (≤1000 characters, no control
characters; relative paths are `invalid_params`). The directory is created before the row is
inserted; if it cannot be created the call fails with `storage_error` and no row is written.
Blank/omitted keeps the default folder. `projects.update` accepts `workspaceDir`: an absolute path
moves the recorded folder (the directory is created; existing files are not moved or deleted), an
empty string clears it back to the default, and omission leaves it unchanged. The SQLite database
and settings remain in the core data directory (`app.bootstrap.dataDir`); the folder only owns
per-project files, and the core remains the sole SQLite writer. Clients show the folder in the
new-project form, the project desk/header and the workspace rail, and let the user pick or edit it.

## Phase 5 - review, publication preparation and audit (0.28.0, contract still 1)

Core 0.28.0 extends the deterministic neutral review with statistical consistency checks, exportable
and stored review reports, an integrity summary, figure provenance with a local color-accessibility
helper and a local PDF preflight. Migration `008_review_reports` adds the additive
`review_reports` and `figure_provenance` tables.

### Extended review rules and statcheck

`review.run` keeps every existing finding, fingerprint and disposition behaviour and adds the
additive fields `ruleVersion` (`sciark-review-rules@1`) and `inputHash` (SHA-256 of canonical
draft/evidence/claim/decision state, so equal state yields equal input hashes). New `statistics`
findings (all `clarify`, neutral wording) cover:

- paragraph/table arithmetic mismatches and percentage recomputation mismatches;
- **GRIM** boundary: a percentage and an explicit integer sample size `n` (2..=1000) that cannot be
  produced by an integer count (`百分比与样本量不相容（GRIM）`); larger samples are not flagged because
  the granularity is too fine;
- **GRIMMER** boundary: when a paragraph states mean, SD and `n` in a recognized pattern
  (`均值/标准差与样本量不相容（GRIMMER 近似）`); only integer-scored data is in scope, otherwise no
  finding is raised;
- p-values outside `0..1` (`p 值超出 0–1 范围或写法有歧义`);
- grouped sample sizes whose sum differs from an explicit total (`分组样本量之和与总样本量不一致`).

`statcheck.run { projectId, draftId?, sectionKey?, blockIndex? }` → `{ schema:"sciark-statcheck@1",
projectId, draftId, generatedAt, ruleVersion:"sciark-statcheck@1", items[], summary:{ total,
compatible, incompatible, cannotVerify } }`. Items are deterministic (`stat-001…`) with `kind`
(`grim|grimmer|p_value|arithmetic|percentage|group_sum|sample_size`), `status`
(`compatible` 相容 / `incompatible` 不相容 / `cannot_verify` 无法核验), literal `claim`, neutral
`detail`, `inputs[]` and the paragraph `anchor`. Incomplete inputs are explicitly `cannot_verify`,
never guessed.

### Review reports and history

`review.report { projectId, draftId?, format:"json"|"html"|"markdown", label?, save? }` → `{ report:
ReviewReportMeta, content }`. The JSON report (`schema:"sciark-report@1"`) holds `ruleVersion`,
`inputHash`, `generatedAt`, project/draft metadata, `summary`, `findings` (with anchors, observation,
alternative, question, disposition, note) and `decisions`. HTML is a self-contained, script-free,
print-friendly document with escaped text; Markdown is a readable checklist; both end with the
boundary statement that the report is local deterministic evidence, not peer review, misconduct
judgement or a publication guarantee. `ReviewReportMeta` is `{ id, projectId, draftId, draftTitle,
format, label, contentHash, ruleVersion, inputHash, createdAt, findings, reviewed }`. `contentHash`
is SHA-256 over the canonical JSON report excluding `generatedAt` (and label), so identical state
yields the same hash. With `save:true` the canonical JSON payload is stored in `review_reports`
(`kind:"review"`); `review.reports { projectId, limit? }` lists snapshots newest first,
`review.reportGet { projectId, id }` returns the meta plus `payload`, and `review.reportDelete`
removes one.

### Integrity report

`integrity.report { projectId, draftId? }` → `{ schema:"sciark-integrity@1", projectId, draftId,
generatedAt, ruleVersion, status:"warning"|"verified", sections[], summary:{ warnings,
verifiedFindings, high, clarify, note } }`. Seven stable sections always appear (`evidence`,
`claims`, `suggestions`, `review`, `sources`, `pdf` — with Chinese titles). Items are either
`warning` (stale evidence, pending claim links, unreviewed pending suggestions, missing abstracts or
PDF copies, materials needing attention, PDF preflight warnings, advisory review findings) or
`verified_finding` (ledger-backed review findings such as pending/stale evidence or claims, produced
by `review.run`). `status` is `verified` when there are no warnings and `warning` otherwise. The
report is a local summary and never replaces peer review or publisher checks.

### Figures and color accessibility

- `figure.colorCheck { colors[], background? }` → `{ schema:"sciark-colors@1", background, colors:[{
  color, ratio, level }], pairwise:[{ first, second, ratio, distinguishable, note }], cvdBoundary,
  summary:{ total, aa, aaLarge, fail, similarPairs } }`. Colors are `#rgb`/`#rrggbb` (1..=20);
  background defaults to `#ffffff`. WCAG relative-luminance contrast ratios are reported with
  `AA` (≥4.5), `AA_large` (≥3.0) or `fail`; pairs below ratio 1.5 are marked as similar. The fixed
  `cvdBoundary` states these are approximations and do not replace color-vision simulation or
  publisher checks.
- `figure.save { projectId, draftId?, figureKey, title?, kind?, sourceData?, evidenceCardIds?,
  materialId?, parameters?, colors?, notes? }` upserts one figure/table/chart provenance record per
  `(projectId, draftId, figureKey)` (`kind` `figure|table|chart`; `sourceData` ≤2000 chars;
  `parameters` a JSON object ≤10000 bytes; evidence ids and material id must exist in the project)
  and returns `{ figure }` including a computed `contrast` report. `figure.list { projectId, draftId? }`
  returns `{ schema:"sciark-figures@1", projectId, draftId, figures[] }`; `figure.get` and
  `figure.delete` manage records by id.

### Local PDF preflight

`papers.preflight { projectId, paperId }` → `{ schema:"sciark-pdf-preflight@1", projectId,
paperId, fileName, bytes, pages, sha256, status, checks:[{ id, label, status:"pass"|"warn"|"fail",
detail }], metadata:{ title, author, subject, creator, producer }, boundary }`. Checks cover PDF
parseability (unparseable files return `status:"failed"` with `pdf_loadable` failing), page count,
unusual page sizes (not A4/Letter ±5 pt), embedded fonts (standard fonts without FontFile are
flagged), external link annotations, title/author metadata, and encryption (flagged without
bypassing anything). A missing attachment is `not_found`. The fixed `boundary` reminds the user
that this is a pre-submission clue and not a replacement for publisher or IEEE PDF eXpress checks.

## Phase 4 - drafting, long-form safety and bilingual writing (0.27.0, contract still 1)

Core 0.27.0 adds diff preview and partial adoption/revert for the suggestion inbox, extra writing
diagnostics, long-form chapter audits, paragraph-level bilingual comparisons and an explicit
reference-clue check. Migration `007_writing_guard` adds the additive tables `editor_applications`
and `bilingual_paragraphs`.

### Diff preview, partial adoption and revert

| Method | Params | Result |
| --- | --- | --- |
| `editor.previewDiff` | `{ projectId, suggestionId?, originalText?, proposedText? }` | `{ schema, same, hunks[], stats, guard }` |
| `editor.applyPartial` | `{ projectId, draftId?, suggestionId, selectedHunks[], label? }` | `{ suggestion, applied, draft\|null, appliedHunks[], skippedHunks[], mergedText }` |
| `editor.revert` | `{ projectId, draftId?, suggestionId, baseRevision? }` | `{ suggestion, reverted, draft\|null, reason }` |

- `editor.previewDiff` uses a stored suggestion when `suggestionId` is supplied, otherwise the
  explicit `originalText`/`proposedText` pair (both ≤20000 characters; `proposedText` is required).
  The deterministic token diff (CJK characters, ASCII words, whitespace runs and punctuation as
  tokens; bounded fallback for very large inputs) yields merged `hunks` with `kind`
  `equal|insert|delete`, `original`/`proposed` text, `stats` (character counts) and a fidelity
  `guard` computed by the same `ai::fidelity_violations` rules used for AI suggestions.
- `editor.applyPartial` applies only the non-`equal` hunks listed in `selectedHunks` (non-empty,
  unique, changed indices) to the paragraph, re-runs the fidelity guard on the merged paragraph
  (`invalid_params` when the merged text drops or invents numbers, citations, URLs or epistemic
  hedges), and writes the result in one immediate transaction. A changed paragraph marks the
  suggestion `stale` with `applied:false` and leaves the draft untouched; otherwise the suggestion
  becomes `accepted`, provenance and audit events are updated, a revision is appended when history
  exists, and an `editor_applications` row records the original/applied text and applied hunks.
- `editor.revert` restores the original paragraph from that application record only when the
  current paragraph still matches the applied hash (and, if supplied, `baseRevision` matches the
  current document revision); otherwise it returns `conflict` with `currentRevision`/
  `headRevisionId` data. A successful revert appends a `restore` revision (`撤回已采纳建议`) and
  keeps the suggestion record for audit. Full accepts through `editor.decide` also record an
  application row so they can be reverted the same way.

### Writing diagnostics extension

`editor.diagnostics` keeps all existing kinds (`long_sentence`, `hedge_stack`, `stock_phrase`,
`list_of_three`) and adds deterministic paragraph-level hints: `template_tone` (stock template
phrases such as 随着社会的发展 / 具有重要意义), `repeated_sentence` (identical normalized sentences
inside one paragraph), `repeated_phrase` (4-character CJK n-grams or English word bigrams repeated
≥3 times) and `long_paragraph` (>800 non-space characters). Diagnostics only describe observations
and hints; the core never rewrites text.

### Long-form audit

`longform.audit { projectId }` → `{ schema:"sciark-longform@1", projectId, built, chapters[],
warnings[], completeBlocked, summary }`. Each chapter audit reports stored vs actual draft word
counts and target percent, its evidence budget and the actual linked papers / citation markers /
figure-table references found in the matching draft section, plus warnings (`chapter_not_done`,
`words_under`, `words_over`, `papers_under`, `citations_under`, `figures_under`). An unbuilt plan
returns `built:false`, a warning that the plan cannot be treated as complete, and
`completeBlocked:true`. `completeBlocked` is also true while any chapter status is not `done`.

### Bilingual writing (`bilingual.*`)

`BilingualPair` is `{ id, projectId, draftId, sectionKey, sectionTitle, blockIndex, lang, text,
textHash, sourceText, sourceHash, currentSourceHash, sourceChanged, updatedAt }`.

- `bilingual.save { projectId, draftId?, sectionKey, blockIndex, lang, text }` upserts one
  paragraph translation (`lang` 2..=10 ASCII letters/dash, e.g. `en`, `zh`, `ja`, `pt-br`; `text`
  non-empty ≤20000 chars; the source paragraph must exist in the current draft) and records the
  hash of the source paragraph it was written against. `bilingual.list { projectId, draftId?, lang? }`
  returns pairs in draft order with `summary { pairs, sourceChanged }`;
  `bilingual.delete { projectId, id }`.
- `bilingual.compare { projectId, draftId?, lang? }` returns per-paragraph comparisons across the
  draft: `id`, section/paragraph anchor, `sourceLang` (zh when the source contains CJK else en),
  `lang`, `sourceText`, `translatedText`, hashes, `sourceChanged`, `status`
  (`missing|aligned|needs_review`) and `issues[]` with `kind` `missing_translation`,
  `source_changed`, `number`, `citation`, `url`, `term`, `negation`, `possibility`, `reporting`,
  `limitation` (plus `source`/`target` values). Numbers, `[P#]` citations, URLs and epistemic
  hedge classes must survive translation; project glossary terms present in the source must appear
  in the translation (term or alias). Comparisons never modify the draft: every difference is
  flagged for human review, and summary counts `paragraphs/translated/missing/aligned/needsReview`.

### Reference-clue check

`reference.check { projectId?, doi?, title?, query? }` → `{ schema:"sciark-reference-check@1",
query, doi, title, candidates[], reports[], savedReportId, boundary }`. At least one of `doi`,
`title` or `query` is required; the check queries the free Crossref and arXiv sources through the
existing `literature.search` path (`limit` 5), classifies each candidate as `doi_match`,
`title_match` or `unconfirmed`, and echoes per-source `reports`. Optional non-empty `projectId`
must exist and stores the result as a local `search` discovery report (`savedReportId`). The fixed
`boundary` text states that results are clues from public metadata, require manual verification,
and never insert or fabricate references. This is the only Phase 4 method with network I/O and is
only called from an explicit user action.

## Phase 3 - synthesis, argumentation and research desk (0.26.0, contract still 1)

Core 0.26.0 adds deterministic synthesis views over the existing claim/evidence ledgers, a neutral
recompute tool, and stored/compared research-map snapshots. Migration `006_research_maps` creates
the additive `research_maps` table.

### Evidence matrix, graph and conflicts (`synthesis.*`)

All methods take `{ projectId, draftId? }` (omitted `draftId` selects the newest draft; a project
without any draft returns `not_found`) and report `schema:"sciark-synthesis@1"`.

| Method | Result |
| --- | --- |
| `synthesis.matrix` | `{ schema, projectId, draftId, draftTitle, generatedAt, revision, summary, rows[], conflicts[], evidence[] }` |
| `synthesis.graph` | `{ schema, projectId, draftId, generatedAt, nodes[], edges[], summary }` |
| `synthesis.conflicts` | `{ schema, projectId, draftId, generatedAt, conflicts[], summary:{ conflicts } }` |

- `rows[]` is the evidence matrix in draft order: `id`, `claimText`, `claimHash`, `sectionKey`,
  `blockIndex`, `relation` (`support|contradict|mention`), `confidence` (claim score), `status`,
  `anchorInRange`, `evidenceCardId`, `passageId`, `evidence` (`MatrixEvidence|null`) and
  `sourceStatus` (`ok`, `evidence_missing`, `anchor_out_of_range`, `claim_stale`). `MatrixEvidence`
  carries the passage text/hash, quote/hash/status, source type/id and locator plus the paper's
  title/authors/year/citation key/page and `linkedNoteIds`.
- `summary` counts claims by status, evidence cards (active/stale), papers and conflicts. `evidence[]`
  lists the distinct evidence items referenced by matrix rows.
- `conflicts[]` reports neutral multi-source direction conflicts (`kind:"relation_conflict"`): claims
  sharing the same normalized claim text (or hash) where at least one non-rejected/non-stale claim
  is `support` and one is `contradict`. Each conflict has a stable 16-hex `id`, the shared
  `claimText`, `sectionKey`/`blockIndex`, a neutral `summary`, benign `alternative`, actionable
  neutral `question`, `supports[]`/`contradicts[]` (`ConflictSource`: claim id/passage/card/relation/
  status/paper/quote) and `needsMaterial[]` checklist strings. The core never judges intent.
- `synthesis.graph` derives deterministic nodes (`claim:`, `evidence:`, `paper:`, `note:`,
  `conflict:` ids; types `claim|evidence|paper|passage|note|conflict`) and edges (`claim_evidence`,
  `evidence_paper`, `claim_conflict`, `note_evidence`, `note_paper`) from the same state; only
  `generatedAt` varies between identical calls.

### Deterministic recompute (`synthesis.recompute`)

`{ projectId, draftId?, sectionKey?, blockIndex? }` → `{ schema:"sciark-recompute@1", projectId,
draftId, generatedAt, items[], summary:{ total, match, mismatch, cannotVerify }, filters }`.

Each `item` has `id`, `kind` (`arithmetic|percentage|sample_size|number|citation_p|citation_key`),
`verdict` (only `match` 吻合 / `mismatch` 不一致 / `cannot_verify` 无法核验), the literal `claim`
expression, a neutral `detail`, `inputs[]` used values, `source` (matching evidence card/passage/
paper title or null) and `anchor` (section/paragraph/snippet). Rules:

- `arithmetic`: simple `A op B [op C …] = T` equations with `+ - × * ÷ /`; the computed value is
  compared with `T` within a rounding tolerance; division by zero is `cannot_verify`.
- `percentage`: `X / Y = Z%` (and optional Chinese `X 占 Y 的 Z%`) recomputed as `X / Y * 100`.
- `sample_size`: `n = 120`, `样本量 120`, `120 名参与者`-style values are checked against the numeric
  tokens of active evidence quotes (`match` when found; otherwise `cannot_verify`, never
  `mismatch` because the source may hold raw data).
- `number`: quantitative tokens (percentages, decimals, values after `=`, `<`, `>`, `≈`, `±`) are
  compared with active evidence quotes; missing evidence or missing token is `cannot_verify`.
- `citation_p`: `[P#]` markers are checked against the project paper library count/positions.
- `citation_key`: `\cite{key}` and standalone `@key` references are checked against the project's
  BibTeX keys; missing library is `cannot_verify`.

Items are ordered deterministically and reuse the same paragraph block indices as claims/review.

### Research maps (`researchmap.*`)

A `ResearchMap` is `{ schema:"sciark-researchmap@1", projectId, label, draftId, revision,
generatedAt, topics[], methods[], populations[], controversies[], gaps[], evidenceGaps[],
counts{ papers, analyzed, missingAnalysis, evidence, activeEvidence, staleEvidence, claims,
acceptedClaims, pendingClaims, materials, notes, glossaryTerms } }`. `topics[]` combines the
analysis coverage rows with paper lists, stance counts, designs/methods/populations, evidence
counts and claim counts; `methods[]`/`populations[]` are `{ name, count, paperIds[] }`; `gaps[]`
mirror coverage gaps and `evidenceGaps[]` flag topics without active evidence, with stale
evidence or with pending claims. `controversies[]` use the same neutral `Conflict` shape.

| Method | Params | Result |
| --- | --- | --- |
| `researchmap.generate` | `{ projectId, label?, draftId? }` | `{ map: ResearchMap }` |
| `researchmap.save` | `{ projectId, label?, draftId? }` | `{ snapshot: ResearchMapMeta }` |
| `researchmap.list` | `{ projectId, limit? }` | `{ snapshots: ResearchMapMeta[] }` |
| `researchmap.get` | `{ projectId, id }` | `{ snapshot: ResearchMapSnapshot }` |
| `researchmap.delete` | `{ projectId, id }` | `{ deleted:true }` |
| `researchmap.diff` | `{ projectId, fromId, toId }` | `ResearchMapDiff` |

`ResearchMapMeta` is `{ id, projectId, label, draftId, revision, contentHash, createdAt, counts }`;
`researchmap.get` returns the meta plus `payload` (the stored map). `contentHash` is the SHA-256 of
the canonical map payload excluding `generatedAt` and `label`, so unchanged database state yields
the same hash and `researchmap.diff` can report `sameContent:true`. The diff lists
`topicsAdded`/`topicsRemoved`, `topicChanges[]` (changed `fields[]` with before/after values),
`methodsAdded`/`methodsRemoved`, `gapsAdded`/`gapsRemoved`, `controversiesAdded`/
`controversiesRemoved` and per-count `before`/`after` values with a Chinese `summary`. Maps are
local snapshots; they never call a model or upload data.

## Phase 2 - reading, evidence and knowledge archive (0.25.0, contract still 1)

Core 0.25.0 adds multi-format material ingestion with snapshot provenance, note/screenshot archives,
a project glossary and explain history. Migration `005_knowledge_archive` creates the additive
tables `materials`, `material_texts`, `material_snapshots`, `notes`, `note_links`,
`glossary_terms` and `explain_history`.

### Materials (PDF / DOCX / Markdown / TXT / RIS / BibTeX)

| Method | Params | Result |
| --- | --- | --- |
| `materials.capabilities` | `{}` | `{ schema:"sciark-ingest@1", parserVersion:"sciark-ingest@1", formats[], ocr:{ available:false, note }, limits:{ maxBytes, maxTextChars }, passageChars }` |
| `materials.import` | `{ projectId, format, fileName?, sourcePath?, text?, title?, authors?, year?, doi?, source?, ocr? }` | `{ material, text:{ chars, preview }, snapshot, passageCount, paperId, imported?, duplicates?, createdPaper? }` |
| `materials.list` | `{ projectId, kind?, paperId?, limit? }` | `{ materials[] }` |
| `materials.get` / `materials.read` | `{ projectId, id }` | `{ material }` / `{ material, text }` |
| `materials.delete` | `{ projectId, id }` | `{ deleted:true }` |
| `materials.snapshots` | `{ projectId, materialId?, limit? }` | `{ snapshots[] }` |
| `materials.snapshot` | `{ projectId, materialId }` | `{ snapshot }` |
| `materials.diff` | `{ projectId, materialId, fromSnapshotId?, toSnapshotId? }` | `{ materialId, from, to, added[], modified[], removed[], unchanged, summary }` |

- `format` is one of `pdf`, `docx`, `md`, `txt`, `bibtex`, `ris`. `pdf`/`docx` require a readable
  `sourcePath` ≤50 MiB; text formats accept `text` or a UTF-8 `sourcePath`. Files are copied to the
  project's `materials/` folder; `sha256`, `bytes`, `fileName` describe the stored copy.
- PDF text is extracted page by page with `lopdf`; a valid PDF with no extractable text (scanned)
  returns status `needs_manual` with `errorCode:"no_extractable_text"` and an honest message; a
  corrupt PDF returns status `failed` with `pdf_parse_failed`. `ocr:true` never fakes OCR: it
  records status `failed` with `errorCode:"ocr_unavailable"` (no OCR engine is bundled).
- DOCX text is parsed from `word/document.xml` inside the ZIP (stored/deflate entries, paragraph
  and line-break elements, XML entities); corrupt archives return `docx_parse_failed`.
- Materials for PDF/DOCX/MD/TXT link a paper (deduplicated by DOI then normalized title) and are
  indexed as passages with `sourceType:"material"`; PDF page chunks carry `locator.page`.
  `index.sync` includes parsed material texts, and evidence depending on changed material passages
  becomes `stale` exactly like abstract/fulltext passages.
- RIS and BibTeX materials parse records and import them through the same paper deduplication,
  reporting `imported`/`duplicates`; text without a recognizable record is `invalid_params`.
- Each parsed import writes an initial snapshot (`contentHash` of the full text, per-passage
  hashes/snippets with ordinals/pages). `materials.snapshot` records another immutable snapshot;
  `materials.diff` compares two snapshots by ordinal and reports `added` / `modified` / `removed`
  (with snippets) plus `unchanged` and a Chinese summary. Default `to` is the newest snapshot and
  `from` the previous one.
- `materials.capabilities` reports `ocr.available: false` and the supported formats so clients do
  not promise OCR. `materials.delete` removes the stored copy (only inside the project/data dirs),
  snapshots and passages, marking dependent evidence stale.

### Evidence upgrades

- Every evidence card adds `paperTitle`, `paperAuthors`, `paperYear` (optional), `citationKey`
  (same key algorithm as `papers.bibtex`), `page` (optional, from the passage locator) and
  `linkedNoteIds[]` (sorted note ids linked to the evidence card). Existing fields are unchanged.
- `evidence.summary { projectId }` → `{ schema:"sciark-evidence@1", total, active, stale,
  byStatus[], bySourceType[], byPaper[] }`.
- `evidence.revalidateAll { projectId }` re-checks every card's quote against its current passage
  and returns `{ revalidated, active, stale, items:[{ id, paperId, beforeStatus, afterStatus,
  reason }] }` where `reason` is `quote_still_matches`, `quote_not_found` or `passage_missing`.
- `evidence.diff { projectId, id }` explains one card's status against the current passage:
  `{ card, explanation:{ status, reason, quoteFound, passageExists, beforeQuoteHash,
  currentPassageHash?, currentSnippet?, message } }` with `reason` one of `exact_match`,
  `passage_changed`, `passage_missing`, `quote_mismatch`.

### Notes / screenshots / archive

A note is `{ id, projectId, kind ("note"|"screenshot"|"archive"), title, body, folder, paperId,
evidenceCardId, fileName, storedPath, sha256, bytes, mime, tags[], links[{ targetType, targetId }],
createdAt, updatedAt }`.

| Method | Params | Result |
| --- | --- | --- |
| `notes.create` | `{ projectId, kind?, title, body?, folder?, paperId?, evidenceCardId?, tags?, sourcePath?, fileName?, mime? }` | `{ note }` |
| `notes.update` | `{ projectId, id, title?, body?, folder?, tags? }` | `{ note }` |
| `notes.get` / `notes.delete` | `{ projectId, id }` | `{ note }` / `{ deleted:true }` |
| `notes.list` | `{ projectId, kind?, folder?, paperId?, evidenceCardId?, targetType?, targetId?, query?, limit? }` | `{ notes[] }` |
| `notes.folders` | `{ projectId }` | `{ folders:[{ folder, count, kinds:[{ kind, count }] }], total }` |
| `notes.link` / `notes.unlink` | `{ projectId, noteId, targetType, targetId }` | `{ note }` |

`sourcePath` copies an attachment (screenshot or archived file ≤50 MiB) into the project materials
folder and records `fileName`/`bytes`/`sha256`/`mime`. `notes.create`/`update` validate optional
`paperId`/`evidenceCardId` against the project and create an `evidence` link for an
`evidenceCardId`. Link targets are `evidence|material|paper` and must exist in the project; `link`
is idempotent, `unlink` is forgiving. `notes.list` orders newest updated first and supports
case-insensitive substring `query` over title/body/folder/tags. `notes.delete` removes links and
the stored attachment copy.

### Glossary and explain history

- `glossary_terms` is unique per `(projectId, normalizedTerm)` where normalization lowercases and
  collapses whitespace. `glossary.add { projectId, term, definition, aliases?, sourcePaperId?,
  sourcePassageId? }` upserts and returns `{ term }`. `glossary.list { projectId, query?, limit? }`
  returns `{ terms[] }` sorted by normalized term; `glossary.delete { projectId, id }`.
- `explain.record { projectId, paperId?, passageId?, sourceType?, sourceId?, sentence, kind?,
  context?, background?, answer, modelId?, verified? }` stores a completed explanation in
  `explain_history` (`sentence` 4..1200 chars, `answer` 1..20000, `context` ≤1600, `background`
  ≤300, `kind` in `sentence|term|formula|figure|table`). Optional `paperId`/`passageId` must exist
  in the project. `explain.history { projectId, passageId?, paperId?, kind?, limit? }` returns newest
  first; `explain.get { projectId, id }` returns `{ entry }`.
- `copilot.explain` prepare accepts optional `kind` (default `sentence`; `term|formula|figure|table`
  add kind guidance for symbols/diagrams/captions) and `referenceNote` (≤300 characters describing
  a formula, term or figure/table reference); the prompt still requires the three tiers and the
  three parts, and `egress` adds `kind` and `referenceNoteChars`. `ai.verify` is unchanged.

## Update source and automatic updates (0.24.0, contract still 1)

Core 0.24.0 extends the M5.1 update surface without breaking older callers:

- `app.updateSettings` / `app.saveUpdateSettings` settings add `githubRepo` (`owner/repo` slug,
  default empty), `autoCheck` (bool, default `true`) and `autoUpdate` (bool, default `true`).
  `app.saveUpdateSettings` accepts optional `manifestUrl`, `githubRepo`, `autoCheck` and
  `autoUpdate`; omitted members keep their stored values, `manifestUrl: ""` and `githubRepo: ""`
  clear the respective source, and an invalid repo slug is `invalid_params`.
- `app.checkUpdate` adds optional `source` (`auto` default | `manifest` | `github`), `refresh`
  (bool) and `githubRepo` override. Result adds `source` (`manifest` | `github`) and optional
  `downloadUrl`, `releaseUrl`, `sourceNote`. With `source:"auto"` a provided or stored
  `manifestUrl` wins; when it is empty and a GitHub repo is configured (explicit `githubRepo`,
  stored `githubRepo`), the core reads
  `https://github.com/<owner/repo>/releases/latest/download/manifest.json`, validates the same
  `sciark-release@1` manifest (up to 5 redirects, 10 s, 64 KiB) and derives
  `downloadUrl = https://github.com/<owner/repo>/releases/download/v<latest>/<asset.file>` and
  `releaseUrl = https://github.com/<owner/repo>/releases/tag/v<latest>`. `source:"github"`
  requires a repo; `source:"manifest"` keeps the M5.1 behavior. Both empty in `auto` mode remains
  `invalid_params` with the original message.
- Clients offer the bundled default repository `CalciumSparks/SciArk` in the settings UI. On
  startup, when `autoCheck` is enabled, clients run one automatic `app.checkUpdate`; when
  `autoUpdate` is also enabled and the result is available with a `downloadUrl`, they download
  the asset over HTTPS (redirects allowed, bounded size, timeouts), stream it to a temporary
  `.part` file, and only after the byte length and SHA-256 match the manifest stage the update.
  A mismatch deletes the partial download and reports `更新包校验失败`. Windows extracts the
  verified zip into a versioned local updates folder after validating archive entries stay inside
  the destination and required files exist, then asks the user before launching the new version
  and exiting. Android stores the verified APK in the app cache and launches the system package
  installer with a FileProvider URI after the user allows installation from SciArk. Nothing is
  installed silently; failures are shown to the user and leave the current version intact.

## M6 additions (connector registry, audit trail and run traces, contract still 1)

M6 adds the RoadMap vNext audit layer. The core never calls a third-party service: a client performs
the call (or opens a browser), then records what happened. This keeps credentials, article text and
PDF bytes out of the core database, and lets GTK/Android read the same trail without network code.

### Connector registry

`connector.registry` is static data compiled into the core (`sciark-connectors@1`). Each entry has
`id`, `name`, `kind`, `mode`, `requiresConfirmation`, `requiresAccount`, `lines` and `boundary`.

- `mode` is one of `read_only`, `external_open`, `external_manual`, `user_confirmed`,
  `user_confirmed_upload`, `local`.
- `requiresConfirmation: true` means a recorded `ok` event must carry `userConfirmed: true`
  (a `skipped` event is allowed without it).
- `lines` names the RoadMap lines (`ft`, `an`, `ed`, `gv`, `lg`, `bl`).
- The registry is not editable at runtime: adding a connector is a core release.

### RPCs

```
connector.registry                        -> { schema, connectors[] }
connector.record { projectId, connectorId, action, target?, paramsSummary?, status, userConfirmed?, resultPath?, errorCode? }
                                          -> { event }
connector.events { projectId, limit? }    -> { events[] }

run.start  { projectId, kind, title }                        -> { run }
run.frame  { projectId, runId, seq?, kind, title, payload? }  -> { frame }
run.finish { projectId, runId, status, summary?, error? }     -> { run }
run.list   { projectId, limit? }                              -> { runs[] }
run.frames { projectId, runId }                               -> { frames[] }

trace.timeline { projectId, limit? }                          -> { entries[] }
```

- Every method here is project-scoped; an unknown project is `not_found`, an empty `projectId` is
  `invalid_params`.
- `connector.record`: `connectorId` must exist in the registry; `action` is 1..40 characters;
  `target` is at most 500; `paramsSummary` at most 400; `status` is `ok | failed | skipped`;
  `resultPath` at most 500; `errorCode` at most 40. Unknown fields are ignored.
- `connector.events`: newest first, `limit` 1..100 (default 50). A project that has never recorded
  an event returns an empty list, not an error.
- `kind` for `run.start` is one of `fulltext`, `analysis`, `editor`, `vcs`, `longform`, `bilingual`,
  `connector`, `generic`; `title` is 1..200 characters. The run starts in `running`.
- `run.frame`: `kind` is one of `input`, `tool`, `retrieval`, `output`, `failure`, `note`;
  `title` 1..200; `payload` at most 4000 characters (a human-readable summary, not a log dump).
  `seq` is optional; when omitted the next integer is used. An explicit `seq` must be a positive
  integer and unique within the run (`invalid_params`). Frames cannot be appended after the run
  finishes. `frameCount` is incremented atomically with the insert.
- `run.finish`: `status` is `succeeded | failed | cancelled`; `summary` and `error` are at most 2000.
  Finishing an already terminal run with the same status returns the run unchanged; a different
  status is `invalid_params`.
- `trace.timeline` merges runs and connector events for one project, newest first by `at`, and
  truncates to `limit` (1..100, default 50). Each entry is
  `{ entryType: "run" | "connector", at, refId, title, status }`.

### Tables (additive)

```
connector_events(event_id PK, project_id, connector_id, action, target, params_summary,
                 status, user_confirmed, result_path, error_code, created_at)
workflow_runs(run_id PK, project_id, kind, title, status, started_at, finished_at,
              summary, error, frame_count)
run_frames(frame_id PK, run_id, project_id, seq, kind, title, payload, created_at,
           UNIQUE(run_id, seq))
```

All three are created lazily on the first write; reads on a project without them return empty
collections, so a read never mutates a database. Timestamps are ISO-8601 UTC strings.

### Honest boundaries

- The audit row stores what the client says it did; the core cannot verify a third-party response.
- `connector_events` is not a replay engine: it stores targets and summaries, never full article
  text, PDF bytes, API keys or account cookies.
- The registry marks tools that need an account (`requiresAccount`) so clients can gate them; the
  core stores no credentials.
- Runs are bookkeeping, not scheduling: starting a run does not execute work, and finishing it does
  not retry anything.

## M7 additions (full-text acquisition ledger, contract still 1)

Core `0.17.0` adds the FT-1 ledger. The core performs **no network I/O**: a client resolves a
candidate URL, fetches and validates the bytes, extracts text, then reports the outcome. The
leadership answer ("what do we have, where did it come from, what failed and why") lives in SQLite.

### Methods

| Method | Params | Result |
| --- | --- | --- |
| `fulltext.capabilities` | `{}` | `{schema, minChars, maxChars, sources}` |
| `fulltext.get` | `{projectId, paperId}` | `{record}` (null before the first attempt) |
| `fulltext.read` | `{projectId, paperId}` | `{record, text}` |
| `fulltext.list` | `{projectId, state?, limit?}` | `{records}` newest update first |
| `fulltext.begin` | `{projectId, paperId, acquisition, source?, url?}` | `{record}` in `fetching` |
| `fulltext.finish` | terminal payload (below) | `{record}` |
| `fulltext.attempts` | `{projectId, paperId, limit?}` | `{attempts}` newest first |

### Semantics

- `capabilities` maps every literature source to `access` (`full | hybrid | metadata`) and
  `acquisition` (`direct_pdf | oa_lookup | landing | manual`). arXiv is `direct_pdf`; Europe PMC,
  PubMed, OpenAlex and DOAJ are `oa_lookup` (only links marked open/free); all campus subscription
  sources are `manual` — the app never drives a campus login or stores credentials for fetching.
- `begin` requires an existing project and paper. It creates or reuses the row, sets
  `state = "fetching"`, increments `attempts`, clears the previous error and appends a
  `started` attempt row. Re-calling it is the retry path.
- `finish` accepts `parsed | needs_manual | failed | cancelled` and requires the row to be in
  `fetching`, so a stale client cannot overwrite a terminal state. A `parsed` record needs
  `bytes > 0`, `pages > 0`, a 64-character lowercase hex `sha256` and at least 200 characters of
  extracted text (at most 2,000,000 characters stored). `failed` and `needs_manual` need an
  `errorCode`; `httpStatus`, when present, is 100..599. Each finish appends one attempt row with
  `outcome = ok | failed | needs_manual | cancelled` — the reason travels with the status.
- `get`/`list` return the record without text so lists stay small; `read` returns the text for the
  analysis and RAG stages. Records for unknown papers or projects are `not_found`.

### Tables (additive)

```
fulltext_records(project_id, paper_id, state, acquisition, source, url, sha256, bytes, pages,
                 chars, text, error_code, error_message, attempts, fetched_at, created_at,
                 updated_at, PRIMARY KEY(project_id, paper_id))
fulltext_attempts(id PK, project_id, paper_id, attempt, outcome, http_status, url, error_code,
                  note, created_at)
```

Both are created lazily on the first read or write; timestamps are ISO-8601 UTC strings.

### Honest boundaries

- The ledger stores what the client fetched; the core cannot prove the bytes came from the URL.
- No paywall bypass, no campus SSO, no cookies or API keys in the core. `manual` records are
  user-supplied downloads.
- `chars` is the extracted-text count, not a claim that the PDF is complete; a truncated or
  failed extraction must be reported as `failed`/`empty_text` by the client rather than
  backfilled from the abstract.
- Text is stored for local analysis only and is not sent anywhere by the core.
## M8 additions (structured paper analysis and topic coverage, contract still 1)

Core `0.18.0` adds AN-1. The rule engine is deterministic and offline: the same title, abstract
and tags always produce the same analysis. A client may refine the result with a model and send
it back with `engine: "ai"`, or send a hand-edited one with `engine: "manual"`; the core never
calls a model.

### Methods

| Method | Params | Result |
| --- | --- | --- |
| `analysis.get` | `{projectId, paperId}` | `{analysis}` (null before the first run) |
| `analysis.run` | `{projectId, paperId}` | `{projectId, paperId, paperTitle, analysis, updatedAt}` |
| `analysis.save` | `{projectId, paperId, analysis}` | the stored analysis |
| `analysis.list` | `{projectId, limit?}` | `{schema, total, records}` newest update first |
| `analysis.coverage` | `{projectId}` | `{schema, totalPapers, analyzed, missingAnalysis, noAbstract, rows, gaps, markdown, generatedAt}` |

### Analysis shape

`analysis` carries `question`, `design`, `sample`, `stance`, `evidence`, `replicability`,
`methods[]`, `findings[]`, `limitations[]`, `missing[]`, `labels[]`, `confidence`, `engine`,
`model`.

- `design` is one of `meta_analysis | systematic_review | rct | cohort | case_control |
  cross_sectional | experiment | qualitative | review | theoretical | unknown`.
- `stance` is one of `supports | mixed | refutes | unclear` and describes the paper's own
  direction, not a verdict about a claim.
- `evidence` is `high | moderate | low | unknown`; `replicability` is
  `high | medium | low | unknown`.
- Each label is `{axis, label, confidence, source}` with `axis` in
  `design | topic | direction | population | evidence` and `source` in `rule | ai | manual`.
- `missing` lists what the record does not report (for example `摘要`, `样本量`, `主题标签`);
  the rule engine writes `未报告`-style gaps instead of filling them.

### Semantics

- `analysis.run` requires an existing paper in the project. It reads title, abstract and
  `tags_json`, extracts design/stance/sample/population/findings/limitations with documented
  keyword rules, and upserts the row with `engine = "rule"`.
- `analysis.save` validates every choice, caps each free-text field at 1,000 characters, each
  list at 12 items of 500 characters, labels at 20 and confidence at 0..1. Unknown choices are
  `invalid_params`; a paper outside the project is `not_found`.
- `analysis.coverage` groups papers by their first tag (`未归类` when absent). Stored stances
  produce `supports/mixed/refutes/unclear`; papers without an analysis count as `unclear` and
  `missingAnalysis`. Gaps include `thin` (<2 papers), `no_support`, `weak_design` (no
  meta-analysis, systematic review, RCT, cohort or case-control) and `missing_analysis`;
  `no_abstract` is project-wide. The Markdown declaration repeats the counts and states the
  rule-based limitation.
- `analysis.get` returns `{analysis: null}` before the first run; `list` never invents rows.

### Tables (additive)

```
paper_analyses(project_id, paper_id, paper_title, payload, engine, model, created_at,
               updated_at, PRIMARY KEY(project_id, paper_id))
```

`payload` is the JSON analysis; the table is created lazily. Timestamps are ISO-8601 UTC.

### Honest boundaries

- The rule engine classifies from title/abstract/tags only. It does not read the PDF, cannot
  detect contradictions inside a paper and must not be presented as peer review.
- A blank or short abstract lowers confidence and adds `missing` entries; the confidence value
  is a signal, not a probability of correctness.
- Coverage counts stored analyses; it is not a systematic review, a meta-analysis or a claim of
  completeness. Citation and page numbers still need the original text.
- AI refinement runs in the client; the core stores the result with its engine and model so the
  UI can always say where a label came from.

## M9 - editor diagnostics, suggestions and paragraph provenance

Native editor layer for ED-1. The core only reads what the client hands it and writes what the
client confirms; the client renders the diff and decides. No model is called from the core.

### Methods

| Method | Params | Result |
| --- | --- | --- |
| `editor.diagnostics` | `{projectId, draftId, sectionKey}` | `{schema, draftId, sectionKey, paragraphCount, flaggedCount, paragraphs:[{blockIndex, chars, sentenceCount, excerpt, diagnostics:[{kind, severity, message, hint}]}]}` |
| `editor.suggest` | `{projectId, draftId, sectionKey}` | `{schema, draftId, sectionKey, created, skipped, suggestions:[Suggestion]}` |
| `editor.createSuggestion` | `{projectId, draftId, sectionKey, blockIndex, originalText, proposedText, rationale, source}` | `Suggestion` |
| `editor.listSuggestions` | `{projectId, draftId, status?, limit?}` | `{schema, suggestions:[Suggestion]}` |
| `editor.decide` | `{projectId, draftId, suggestionId, decision: accept\|reject}` | `{suggestion, applied, draft?}` |
| `editor.provenance` | `{projectId, draftId}` | `{schema, draftId, summary:{paragraphs,aiDraft,humanEdited,mixed,acceptedSuggestion,untracked}, paragraphs:[{sectionKey, blockIndex, provenance}]}` |
| `editor.events` | `{projectId, draftId, limit?}` | `{schema, events:[{id, kind, suggestionId, detail, createdAt}]}` |

`Suggestion = {id, projectId, draftId, sectionKey, blockIndex, baseHash, originalText,
proposedText, rationale, source, status, createdAt, updatedAt, decidedAt?}`. Status is one of
`pending|accepted|rejected|stale`; source is `rule|ai|manual`.

### Semantics

- Diagnostics are lexical: `long_sentence` (>120 non-space characters), `hedge_stack` (three or
  more hedging words), `stock_phrase` (fixed list, e.g. 综上所述/值得注意的是/众所周知) and
  `list_of_three` (首先+其次+最后). They are hints, not a promise of better prose.
- `suggest` writes rule proposals for stock phrases (delete the phrase) and long sentences (split
  at a comma); an identical pending block is reused, not duplicated.
- Every suggestion stores `baseHash = SHA-256(paragraph at write time)`. Accepting re-reads the
  draft; when the hash no longer matches, the record becomes `stale`, `applied` is false and the
  draft is untouched. `reject` only changes status.
- Accept replaces exactly one paragraph, recomputes the section word count, records provenance
  (`accepted_suggestion`, or `mixed` when the paragraph was already `human_edited`/`mixed`) and
  writes an `accepted` event. The core never overwrites a different paragraph.
- `paragraphs` indexes follow paragraph order in the section content (`\n\n`); clients must not
  renumber them.

### Tables (additive)

```
editor_suggestions(id, project_id, draft_id, section_key, block_index, base_hash,
                   original_text, proposed_text, rationale, source, status,
                   created_at, updated_at, decided_at)
editor_paragraphs(project_id, draft_id, section_key, block_index, provenance, updated_at)
editor_events(id, project_id, draft_id, suggestion_id, kind, detail, created_at)
```

Tables are created lazily. Timestamps are ISO-8601 UTC.

### Honest boundaries

- Rule diagnostics cannot judge argument quality, claim-evidence fit or authorship; they only
  flag surface patterns. A clean pass is not evidence of good writing.
- Suggestions never apply automatically and never touch other paragraphs or sections.
- Accepted text is attributed to the suggestion ledger; the core does not claim to distinguish
  AI text from human text beyond the recorded provenance values.
- This layer is not a plagiarism check, an AI detector or a peer review.

## M10 - project-local version history (GV-1)

Seven methods expose a local Git repository per project. The repository lives at
`<dataDir>/vcs/<projectId>`; the only tracked path is `.sciark/state.json`, a JSON export of the
project's drafts (id, title, sections, LaTeX source, template id, created/updated timestamps).
The database, attachments, exports, snapshots and keys are ignored and never staged. Nothing is
pushed, uploaded or shared: this is a local safety net.

```
vcs.status   {projectId}                      -> {schema:"sciark-vcs@1", repoPath, gitAvailable,
                                                  initialized, branch, head, headShort, headMessage,
                                                  headAt, dirty, commits}
vcs.init     {projectId, author?}             -> status (creates the repository, .gitignore,
                                                  first commit "初始化版本库" and an audit event)
vcs.commit   {projectId, message?, author?}   -> {created, commit}
vcs.log      {projectId, limit?}              -> {commits:[{hash, shortHash, message, author, at}]}
vcs.diff     {projectId, hash}                -> {hash, patch, truncated}
vcs.restore  {projectId, hash, confirm, author?}
                                              -> {restored, hash, drafts, safetyCommit, commit}
vcs.events   {projectId, limit?}              -> {events:[{eventId, kind, hash, message, createdAt}]}
```

Semantics:

- `commit` rewrites the export, stages exactly `.sciark/state.json`, and returns
  `created:false` with the current head when the export is byte-identical to the last commit.
  Messages default to "版本快照" and are capped at 300 characters (newlines become spaces).
- `restore` requires `confirm:true`; an unknown or ambiguous hash is `not_found`. If the working
  tree is dirty it first creates a safety commit ("恢复前自动提交"). It then reads
  `.sciark/state.json` from that commit, validates the schema and project id, upserts every draft
  it contains inside one transaction and commits "恢复到 <short>". Drafts created after the
  commit are **not deleted**, and the citation ledger is untouched — a restore is additive, never
  a database rollback.
- `diff` shows only the state file, capped at 20,000 characters with `truncated:true`.
- A restore whose export already matches the commit stages nothing: restored:true with
  commit:null and no Git failure.
- Git is executed directly (no shell), with `GIT_TERMINAL_PROMPT=0` and `LC_ALL=C`; a missing
  Git binary is `invalid_params` with an explicit message. All Git failures keep the core error
  envelope and never panic.
- `vcs_events` records init/commit/restore rows (event id, kind, hash, message, timestamp).

### Honest boundaries

- GV-1 versions drafts only; papers, analyses, annotations, suggestions and settings are not in
  the snapshot. It is not a backup, not a sync service and not a merge tool (no branches, no
  conflict resolution, no remote, no push).
- A restore recreates the drafts recorded at that commit but leaves later drafts in place, so the
  database is not an exact replica of the commit.
- Timestamps and authors come from Git configuration passed on the command line; they are not
  identities or signatures.
## M11 - long-form blueprint, chapter contracts and digests (0.21.0)

`longform.get`, `longform.build`, `longform.save`, `longform.chapter`, `longform.digest`,
`longform.digests` and `longform.progress` add the LG-1 planning skeleton. A blueprint is a plan,
never generated prose.

### Methods

| Method | Params | Result |
| --- | --- | --- |
| `longform.get` | `{ projectId }` | `{ blueprint: Blueprint \| null }` |
| `longform.build` | `{ projectId, draftId?, title?, targetWords? }` | `{ blueprint }` |
| `longform.save` | `{ projectId, title, draftId?, volumes[], chapters[] }` | `{ blueprint }` |
| `longform.chapter` | `{ projectId, chapterId, status?, targetWords?, purpose?, note?, evidence? }` | `{ chapter, updatedAt }` |
| `longform.digest` | `{ projectId, chapterId, summary, citations?, words?, markDone? }` | `{ digest, chapter, updatedAt }` |
| `longform.digests` | `{ projectId, chapterId?, limit? }` | `{ digests[] }` |
| `longform.progress` | `{ projectId }` | `{ schema, built, chapters, planned, drafting, done, words, targetWords, percent, evidence, nextChapter?, updatedAt }` |

### Semantics

- `build` reads the newest draft (or `draftId`) and creates one chapter per draft section, one
  `main` volume, a target of `wordCount * 2` clamped to 100..20,000, and a default evidence budget
  of 5 papers / 3 citations / 1 figure. Without a draft it creates a single `正文` chapter with
  3,000 words. It never invents a section, citation or result.
- `save` validates the whole plan: 1..12 volumes, 1..200 chapters, unique ids, `volumeId` must
  reference a volume, status in `planned|drafting|done`, targets 100..200,000, budgets 0..2,000,000,
  titles 1..200 characters. Invalid input is `invalid_params` and nothing is written.
- `chapter` is a partial update; omitted fields keep their stored values.
- `digest` appends an immutable checkpoint, raises the chapter's `words` to the supplied value
  (never lowers it) and marks the chapter `done` only with `markDone: true`. It does not rewrite
  draft text.
- `progress` totals words against plan targets (`percent` is clamped to 0..100) and returns the
  first unfinished chapter as `nextChapter` for resume. An unbuilt plan returns `built: false` and
  zeroed counters.

### Tables

`longform_blueprints(project_id PK, payload, created_at, updated_at)` stores the blueprint JSON.
`longform_digests(id, project_id, chapter_id, summary, citations, words, created_at)` is append-only.

### Honest boundaries

- LG-1 plans and checkpoints only: it does not write, compile or typeset chapters, and `percent`
  is plan progress, not a claim about manuscript quality.
- Evidence budgets are targets supplied by the plan or the default; the core does not verify that
  the papers or citations exist.
- There is no cross-check between a chapter's `sectionKey` and the current draft: renaming a
  section does not migrate the blueprint.

## M12 - evidence workspace, hybrid retrieval, CAS documents and model profiles (0.22.0)

Core 0.22.0 adds the evidence-centric workspace while keeping every v1 envelope and method.
The Linux/GTK client and its packaging were removed; Windows and Android are the supported native
clients. Legacy `lan.*`, `vcs.*` and update methods remain compatibility surfaces and are not used
by the new workspace.

### Methods

| Method | Params | Result |
| --- | --- | --- |
| `projects.update` | `{ id, title?, field?, question?, summary?, researchType?, stage? }` | `ProjectSummary` |
| `document.get` | `{ projectId, draftId? }` | flattened DraftDocument + `{ revision, headRevisionId?, mode }` |
| `document.apply` | `{ projectId, draftId?, title?, sections?, latexSource?, templateId?, baseRevision, kind?, label? }` | same envelope |
| `document.patchSection` | `{ projectId, draftId, sectionKey, baseRevision, content, title?, kind?, label? }` | same envelope |
| `document.history` / `revisions.list` | `{ projectId, draftId?, limit? }` | `{ revisions[], revision, headRevisionId? }` |
| `document.restore` / `revisions.restore` | `{ projectId, draftId?, revisionId, baseRevision, label? }` | restored document as a new revision |
| `index.sync` | `{ projectId }` | `{ sources, passages, created, updated, deleted }` |
| `index.status` | `{ projectId }` | `{ passages, vectors, models[] }` |
| `index.pending` | `{ projectId, modelId, limit? }` | `{ modelId, pending[] }` |
| `index.putVectors` | `{ projectId, modelId, items:[{ passageId, textHash, vector }] }` | `{ modelId, written }` |
| `search.query` | `{ projectId, query, limit?, modelId?, queryVector?, paperId?, sourceType? }` | `{ hits[], totalPassages, lexicalCandidates, vectorCandidates, fusion }` |
| `evidence.create` | `{ projectId, passageId, quote?, note?, tags? }` | EvidenceCard |
| `evidence.list` | `{ projectId, paperId?, status?, limit? }` | `{ cards[] }` |
| `evidence.update` | `{ projectId, id, note?, tags? }` | EvidenceCard |
| `evidence.delete` / `evidence.revalidate` | `{ projectId, id }` | `{ deleted:true }` / EvidenceCard |
| `claims.create` | `{ projectId, draftId, sectionKey, blockIndex, claimText, passageId, evidenceCardId?, relation?, score?, modelId? }` | ClaimLink |
| `claims.list` | `{ projectId, draftId?, status?, limit? }` | `{ claims[] }` |
| `claims.decide` | `{ projectId, id, decision }` | ClaimLink |
| `models.profiles.get` | `{}` | `{ profiles[] }` |
| `models.profiles.save` | `{ id?, label, kind, transport, baseUrl?, model, enabled?, dimensions?, cliAgent? }` | `{ profile }` |
| `models.profiles.delete` | `{ id }` | `{ deleted:true }` |
| `ai.tasks.list` | `{}` | `{ schema:"sciark-ai-tasks@1", tasks:[{ id, version, description, temperature, maxTokens, output }], guards[] }` |
| `ai.tasks.prepare` | `{ taskId, inputs }` | `{ schema, taskId, version, temperature, maxTokens, output, messages[{ role, content }], outputSchema?, egress:{ totalChars, evidenceCount, evidenceChars, hasFulltext, passageIds[] } }` |
| `ai.verify` | `{ taskId, payload }` | `{ taskId, ok, citations[]?, invalidCitations[]?, violations[{ code, detail }], suggestions[]? }` |
| `campus.calibration` | `{}` | `{ schema:"sciark-campus-calibration@1", platforms:[{ adapter, database, fixture, rowsSelector, entryMode, calibrated, calibrationNotes }] }` |
| `discover.report.save` | `{ projectId?, kind:"search"\|"campus"\|"ai_rank", query, payload:object }` | `{ report:{ id, projectId, kind, query, payload, createdAt } }` |
| `discover.reports.list` | `{ projectId?, limit? }` | `{ reports[] }` |
| `ai.usage.record` | `{ projectId?, taskId, version?, modelId, promptTokens?, completionTokens?, totalTokens?, elapsedMs?, outcome? }` | `{ schema, id, createdAt, totalTokens, outcome }` |
| `ai.usage.summary` | `{ projectId?, since? }` | `{ schema, calls, promptTokens, completionTokens, totalTokens, elapsedMs, byTask[], byModel[], budget{ dailyTokenLimit, windowStart, usedInWindow, remaining?, exceeded } }` |
| `ai.budget.get` | `{}` | `{ schema, budget:{ dailyTokenLimit } }` |
| `ai.budget.set` | `{ dailyTokenLimit }` | `{ schema, budget:{ dailyTokenLimit } }` |

`conflict` is a new additive error code used when a document/vector precondition no longer
matches; `error.data` carries `currentRevision` and `headRevisionId` for document conflicts.

### Semantics

- **Migrations and backup**: `_sciark_migrations` records applied additive migrations. Before the
  first pending migration of a database that already has a `projects` table, the core writes a
  consistent `VACUUM INTO` backup under `<dataDir>/backups/`. Migrations run under `BEGIN IMMEDIATE`.
- **CAS documents**: `document.*` requires an exact `baseRevision`. The first write starts at
  revision 1; every apply/patch/restore appends an immutable snapshot to `revisions` and advances
  `document_meta`. A stale revision returns `conflict` without touching the draft. Restore appends
  a new revision and never deletes older ones. A legacy `drafts.save` still works and bumps the
  revision when document history already exists. `mode` is `structured` or `raw-latex`; a document
  with no structured section content and a non-empty `latexSource` is reported as `raw-latex`.
- **Longform safety**: `longform.build` now merges existing chapters by `sectionKey` (preserving
  id/status/purpose/note/contract/words), keeps only unmatched non-planned or digested chapters at
  the end, and never deletes digest rows. Explicit `targetWords` overrides derived targets; derived
  targets remain `wordCount * 2` clamped to 100..20,000. `order` is unique and non-negative; resume
  ordering uses it. `editor.decide` runs in one immediate transaction with guarded status updates,
  and accepting a suggestion appends a revision when history exists.
- **Passages**: `index.sync` deterministically chunks each project paper abstract and stored
  full text into passages ≤1400 characters, records an exact `textHash`, and preserves passage ids
  for unchanged text. Changed/removed passages invalidate vectors and mark dependent evidence
  `stale`. Old plain-text full text gets character/section-part locators, never fake page numbers.
- **Vectors and hybrid ranking**: vectors are int8-quantized by the client-supplied model and
  stored per `(passageId, modelId)` with dimension and source hash; mismatched source hashes or
  dimensions are rejected. `search.query` returns BM25 lexical and cosine-vector rankings fused
  by reciprocal rank fusion; missing vectors or model ids simply fall back to lexical-only.
- **Evidence and claims**: an evidence quote must be an exact substring of its passage (line endings
  normalized), is stored with a SHA-256 quote hash, and becomes `stale` when the passage changes.
  Claims must anchor to literal text of the referenced draft block; accepting a claim re-checks the
  block and marks it `stale` if the claim no longer exists. Core never calls a model.
- **Model profiles**: profiles are non-secret (`chat|embedding|rerank|layout`, `openai|byok|local-cli|local-onnx`; 0.30 adds `byok` and `local-cli`, with optional `cliAgent` restricted to `local-cli`).
  `apiKey` and unknown fields are rejected. OpenAI-compatible endpoints must use HTTPS except for
  `localhost`, `127.0.0.1` and `[::1]`; the same policy applies to `ai.saveSettings`. Keys, model
  HTTP calls, ONNX inference and user consent remain in Windows/Android clients.
- **Retired UI, compatible core**: the update-check, LAN-collaboration and external-Git flows are
  no longer product navigation. Their v1 RPCs remain for compatibility and their data is left
  untouched. The active workspace is the five-space Windows research desk and the Android companion.
- **AI task contracts**: `copilot.answer` inputs are `{ question, researchQuestion?, evidence:[{ passageId, paperId?, source, text }] }`
  (1..8 evidence items; each excerpt bounded to 900 characters, total evidence ≤6000; the core
  truncates client text and reports the real bounded counts in `egress`). `copilot.explain`
  (0.23, sentence-level close reading) inputs are `{ sentence, context?, background?,
  researchQuestion?, evidence?:[] }` (sentence 4..1200 characters, context ≤1600, background
  ≤300, optional evidence 0..8 items bounded to 2000 characters); the core compiles a
  three-tier prompt (通俗易懂 / 专业解读 / 深入探究), each with 「这句话在说什么 / 拆开看 /
  前置与关联概念」, and reports `sentenceChars`, `contextChars` and `backgroundChars` in
  `egress` without ever requiring the whole paper. `review.paragraph`
  inputs are `{ paragraph, evidence[] }` (paragraph 4..8000 characters, 0..8 evidence items).
  For `literature.expand` / `literature.rank`, each violation in `ai.verify` also carries a
  Chinese `suggestion` (when a violation has a specific repair hint) and the result carries a
  top-level `suggestions[]` array of de-duplicated fix hints (for example "请只返回一个 JSON
  对象（不要 Markdown 围栏或额外说明）。", "index 超出 candidateCount，请只评价候选列表中的文献。") so
  clients can show actionable repair guidance instead of a bare rejection. The
  `literature.rank` `ai.tasks.prepare` `egress` block also reports `candidateCount` and
  `abstractChars` (the per-candidate abstract ceiling, 420), letting clients explain candidate
  truncation; clients clip to 30 candidates locally and must say so when more records exist.
  Unknown tasks or invalid inputs are `invalid_params`. `ai.verify` for `copilot.answer` takes
  `{ answer, evidenceIds[] }` and requires every `[P#]` to be within `1..=evidenceIds.len()` and at
  least one citation; for `copilot.explain` it takes the same payload shape, checks the three
  section headings and three structural parts (`missing_section` / `missing_part`) and validates
  any `[P#]` against `evidenceIds` (citations are optional when no evidence was sent); for
  `literature.expand` inputs are `{ query }` (2..=1000 characters) and returns a JSON output
  contract for `{"english","chinese","concepts"}`; `ai.verify` takes `{ reply }` and requires a
  parseable JSON object with a non-empty English or Chinese query and optional string concepts.
  `literature.rank` inputs are `{ question, candidates:[{ index, title, authors?, year?, venue?,
  abstract?, source? }] }` (1..=30 candidates, abstracts clipped to 420 characters) and returns a
  JSON output contract for `{"summary","items":[{"index","score","reason"}]}`; `ai.verify` takes
  `{ reply, candidateCount? }` and rejects missing items, unknown or duplicate indices, scores
  outside `0..=1` and empty reasons. Clients perform the model transport, redact locally and
  confirm the egress scope; a local keyword fallback is used when no model is configured.
  For `review.paragraph` it takes `{ original, proposed }` and reports
  `citation_dropped|added`, `url_dropped|added`, `number_dropped|added`,
  `hedge_dropped|added` (classes: negation, possibility, reporting, limitation), `empty` or
  `unchanged`. `editor.createSuggestion` with `source:"ai"` rejects proposals that violate the
  fidelity guard, and `editor.decide` re-checks stored AI proposals before applying them. Core
  strips/normalises CRLF and CR to LF for paragraph blocks in `editor.*` and for `document.*`
  writes. Model transport remains client-side; the Windows `ModelGateway.ChatStreamAsync` uses
  SSE (`stream:true` in the OpenAI-compatible chat body, `data:` frames, `[DONE]`) with the same
  response caps, redirect refusal and cancellation rules as the non-streaming call. Clients
  redact emails, phone numbers, ID numbers and IPv4 addresses locally before any outbound model
  request (in-memory placeholder map only; users still confirm the egress scope).
- **AI usage and daily budget**: `ai_usage` is an append-only local ledger of non-secret
  accounting metadata: task id/version, model profile tag, prompt/completion/total tokens,
  elapsed milliseconds, outcome (`ok|failed|cancelled`) and timestamp. Tokens are bounded
  0..1,000,000,000 per call; when `totalTokens` is omitted or zero it is computed as
  prompt+completion. `ai.usage.summary` totals rows for one project (or all when `projectId` is
  omitted) with `since` as an inclusive ISO-8601 UTC lower bound, grouped by task and model; its
  `budget` block reports the same window usage against the daily limit. `ai.budget.set` stores
  `aiBudget.dailyTokenLimit` (0 = unlimited, max 1,000,000,000) in `settings.json` while
  preserving every other key. Clients are expected to check `budget.exceeded` before sending a
  model request and to append a usage row after each request; the core does not perform model
  calls. Windows streaming asks compatible providers for final usage with
  `stream_options.include_usage = true`. Migration `002_ai_usage` creates the table and indexes.

## Optional model connections - BYOK and Local CLI (0.30.0, contract still 1)

Core 0.30.0 adds two optional chat transports next to the TokenDance gateway (`openai`) and the
local ONNX packs (`local-onnx`). Neither transport requires a TokenDance account, and the core
continues to store only non-secret profile metadata:

- `byok` (bring your own key): an OpenAI-compatible `https://` endpoint chosen by the user, with
  an API key kept only in the client's local secret store (Windows DPAPI / Android Keystore,
  bound to `profileId + origin`). The user fills the API key, endpoint URL and model, tests the
  connection in the client, and the provider bills the fees directly; nothing is charged to a
  TokenDance balance. `baseUrl` is required and validated by the existing https-except-loopback
  policy; `model` is required (1..160 chars); `dimensions` stays optional for embedding/rerank.
- `local-cli`: run an agent CLI already installed and logged in on the local computer. `cliAgent`
  is required and must be `claude` (Claude Code) or `codex` (Codex CLI); `baseUrl` must be empty;
  `model` may be empty (use the CLI agent's default model) or a 1..160 char model override;
  `dimensions` must be omitted. Client processes the CLI in non-interactive mode with tools
  disabled / read-only sandbox, never reads or uploads the agent's login token, and the agent
  subscription or API fees are billed by that agent as usual.

Profile validation changes in `models.profiles.save` / `models.profiles.get`:

| kind | allowed transports | notes |
| --- | --- | --- |
| `chat` | `openai`, `byok`, `local-cli` | `local-cli` requires `cliAgent`; `openai`/`byok` require `baseUrl` and `model` |
| `embedding` / `rerank` | `openai`, `byok`, `local-onnx` | `local-cli` is rejected |
| `layout` | `local-onnx` | unchanged |

`ModelProfile` gains optional `cliAgent` (camelCase, omitted when absent). A non-empty `cliAgent`
on any transport other than `local-cli` is `invalid_params`; unknown `cliAgent` values are
`invalid_params`; `local-cli` with a non-empty `baseUrl` or `dimensions` is `invalid_params`.
`models.profiles.save` still rejects unknown fields such as `apiKey`; keys and CLI tokens never
enter the core. Existing `openai` and `local-onnx` profiles remain valid without migration. The
Windows client executes the CLI locally (`LocalCliRunner`) and the Android companion only syncs
the non-secret `local-cli` profile while marking it as Windows-only (`在 Windows 完成`).

## Review - deterministic neutral draft review (0.23.0)

Core 0.23.0 adds a purely local pre-submission review of a structured draft. It never calls a
model, never writes to the database and never accuses an author of misconduct. Every finding
pairs a verifiable textual observation with a benign alternative explanation and an actionable
clarification question (the dual-track pattern of the super-anon-sci paper detective).

### Methods

| Method | Params | Result |
| --- | --- | --- |
| `review.run` | `{ projectId, draftId? }` | `ReviewResult` |
| `review.decide` | `{ projectId, fingerprint, disposition, note? }` | `{ fingerprint, disposition, note, updatedAt }` |

`draftId` defaults to the most recently updated draft of the project, matching `document.get`.
Missing `projectId` is `invalid_params`; an unknown project or a project without a draft is
`not_found`.

`review.decide` records the reviewer disposition of one finding: `resolved` (已处理/已修改),
`needs_material` (需补材料), `false_positive` (误报/无需处理), `cannot_verify` (无法核验) or
`pending` (reset to 未处理). Dispositions are stored per project in the additive
`review_decisions` table (migration `003_review_decisions`) keyed by the finding `fingerprint`;
`pending` deletes the stored row. `note` is optional and bounded to 1000 characters. Invalid
disposition or a fingerprint that is not 1..=64 hexadecimal characters is `invalid_params`.

### Result shape

```jsonc
{
  "schema": "sciark-review@1",
  "projectId": "...",
  "draftId": "...",
  "draftTitle": "...",
  "checkedAt": "ISO-8601 UTC",
  "summary": {
    "total": 5, "high": 1, "clarify": 3, "note": 1,
    "byCategory": { "citation": 2, "statistics": 1, "logic": 1, "language": 1, "structure": 0 },
    "byDisposition": { "pending": 4, "resolved": 0, "needsMaterial": 1, "falsePositive": 0, "cannotVerify": 0 },
    "reviewed": 1,
    "truncated": false,
    "sections": 3, "paragraphs": 12, "claims": 4, "acceptedClaims": 2, "pendingClaims": 1,
    "evidence": 3, "activeEvidence": 2, "staleEvidence": 1
  },
  "findings": [{
    "id": "review-001",
    "fingerprint": "3f9a1c0d5e7b2a44",        // stable 16-hex id used by review.decide
    "severity": "high",                 // high | clarify | note
    "category": "citation",             // citation | statistics | logic | language | structure
    "title": "断言连接已过期",
    "anchor": { "sectionKey": "intro", "sectionTitle": "引言", "paragraphIndex": 0, "snippet": "..." },
    "observation": "客观复核证据",
    "alternative": "替代性良性解释",
    "question": "可操作的核查建议 / 澄清问题",
    "disposition": "pending",           // pending | resolved | needs_material | false_positive | cannot_verify
    "note": ""
  }]
}
```

The fingerprint is the first 16 hex characters of SHA-256 over category, title, anchor
`sectionKey`, `paragraphIndex` and `snippet`. It is stable across re-runs over the same text and
changes when the anchored text or position changes, so a decision follows the exact finding it
was made on. `review.decide` on a `resolved` / `needs_material` / `false_positive` /
`cannot_verify` disposition counts the finding as reviewed in `summary.reviewed` and
`summary.byDisposition`; the review itself still lists the finding (with its disposition) so
the checklist stays complete.

`anchor.paragraphIndex` is the blank-line block index used by `claims.create` (`blockIndex`);
`-1` with empty `sectionKey`/`sectionTitle` marks a finding that is not anchored to a paragraph
(evidence cards, draft-level structure). `snippet` is whitespace-collapsed and bounded to 160
characters. Findings are sorted by severity (`high`, `clarify`, `note`) and truncated to 200;
`summary.total` and `summary.truncated` reflect that cap. `checkedAt` is the only
non-deterministic field: the same database state yields the same findings in the same order.

### Deterministic checks (v1)

- **statistics**: percentages, decimals, values after `=`, `<`, `>`, `≈`, `±`, and `倍` ratios
  in a paragraph must appear among the quantitative tokens of at least one `active` evidence
  quote; plain integers and identifier-glued digits (`P3`, `R1`) are ignored.
- **citation**: assertion wording (表明/显示/导致/显著/研究表明 …) or quantitative wording in a
  paragraph of at least 40 characters with no claim link at all.
- **logic / citation**: `claim_links` in `proposed` (clarify), `rejected` (note) or `stale`
  (high) status, plus anchors whose `blockIndex` is outside the current section. `accepted`
  links raise nothing.
- **citation**: evidence cards whose status is not `active` (for example `stale` after a
  source passage changed).
- **language**: absolute/overclaim wording (首次、前所未有、填补空白、完全证明、绝对、最先进 …)
  and subjective/accusatory wording (造假、伪造、篡改、抄袭、学术不端、欺诈 …). The latter is
  reported only as wording that may need neutral restatement with an alternative reading;
  the core never asserts misconduct.
- **structure**: empty drafts, empty sections, and drafts with at least one non-empty
  paragraph but no limitation marker (局限/不足/限制/未来研究/展望/limitation, case-insensitive).

The review is advisory text analysis over the current draft, evidence ledger and claim ledger;
it is not a statistical recomputation from raw data and does not replace peer review.

## Phase 1 - discovery reporting, campus calibration and AI observability (0.23.0)

Core 0.23.0 deepens aggregated literature discovery without changing any existing method shape
except by additive fields and new read/report methods.

- **Unified source reports**: `literature.search` adds the report fields `rateLimited` and
  `suggestion` and the top-level `contributions[]` / `totalUnique` described above.
  Error reports classify rate limits (HTTP 429, "rate limit", "too many requests", 限流) with a
  "retry later" suggestion; timeout/network failures get a connectivity suggestion; other errors
  get a generic suggestion. Provider failures never fail the whole search.
- **AI observability**: `ai.verify` for `literature.expand` / `literature.rank` adds
  `suggestions[]` and per-violation `suggestion`; `literature.rank` prepare egress adds
  `candidateCount` and `abstractChars`. Clients display which queries were used, whether model
  expansion/ranking was applied or fell back locally, how many candidates were sent (at most
  30) and any verify repair hints.
- **Campus calibration ledger**: `campus.calibration` returns the compiled-in
  `resources/campus/calibration.json` (`sciark-campus-calibration@1`): one entry for each of
  the 31 shared page-bridge adapters with `adapter`, `database`, `fixture` (fixture file name in
  `platforms/shared/campus-fixtures/`), `rowsSelector`, `entryMode` (`template` when the catalogue URL embeds `{q}`,
  otherwise `entry-only`) and `calibrated` (currently `false` for every adapter: fixtures are
  synthetic DOM regression tests, not real-site verification). Clients must not present these
  as verified against live campus sites.
- **Exportable discovery reports**: migration `004_discovery_reports` adds `discovery_reports`
  (`id, project_id, kind, query, payload, created_at` plus `(project_id, created_at)` index).
  `discover.report.save` validates `kind` in `search|campus|ai_rank`, `query` ≤1000 characters,
  `payload` an object serialized to ≤200000 bytes, and an optional `projectId` (if non-empty,
  it must be a known project; unknown ids are `not_found`). It returns
  `{ report: { id, projectId, kind, query, payload, createdAt } }`. `discover.reports.list`
  returns up to `limit` (default 20, 1..=100) newest-first reports filtered by `projectId`
  when supplied. Reports are local audit data; clients export the returned payload as JSON.

The review/testing reference for campus fixtures is `platforms/shared/CAMPUS-CALIBRATION.md`
and `node scripts/campus-fixtures.mjs`.


## MCP adapter (`sciark-mcp`)

`sciark-mcp` (crate `core/sciark-mcp`) is an optional Model Context Protocol server that lets AI
agents call this contract. It is a transport adapter over the same JSON core methods: it adds
**no** core RPCs, **no** storage and **no** schema changes, and dispatches every tool call through
`Core::dispatch` (the core remains the sole SQLite writer and validator).

- Transports: stdio (newline-delimited JSON-RPC 2.0, diagnostics on stderr only) and an optional
  local Streamable-HTTP-style `POST /mcp` endpoint (`--http 127.0.0.1:8765`, plus `GET /health`).
- Protocol: MCP `2025-06-18` (also negotiates `2025-03-26` and `2024-11-05`); tools, resources
  (`sciark://core/status`, `sciark://projects`, `sciark://guide`), empty prompts list, ping and
  notifications.
- Tool calls reuse existing methods only (`projects.*`, `papers.list/import`, `literature.search`,
  `search.query`, `document.get/apply`, `evidence.*`, `claims.*`, `review.run/decide`,
  `editor.diagnostics/createSuggestion/decide`, `ai.tasks.*`, `ai.verify`, `app.checkUpdate`,
  `discover.reports.*`, `analysis.*`, `index.status`, `longform.get/progress`, `trace.timeline`,
  `connector.registry`, `fulltext.capabilities`, `campus.calibration`). Core `ok:false` responses
  become MCP tool results with `isError: true` carrying `{ "ok": false, "error": { code, message,
  data? } }`; invalid tool arguments are reported as corrective `参数错误` tool results; unknown
  tools or methods are JSON-RPC `-32602`/`-32601`.
- `editor.createSuggestion` through MCP defaults `source` to `"ai"`, so the existing fidelity
  guard applies to agent-proposed paragraph edits.
- `--read-only` hides and refuses every write tool. The adapter performs no model calls, stores
  no keys, and exposes no `ai.usage.*`, `ai.budget.*`, `models.profiles.*`, `lan.*` or `vcs.*`
  methods. See `docs/MCP.md`.

## Phase 7.1 — Context usage estimate (`ai.context.estimate`)

`ai.context.estimate` provides a deterministic, offline token estimate for outbound AI prompts so
clients can display a transparent context usage chip without calling a model or silently truncating
user input.

- **Request** (all fields optional; defaults `outputBudget = 1024`, `modelContextWindow = 8192`):
  `{ systemPromptChars?, taskPromptChars?, evidenceChars?, historyChars?, queryChars?, outputBudget?, modelContextWindow?, messages?: [{ role, content }] }`.
- **Response**:
  `{ schema: "sciark-context@1", isEstimate: true, breakdown: { system, taskPrompt, evidence, history, query, outputBudget }, estimatedTokens, contextWindow, usagePercent, status: "ok" | "near_limit" | "over_limit", advice: string[] }`.
- **Heuristic**: CJK characters are weighted ~1.1 tokens/char, whitespace ~0.15, other ASCII/Unicode
  ~0.25; raw char-count buckets use `ceil(chars * 0.5)`. Output is explicitly marked `isEstimate: true`
  and must not be presented as an exact provider tokenizer count.
- **Validation**: rejects non-object params, unknown fields, `modelContextWindow == 0`, more than 64
  messages, or message content exceeding 50,000 characters with `invalid_params`.

## Phase 7.2–7.4 — Memory, clarify and local skills (`0.31.0`)

- **Migration `009_memory`**: adds `memory_entries` (unique L1 row per `(project_id, surface)`) and
  `memory_links`.
- **Memory RPCs**:
  - `memory.refresh { projectId }`: deterministically updates L1 (`LIVE`) mirror entries without
    calling a model (`changed: 0` when unchanged).
  - `memory.list { projectId, layer?, surface? }`: returns entries sorted by `pinned DESC, layer ASC`.
  - `memory.update { projectId, id?, layer?, surface?, title?, content?, pinned?, sourceRefs? }`:
    updates existing entries (L1 only allows `pinned`) or explicitly creates L2/L3 entries.
  - `memory.delete { projectId, id }`: deletes the entry and its edges.
  - `memory.graph { projectId }`: returns deterministic `{ schema: "sciark-memory-graph@1", nodes, edges }`.
  - `memory.export { projectId, format?: "json" | "markdown" }`: exports local memory without upload.
- **AI tasks**:
  - `copilot.clarify`: prepares bounded prompt returning `{"needClarification":bool,"questions"?}`
    (1–3 questions, optional 2–5 options each), verified by `ai.verify`.
  - `memory.summarize`: prepares L2 summary suggestion requiring real `sourceRefs` present in the
    input entity list, verified by `ai.verify`.
- **Skill RPCs** (pure Markdown, zero script execution):
  - `skills.list`, `skills.get { name }`, `skills.save { name, description, tags?, allowedTools?, body }`,
    `skills.delete { name }`, `skills.validate { markdown | fields }`.
  - 7 built-in read-only skills bundled from `resources/skills/`; user skills stored at
    `<dataDir>/skills/<name>/SKILL.md` with strict frontmatter allow-list (`name`, `description`,
    `tags`, `allowed-tools`).

## Phase 8 — Cross-model adversarial review & workflow checkpoints (`0.32.0`)

- **Model profile `role`**: optional non-secret `"executor"` (default) | `"reviewer"`; `local-cli`
  profiles cannot be assigned `"reviewer"`.
- **AI task `paper.adversarialReview`**: requires neutral JSON `{ summary, verdict: "pass"|"revise"|"major", findings[<=12] }`;
  `ai.verify` validates `sectionKey` existence, exact substring `quote`, and rejects accusatory
  terms (`造假`/`伪造`/`篡改`/`抄袭`/`学术不端`/`欺诈`).
- **Migration `010_workflow_runs`**: adds `checkpoint_workflow_runs` table (distinct from the legacy
  `run.start` `workflow_runs` trace table).
- **Workflow RPCs**: `workflow.templates`, `workflow.create`, `workflow.list`, `workflow.get`,
  `workflow.updateCheckpoint` (`confirm|revise|skip`, optional `selectedOption` & `profileId`),
  `workflow.rerunStep` (increments `attempt`, preserves artifact history), `workflow.cancel`, and
  `workflow.stepArtifact`. 5 built-in templates: `review-draft`, `evidence-table`, `figure-plan`,
  `response-letter`, `submission-pack`.

## Phase 9 — Plan calendar, trace replay & reproducible figure pack (`0.33.0`)

- **Migration `011_plan_items`**: adds `plan_items` table.
- **Plan RPCs**: `plan.list`, `plan.create`, `plan.update`, `plan.complete`, `plan.delete`,
  `plan.upcoming` (merges real pending claims/stale evidence/pending suggestions), and
  `plan.exportIcs` (local RFC 5545 VCALENDAR text).
- **Trace RPCs**: `trace.replay { projectId, draftId, revisionId? }` (read-only ordered revision
  snapshots) and `trace.export { projectId, format?: "json" | "markdown" }`.
- **Migration `012_figure_revisions`**: adds `figure_revisions` and `figure_pack_meta` tables.
- **Figure pack RPCs**: `figure.revision.add`, `figure.revision.list`, `figure.revision.resolve`,
  and `figure.exportPack` (returns deterministic JSON pack + SHA-256; scripts are stored only,
  never executed).

## Phase 10 — Screening, PRISMA, deliverables export & LaTeX lint (`0.34.0`)

- **Migration `013_screening`**: adds `screening_decisions` table keyed by `(project_id, paper_key, stage)`.
- **Screening RPCs**: `screening.set`, `screening.get`, `screening.list`, `screening.prisma`
  (deterministic counts + XML-escaped, script-free SVG flow diagram), and `screening.exportCsv`.
- **Deliverable RPCs**: `deliverable.list` (6 templates: `research-report`, `policy-brief`,
  `systematic-review`, `response-letter`, `evidence-table`, `submission-pack`), `deliverable.build`
  (structured preview + missing items + AI/data truthfulness disclosure checklist), and
  `deliverable.export` (writes inside `<workspaceDir>/exports/<kind>-<timestamp>/` with
  `manifest.json` SHA-256 hashes; never overwrites existing folders).
- **LaTeX lint RPC**: `latex.lint { source, bibKeys? }` runs 10 deterministic syntax/structure checks
  without invoking TeX or external commands.

## Phase 11 — Practice SRS & block-level note edit suggestions (`0.35.0`)

- **Migration `014_practice`**: adds `practice_cards`, `practice_attempts`, and `note_block_suggestions`.
- **Practice RPCs**: `practice.deck.generate` (deterministic, idempotent, cap 200), `practice.due`
  (flags `sourceStale` when source evidence is stale), `practice.attempt` (`again|hard|good|easy` or
  `1..4`, max interval 180 days), and `practice.stats`.
- **Block-level note RPCs**: `notes.suggestEdit` (records `originalHash` of the target paragraph) and
  `notes.applyBlockSuggestion` (marks suggestion `stale` and returns `conflict` if the block changed).

## Phase 12 — Agent Handoff & MCP V2 read-only extensions (`0.36.0`)

- Root `SKILL.md` defines the agent handoff contract, safety boundaries, and recommended tool flow.
- `sciark-mcp` adds 8 read-only V2 tools (`plan_list`, `plan_upcoming`, `trace_replay`,
  `deliverable_list`, `workflow_list`, `memory_list`, `screening_list`, `practice_stats`) and 4
  read-only resources (`sciark://deliverables`, `sciark://plan`, `sciark://timeline`,
  `sciark://memory`). All honor `--read-only` and dispatch solely through `sciark-core`.

## Phase 13 — Chat sessions, paper governance, redaction & print HTML (`0.37.0`)

- **Migration `015_chat_sessions`**: adds `chat_sessions`, `chat_messages`, and `redaction_rules`.
- **Session RPCs**: `chat.session.create / list / get / append / delete` (opt-in local storage).
- **Library governance**: `papers.update`, `papers.merge` (rebinds evidence cards and notes, merges tags),
  `materials.importBatch` (partial failures never block remaining entries).
- **Redaction & print**: `redaction.get / save` (cap 200 local terms), `drafts.exportPrintHtml`
  (script-free escaped HTML with `@media print`).
- **`ai.usage.summary` enrichment**: adds `daily[]`, `recent[]` (≤50), and `avgTokensPerCall`.

## Phase 14 — Multi-style references, batch apply, export & letters (`0.38.0`)

- **References**: `reference.styles` and `reference.render` (`numeric-brackets`, `author-date-apa`,
  `gb-t-7714`, `ieee`, `mla-9`) with explicit `missing[]` field reporting.
- **Cross-section editing**: `editor.suggestScope` (deterministic style/length hints) and
  `editor.batchApply` (all-or-nothing anchor hash validation; returns `conflict` if any item is stale).
- **Exports & letters**: `drafts.export` (`markdown`, `html`, `latex`, `docx` minimal OOXML XML) to
  `<workspaceDir>/exports/` with SHA-256; `letter.draft` (`cover`, `rebuttal`) skeleton requiring
  explicit author confirmation.
- **Figures**: `figure.library` and `figure.evaluate` (read-only provenance/evidence/revision checks).

## Phase 15 — Privacy audit, DB health/backup, project bundle & local shares (`0.39.0`)

- **Migration `016_shares`**: adds `local_shares` (stores SHA-256 token hashes only) and `share_audit_log`.
- **Privacy RPCs**: `privacy.scan` (email, CN phone, IPv4, `sk-`/`Bearer `, URL tokens, custom
  redaction words; never mutates source) and `privacy.audit` (never reads or prints secrets).
- **Database ops**: `db.health` (`integrity_check`, `foreign_key_check`, migrations, row counts),
  `db.backup` (`VACUUM INTO` inside `<dataDir>/backups/`), and `db.restore` (validates target and
  takes a pre-restore safety backup).
- **Project migration**: `project.export` (secret-free JSON bundle + SHA-256), `project.import`
  (creates a new project), and `project.relocate`.
- **Local-only shares**: `share.create`, `share.list`, `share.revoke`, `share.read` (enforces
  expiry, revocation, scope isolation, and logs every read).

## Phase 16 — V2 UI hub wiring & offline sandbox demo (`0.40.0`)

- **`sandbox.seedDemo { title? }`**: creates a self-contained offline project explicitly marked
  `isDemo: true` with 6 sample papers, 1 evidence card, 1 draft, 2 SRS practice cards, and 2 plan
  items so users can explore the six-station workflow without any network or model key.
- Windows `ResearchDeskPage` exposes four new focused sub-tabs wired directly to core RPCs:
  `desk:plan`, `discover:screening`, `write:publish`, and `review:deliverables`.

## Phase 17 — Pluggable PDF parsers, bbox anchors & loopback Web Clipper (`0.41.0`)

- **Migration `017_bbox_anchors`**: adds `passage_bboxes` (normalized `[x0,y0,x1,y1]` per
  `(project_id, passage_id)`) and `clipper_tokens` (SHA-256 token hashes only).
- **PDF RPCs**: `pdf.parsers` (`lopdf-builtin`, `docling-local`, `mineru-local`, `paddleocr-local`),
  `pdf.ingestStructured`, and `evidence.locateBbox`.
- **Clipper RPCs**: `clipper.pair` (loopback-only token) and `clipper.ingest` (metadata-only, zero
  Cookie access or paywall bypass). MV3 extension lives in `extensions/browser-clipper/`.

## Phase 18 — Verifiable extraction tables, citation graph & local rerank (`0.42.0`)

- **Migration `018_extraction_tables`**: adds `extraction_tables`, `extraction_cells`, and `citation_edges`.
- **Extraction RPCs**: `extract.table.create / list / get / setCell / verify / exportCsv`
  (cells marked `extracted` require non-empty `exactQuote` + `passageId`; `not_reported` is valid).
- **Citation & consensus RPCs**: `citations.graph.upsert / traverse / consensus` (1–3 hop local
  BFS traversal and project-scoped claim ratio meter).
- **Rerank RPCs**: `rerank.status` (honestly reports `pending-pin` for `bge-reranker-v2-m3`) and
  `rerank.score` (deterministic lexical fallback).

## Phase 19 — CSL 1.0, Zotero/NoteExpress migration, Typst, DOCX & Obsidian (`0.43.0`)

- **CSL 1.0 RPCs**: `csl.styles`, `csl.validate` (rejects `<script>`/`<!ENTITY>`/`<!DOCTYPE>`), and
  `csl.render` (6 built-in styles including `gb-t-7714-2015-numeric` and `gb-t-7714-2015-author-date`).
- **Migration RPCs**: `migrate.zotero` (read-only CSL-JSON import, idempotent) and `migrate.noteexpress`.
- **Export & mirror RPCs**: `drafts.exportTypst`, `drafts.exportDocx` (pure-Rust standard ZIP OOXML
  `.docx`), `obsidian.exportVault`, and `obsidian.diffImport` (never overwrites silently).

## Phase 20 — Zero-knowledge E2EE sync ledger & live data grounding (`0.44.0`)

- **Migrations `019_sync_ledger` & `020_data_bindings`**: adds `sync_oplog`, `sync_peers`,
  `sync_conflicts`, and `data_bindings`.
- **Sync RPCs**: `sync.exportDelta` (ciphertext only, `containsPlaintext: false`), `sync.applyDelta`
  (verifies SHA-256 and records conflicts instead of overwriting), `sync.conflicts`, and
  `sync.resolveConflict` (`keep_local|accept_remote|keep_both`).
- **Live data RPCs**: `data.bind`, `data.list`, `data.check` (flags upstream CSV/JSON/Marimo/Quarto
  changes as `stale` or `missing`), and `data.reconcile`.

## Phase 21 — AI Compliance Passport, MCP client registry & perf benchmark (`1.0.0` GA)

- **Migration `021_mcp_clients`**: adds `mcp_clients` (loopback HTTP / `stdio://` approved registry).
- **Compliance RPCs**: `compliance.templates` (6 publisher/funding templates: `nature`, `elsevier`,
  `ieee`, `acm`, `nsfc`, `cn-thesis`) and `compliance.passport` (deterministic SHA-256 hash,
  project evidence/AI stats, checklist, and Markdown disclosure statement; zero secrets).
- **MCP client RPCs**: `mcp.client.approve` (rejects non-loopback HTTP/HTTPS), `mcp.client.list`,
  and `mcp.client.revoke`.
- **Perf RPC**: `perf.benchmark` (local SQLite catalog + SHA-256 micro-benchmark against 250ms budget).
