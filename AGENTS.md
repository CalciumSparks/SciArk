# Repository Guidelines

## Project Structure & Module Organization

- `core/` is the Rust workspace: `sciark-core` owns JSON dispatch, SQLite data, and the C ABI; `sciark-cli` is the RPC harness; `sciark-jni` bridges Android. Tests are in `core/sciark-core/tests/`.
- `protocol/native-core-v1.md` is the canonical wire contract. Active clients live in `platforms/desktop/` (sole Windows client: Tauri 2 + React/TS + `sciark-campus-core` + `sciark-desktop-runtime`) and `platforms/android/` (KMP + Compose Multiplatform `:shared` + Android `:app`); shared campus assets are in `platforms/shared/`. `platforms/windows/SciArk.WinUI/` was **removed in Stage 2**; only headless `SciArk.NativeCore` and `SciArk.NativeCore.Probe` remain temporarily for Stage 3 removal (opt-in `run_legacy_probe=true` only). The Linux/GTK client and its packaging were removed in 0.22.0.
- `resources/campus/` holds compiled-in campus data; `docs/` covers architecture and parity; `scripts/` contains packaging tools. `deliverables/` and `.research/` are ignored; do not commit generated artifacts.

## Build, Test, and Development Commands

Run core checks from `core/`:

```powershell
cargo test --offline
cargo fmt --all -- --check
cargo clippy --offline --all-targets -- -D warnings
cargo run -p sciark-cli -- core.version
```

- **Desktop (Tauri 2, sole Windows client):** from `platforms/desktop/`, run `npm ci && npm run build`, `node --check scripts/campus-poc-server.mjs`, and (in WSL Fedora) `cargo fmt --all -- --check`, `cargo clippy --locked -p sciark-campus-core -p sciark-desktop-runtime --all-targets -- -D warnings`, `cargo test --locked -p sciark-campus-core -p sciark-desktop-runtime`. Use `cargo-xwin` (`x86_64-pc-windows-msvc`) to cross-compile `src-tauri`.
- **Legacy headless Probe (DEPRECATED, Stage 3 removal):** `SciArk.WinUI/` is deleted; `SciArk.NativeCore.Probe` runs only on manual `run_legacy_probe=true`.
- **Android (KMP + CMP):** from `platforms/android/`, run `.\gradlew.bat --no-daemon :shared:jvmTest :shared:testDebugUnitTest :app:testDebugUnitTest :app:assembleRelease`.
- **Core tests from Windows:** when the host has no Rust toolchain, run them in the Fedora WSL distro: `wsl -d FedoraLinux-45 -- bash -lc 'cd /mnt/c/Users/wenyu/Documents/Dev/SciArk/core && CARGO_TARGET_DIR=/home/blueice/sciark-target cargo test --workspace'`.

## Coding Style & Naming Conventions

`.editorconfig` requires UTF-8, LF, a final newline, two-space indentation, and no trailing whitespace. Use `cargo fmt` and clippy. Name Rust functions/modules `snake_case`, types PascalCase, Kotlin functions/properties lowerCamelCase, and files after their primary type. JSON keys are camelCase; map wire fields explicitly (`JsonPropertyName`, `SerialName`). Clients must use the JSON core contract and never open or write `sciark.db` directly.

## Testing Guidelines

- Core integration tests use offline fixtures and temporary databases; use descriptive `snake_case` names.
- Android JUnit 4 tests live in `app/src/test/` with `*Test.kt` names and run via `testDebugUnitTest`; no emulator is needed.
- Add coverage for new RPCs, validation paths, and errors. No coverage threshold is configured. Use stubs or fixtures instead of live services, and never test against user data.

## Commit & Pull Request Guidelines

Use Conventional Commits: `feat(native-lg1): ...`, `fix(native-m2.3): ...`, `docs(an1): ...`, and `chore: ...`. Keep subjects imperative and scoped to the platform or milestone.

PRs should summarize the change, link the issue or milestone, list affected clients, include verification commands and results, and add UI screenshots when applicable. Call out protocol, version, or migration changes. Never commit secrets, signing files, binaries, or deliverables.

## Architectural Constraints

The Rust core is the sole SQLite writer, and migrations are additive. New model calls, process execution and key storage belong in platform clients; legacy v1 literature/vcs/lan/update methods stay isolated as compatibility adapters. Preserve the v1 contract and access-control boundaries; do not bypass paywalls, CAPTCHAs, or DRM. Windows and Android share the core; there is no Linux client.
