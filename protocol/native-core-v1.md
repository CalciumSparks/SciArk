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
| `core.version` | `{}` | `{ "version": "0.1.0", "contract": 1 }` |
| `app.bootstrap` | `{}` | `{ "projects": ProjectSummary[], "settings": Settings, "dataDir": string }` |
| `projects.list` | `{}` | `ProjectSummary[]` |
| `projects.open` | `{ "id": string }` | `ProjectSummary` |
| `projects.create` | `{ "title", "field", "question", "summary", "researchType", "stage" }` | `ProjectSummary` |
| `settings.get` | `{}` | `Settings` |

Phase 2 will add `papers.*`, `drafts.*`, `chat.*`, `jobs.*`.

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
