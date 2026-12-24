#!/usr/bin/env bash
set -euo pipefail
modern_dir="$(cd "$(dirname "$0")/.." && pwd)"
cargo fmt --manifest-path "$modern_dir/Cargo.toml" -p netwars-modern -- --check
cargo test --locked --manifest-path "$modern_dir/Cargo.toml"
cargo check --locked --manifest-path "$modern_dir/reference/Cargo.toml" -p netwars-client --no-default-features --features spatial-only
runtime_tree="$(cargo tree --locked --manifest-path "$modern_dir/Cargo.toml" -e normal --prefix none)"
if grep -Eq '^netwars-(ir|recording|kernel) ' <<<"$runtime_tree"; then
    echo "modern runtime unexpectedly depends on a legacy planar crate" >&2
    exit 1
fi
cargo test --locked --manifest-path "$modern_dir/reference/Cargo.toml" -p netwars-client --lib visual_interpolation
cargo clippy --locked --manifest-path "$modern_dir/Cargo.toml" --all-targets -- -D warnings
