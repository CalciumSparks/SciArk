# SciArk Native Core Contract v1

This contract is the boundary between the native clients and the shared core. The core is
deliberately transport-neutral: desktop clients call the Rust `cdylib` through a C ABI,
Android calls the same core through a thin JNI wrapper, and the Linux client links the
Rust crate directly.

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
| `core.version` | `{}` | `{ "version": "0.3.0", "contract": 1 }` |
| `app.bootstrap` | `{}` | `{ "projects": ProjectSummary[], "settings": Settings, "dataDir": string }` |
| `projects.list` | `{}` | `ProjectSummary[]` |
| `projects.open` | `{ "id": string }` | `ProjectSummary` |
| `projects.create` | `{ "title", "field", "question", "summary", "researchType", "stage" }` | `ProjectSummary` |
| `settings.get` | `{}` | `Settings` |

The phase-2 `papers.*` additions landed in M2 (`papers.import`) and M2.1 (`papers.list`);
`drafts.*`, `chat.*` and `jobs.*` remain future.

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

- The core owns the local SQLite database. The existing Electron schema is the reference;
  phase 1 reads the `projects` table and creates a minimal compatible schema if absent.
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
| `not_found` | The requested project does not exist. |
| `storage_error` | The SQLite database could not be opened, migrated, or queried. |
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
3. Platform data directory matching the Electron client (`%APPDATA%\SciArk`,
   `~/Library/Application Support/SciArk`, `$XDG_CONFIG_HOME/SciArk`).

Migrations are additive: `CREATE TABLE IF NOT EXISTS projects (...)` plus
`ALTER TABLE projects ADD COLUMN` for columns the Electron reference app added over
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
- **Linux / GTK 4**: Rust `gtk4-rs` client linking `sciark-core` as a crate.

## M2 additions (`core.version` 0.2.0, contract still 1)

The contract version stays `1`: the methods below are additive and existing payloads do
not change shape. `core.version` reported `{"version":"0.2.0","contract":1}` when M2
shipped; M2.1 bumps it to `{"version":"0.3.0","contract":1}` (see below).

### Launcher fallback: read-only `recent-projects.json`

A profile migrated by the Electron app keeps its project documents in per-project
folders and `recent-projects.json`; its SQLite `projects` table may be empty or the old
`userData/sciark.db` was renamed to `sciark.legacy-<ts>.db`. `projects.list` and
`app.bootstrap` therefore merge the database with the Electron index:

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

All ids known to the Electron client are listed so the UI can show them disabled with a
reason. Native M2 enables only the two free, keyless providers:

| id | enabled | notes |
| --- | --- | --- |
| `crossref` | yes | Crossref REST API |
| `openalex` | yes | OpenAlex API |
| `europepmc`, `arxiv`, `pubmed`, `doaj` | no | planned for a later phase |
| `semanticscholar`, `google-scholar`, `google-research` | no | require keys/scraping; not supported |
| `campus-cnki`, `campus-wanfang`, `campus-scholar` | no, `campus: true` | require an institutional network |

`reason` is a short English string on disabled entries.

### `literature.search`

Params: `{ "query": string, "sources"?: string[], "limit"?: number }`.

- `query` must contain at least 2 and at most 500 characters, else `invalid_params`.
- `sources` defaults to `["crossref","openalex"]`; only enabled providers are accepted,
  and an unknown or disabled id is `invalid_params`.
- `limit` defaults to 10 and must be an integer in `1..=50`, else `invalid_params`.
- Validation happens before any network I/O.
- Requests use a 15 s timeout and a descriptive `User-Agent`; no credentials, cookies,
  or API keys are sent or stored.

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
    { "source": "crossref", "status": "ok", "count": 8, "ms": 412 },
    { "source": "openalex", "status": "error", "count": 0, "ms": 15002, "message": "…" }
  ],
  "totalBeforeDedupe": 12,
  "duplicatesRemoved": 4
}
```

- `results` are normalized: markup removed, DOI lowercased and bare (no `https://doi.org/`
  prefix), abstracts rebuilt from OpenAlex's inverted index and capped at 8000 characters.
- De-duplication is by DOI first and then by a normalized title key; duplicates merge
  missing fields and keep the longer abstract.
- `reports[].status` is `"ok"`, `"empty"`, or `"error"`; `message` is only present for
  errors (sanitized, at most 300 characters).
- Provider failures do not fail the method: the response is still `ok: true` with the
  successful sources, so a partial result is usable offline-ish.
- `papers.import` accepts exactly these `results` records.

### `papers.import`

Params: `{ "projectId": string, "records": [SearchRecord...] }` (1..=500 records).

- The project must exist in the native database, else `not_found`.
- Each record's `title` must be non-empty; `year` is optional but must be `0..=3000`
  when present; `authors` must be an array of strings. Any violation is `invalid_params`.
- The core creates its own `papers` table additively when absent. If an Electron-shaped
  `papers` table already exists, missing native columns are added and both the native
  (`authors_json`, `created_at`) and Electron-compatible (`authors`, `added_at`,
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
      "addedAt": "2026-03-04T05:06:07.000Z"
    }
  ]
}
```

- `total` is the project-wide count, independent of `limit`/`offset`; it equals the
  number of rows the same request would return with a large enough limit.
- Every paper always carries all eleven keys. `year` and `doi` are nullable.
- `authors` comes from `authors_json` when present, else from the Electron `authors`
  JSON column; a malformed or non-array value yields `[]`. `tags` follows the same rule.
- `citationCount` is always an integer: `0` when the column is absent or `NULL`.
- `source` is `"manual"` when the column is absent or empty; `venue` and `abstract`
  default to `""`.
- `addedAt` is the stored timestamp string, preferring `added_at` and then `created_at`
  (native imports write ISO-8601 UTC with milliseconds); it is `""` only when neither
  column exists.
- Ordering is stable: `added_at DESC, id ASC`, with `id` as the tie-breaker. A native
  table without `added_at` uses `created_at`; when both columns are absent the time key
  is empty and ordering is `id ASC`.
- Electron-only columns (`pdf_url`, `notes`, `reading_status`, `starred`, `metadata`,
  `full_text`, `updated_at`, ...) are preserved untouched; this method does not expose
  them.

Reference payloads: `platforms/shared/native-bootstrap.sample.json` (M1) and
`platforms/shared/native-m2.sample.json` (M2 literature/import); M2.1 payloads are in
`platforms/shared/native-m2_1.sample.json`.
