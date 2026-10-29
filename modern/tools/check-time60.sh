#!/usr/bin/env bash
set -euo pipefail
modern_dir="$(cd "$(dirname "$0")/.." && pwd)"
"$modern_dir/tools/generate-time60.sh" --check
"$modern_dir/tools/generate-rotation60.sh" --check
cargo test --locked --manifest-path "$modern_dir/Cargo.toml" --test time60 -- --ignored
