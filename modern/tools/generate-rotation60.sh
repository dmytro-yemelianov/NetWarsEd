#!/usr/bin/env bash
set -euo pipefail
modern_dir="$(cd "$(dirname "$0")/.." && pwd)"
mode="${1:-generate}"
if [[ "$mode" != "generate" && "$mode" != "--check" ]]; then
  echo "usage: $0 [--check]" >&2
  exit 2
fi
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT
mkdir -p "$tmp_dir/NetWarsIR"
cd "$modern_dir/reference/lean"
lean -o "$tmp_dir/NetWarsIR/SpatialTable.olean" NetWarsIR/SpatialTable.lean
LEAN_PATH="$tmp_dir" lean -o "$tmp_dir/NetWarsIR/Spatial.olean" NetWarsIR/Spatial.lean
LEAN_PATH="$tmp_dir" lean -o "$tmp_dir/NetWarsIR/Missile.olean" NetWarsIR/Missile.lean
cd "$modern_dir/lean"
LEAN_PATH="$tmp_dir" lean --run Rotation60.lean > "$tmp_dir/rotation60.rs"
rustfmt --edition 2021 "$tmp_dir/rotation60.rs"
if [[ "$mode" == "--check" ]]; then
  diff -u "$modern_dir/src/generated/rotation60.rs" "$tmp_dir/rotation60.rs"
else
  cp "$tmp_dir/rotation60.rs" "$modern_dir/src/generated/rotation60.rs"
fi
