# SciArk core

Shared Rust core for the native SciArk clients (Windows/WinUI 3, Android/Kotlin,
Linux/GTK 4). It implements `protocol/native-core-v1.md`: one JSON dispatcher over a
local SQLite database, plus a C ABI for the desktop clients and a JNI wrapper for
Android.

```
core/
├── Cargo.toml            workspace
├── sciark-core/          the core (rlib + cdylib)
│   ├── src/              dispatch, store, models, paths, settings, C ABI
│   └── tests/            contract + C ABI integration tests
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

## Storage and environment

Resolution order for the database:

1. `SCIARK_DB_PATH` — explicit SQLite file.
2. `SCIARK_DATA_DIR` (or the Electron-compatible alias `SCIARK_USER_DATA`) —
   `sciark.db` inside that directory.
3. Platform data directory, matching the Electron client:
   - Windows: `%APPDATA%\SciArk`
   - macOS: `~/Library/Application Support/SciArk`
   - Linux: `$XDG_CONFIG_HOME/SciArk`, else `~/.config/SciArk`

`settings.json` is read from the data directory; only `ui.theme`, `locale` and
`onboarded` are used. Unknown themes fall back to `voyage`, unknown locales to
`zh-CN`. Secrets (`secrets.bin`, OS keychain) are never opened.

Schema policy (additive only):

- If the database has no `projects` table, the Electron-compatible table is created.
- If it exists, missing columns are added with the same defaults the Electron
  `SciArkDB.migrate()` uses (`ALTER TABLE ... ADD COLUMN`). Existing rows, indexes and
  other tables are never dropped, renamed or rewritten.
- A table without `id`/`title` is reported as `storage_error` instead of being rebuilt.
- `PRAGMA journal_mode` is never changed; a 5 s busy timeout tolerates a running
  Electron instance.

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

```powershell
pwsh core/scripts/smoke-abi.ps1
pwsh core/scripts/smoke-abi.ps1 -DllPath C:\build\sciark_core.dll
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
`core/sciark-jni/src/lib.rs` for the NDK linker notes.

### Linux (GTK 4)

Link `sciark-core` as a crate (`sciark-core = { path = "../../core/sciark-core" }`) and
call `sciark_core::Core::from_env().dispatch(&request)`. No FFI boundary is needed, but
the JSON envelope stays identical so payload handling is shared with the other clients.

## Verification

Last verified on 2026-11-21 on Windows against the Fedora 43 WSL cross build (Rust 1.96):

| command | outcome |
| --- | --- |
| `CARGO_TARGET_DIR=/home/blueice/.cache/sciark-core-target cargo test` | 34 passed, 0 failed (13 unit, 14 contract, 7 C ABI) |
| `cargo build --release --target x86_64-pc-windows-gnu` | `sciark_core.dll` (4,224,852 B), `sciark-cli.exe` (4,297,277 B), `libsciark_core.dll.a` under `target/x86_64-pc-windows-gnu/release/` |
| `pwsh core/scripts/smoke-abi.ps1` | all ABI checks pass (status 0 round-trip; malformed request → status 1) |
| WinUI `NativeCore` probe | `Ready 0.1.0 / contract 1`; `core.version` and `app.bootstrap` round-trip against a temp database |

`x86_64-w64-mingw32-objdump -p sciark_core.dll` lists exactly the three exported
functions and only system-import DLLs (`kernel32`, `msvcrt`, `ntdll`, `WS2_32`,
`USERENV`, `bcryptprimitives`), so no MSVC redistributable is required.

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
