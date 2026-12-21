#!/usr/bin/env bash
set -Eeuo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "${script_dir}/.." && pwd)"
core_dir="${repo_root}/core"

if ! command -v cargo >/dev/null 2>&1; then
  printf 'Rust Cargo was not found in this Fedora shell. Install or activate the Rust toolchain first.\n' >&2
  exit 127
fi

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${HOME}/.cache/sciark-target}"
mkdir -p -- "${CARGO_TARGET_DIR}"

printf 'Repository: %s\n' "${repo_root}"
printf 'Cargo target directory: %s\n\n' "${CARGO_TARGET_DIR}"

cd -- "${core_dir}"

printf '== cargo fmt ==\n'
cargo fmt --all -- --check

printf '\n== cargo test ==\n'
cargo test --workspace --offline

printf '\n== cargo clippy ==\n'
cargo clippy --workspace --offline --all-targets -- -D warnings

printf '\nAll Rust core checks passed.\n'
