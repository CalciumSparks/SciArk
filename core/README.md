# sciark-core 0.30.1

共享 Rust 内核：JSON 分发、SQLite 唯一写入者、C ABI / JNI。Supported clients: Windows Tauri 2 Desktop (`platforms/desktop/`) and Android KMP/Compose (`platforms/android/`). The Linux/GTK client was removed in 0.22.0 and the legacy C#/WinUI 3 client (`platforms/windows/`) was removed in Stage 3.

## Build / test from Fedora WSL

```sh
cd /mnt/c/Users/wenyu/Documents/Dev/SciArk
bash scripts/run-core-checks-fedora.sh
```

The script keeps Cargo artifacts in Fedora's home directory by default. For the desktop Tauri 2 client (which statically links `sciark-core` as an `rlib`), see `platforms/desktop/` and `docs/DEV-SETUP.md`. The C ABI `cdylib` (`sciark_core.dll`) remains available for v1 contract compatibility if needed:

```sh
CARGO_TARGET_DIR="$HOME/.cache/sciark-target" cargo build --release -p sciark-core --target x86_64-pc-windows-gnu
```

## Modules

- `dispatch.rs` — JSON method table and envelope.
- `workspace.rs` — 0.22 migrations/backup, CAS documents + revisions, `projects.update`.
- `evidence.rs` — passages, vectors, BM25/RRF search, evidence cards, claim links.
- `model_profiles.rs` — non-secret model profile registry + endpoint URL policy.
- `drafts.rs`, `versions.rs`, `editor.rs`, `longform.rs`, `analysis.rs`, `literature.rs`, `papers.rs`, `fulltext.rs`, `annotations.rs`, `citations.rs`, `latex.rs`, `vcs.rs`, `lan.rs`, `update.rs` — v1 domains (some retired from product UI but kept as compatibility surfaces).
- `tests/workspace_v2.rs`, `tests/evidence_v2.rs`, `tests/m12_consistency.rs`, `tests/m12_rule_fixes.rs` — 0.22 regression suites.

The canonical wire contract is [`../protocol/native-core-v1.md`](../protocol/native-core-v1.md) (including the 0.22 section). Core never calls models or stores API keys. Migrations are additive and a pre-migration backup is written to `<dataDir>/backups/`.
