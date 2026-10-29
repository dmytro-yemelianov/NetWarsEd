#!/usr/bin/env bash
set -euo pipefail
modern_dir="$(cd "$(dirname "$0")/.." && pwd)"
mode="${1:-generate}"
if [[ "$mode" != "generate" && "$mode" != "--check" ]]; then
  echo "usage: $0 [--check]" >&2
  exit 2
fi
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
cd "$modern_dir/lean"
lean --run Time60.lean verify
lean --run Time60.lean emit > "$tmp"
rustfmt --edition 2021 "$tmp"
if [[ "$mode" == "--check" ]]; then
  diff -u "$modern_dir/src/generated/time60.rs" "$tmp"
else
  mkdir -p "$modern_dir/src/generated"
  cp "$tmp" "$modern_dir/src/generated/time60.rs"
fi
