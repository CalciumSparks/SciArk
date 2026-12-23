# sciark-core 0.25.0

共享 Rust 内核：JSON 分发、SQLite 唯一写入者、C ABI / JNI。Supported clients: Windows WinUI 3 and Android Compose. The Linux/GTK client was removed in 0.22.0.

## Build / test from Fedora WSL

```sh
cd /mnt/c/Users/wenyu/Documents/Dev/SciArk
bash scripts/run-core-checks-fedora.sh
```

The script keeps Cargo artifacts in Fedora's home directory by default. To cross-compile the Windows DLL, run this from `core/` after the checks pass:

```sh
CARGO_TARGET_DIR="$HOME/.cache/sciark-target" cargo build --release -p sciark-core --target x86_64-pc-windows-gnu
```

Output DLL: `$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release/sciark_core.dll`; copy it to `platforms/windows/SciArk.WinUI/sciark_core.dll`.

## Modules

- `dispatch.rs` — JSON method table and envelope.
- `workspace.rs` — 0.22 migrations/backup, CAS documents + revisions, `projects.update`.
- `evidence.rs` — passages, vectors, BM25/RRF search, evidence cards, claim links.
- `model_profiles.rs` — non-secret model profile registry + endpoint URL policy.
- `drafts.rs`, `versions.rs`, `editor.rs`, `longform.rs`, `analysis.rs`, `literature.rs`, `papers.rs`, `fulltext.rs`, `annotations.rs`, `citations.rs`, `latex.rs`, `vcs.rs`, `lan.rs`, `update.rs` — v1 domains (some retired from product UI but kept as compatibility surfaces).
- `tests/workspace_v2.rs`, `tests/evidence_v2.rs`, `tests/m12_consistency.rs`, `tests/m12_rule_fixes.rs` — 0.22 regression suites.

The canonical wire contract is [`../protocol/native-core-v1.md`](../protocol/native-core-v1.md) (including the 0.22 section). Core never calls models or stores API keys. Migrations are additive and a pre-migration backup is written to `<dataDir>/backups/`.
