# SciArk Native Platform Migration

## Decision

SciArk is moving off legacy desktop. The shipped clients become:

| Platform | UI stack | Core access |
| --- | --- | --- |
| Windows | WinUI 3 + Windows App SDK (C# / .NET 9) | `sciark_core.dll` via C ABI |
| Android | Kotlin + Jetpack Compose + Gradle Kotlin DSL | JNI wrapper over the same Rust core |
| Linux | GTK 4 (`gtk4-rs`) | links the Rust core crate directly |

The existing legacy desktop app remains in the repository only as a behavioral reference and
feature oracle until the native clients reach parity. It is no longer the target for new
feature work.

## Repository layout

```text
core/                    Rust workspace: sciark-core, C ABI, JNI
protocol/                versioned native-core contract
platforms/windows/       SciArk.WinUI (C#)
platforms/android/       SciArkAndroid (Kotlin)
platforms/linux/         sciark-gtk (Rust)
platforms/shared/        generated bindings and test fixtures
docs/native/ decisions, parity matrix, release notes
legacy/                  (later) frozen legacy desktop source, not built by default
```

## Migration gates

1. **M0 — contract + core**: JSON contract, Rust core with `app.bootstrap`,
   `projects.list/open/create`, C ABI and JNI; host tests.
2. **M1 — native launchers**: three native apps can list/open/create a project and enter
   a workspace shell. This is the first shippable vertical slice.
3. **M2 — literature**: search, import, reader metadata, RIS; source matrix parity.
4. **M3 — writing**: LaTeX typeset, draft persistence, longform, Flowing assistant.
5. **M4 — AI/jobs/LAN**: Pi kernels, usage, compute jobs, collaboration.
6. **M5 — release**: signing, installers (MSIX/EXE, APK/AAB, Flatpak/deb), no legacy desktop
   runtime.

No platform is declared migrated before M2–M4 evidence exists. M1 only proves the native
shell and shared core contract.

## Non-negotiable constraints

- No credentials, cookies, tokens, or test-account data in source, fixtures, logs, or
  screenshots.
- The core is the only writer of the database. Clients use the contract.
- Platform UI code must not fork business logic; shared models/commands stay in `core/`.
- Existing local databases must remain readable; migrations are additive and tested.
- Each platform must build from a clean checkout in CI before release.
