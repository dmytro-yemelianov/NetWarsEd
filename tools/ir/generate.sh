#!/usr/bin/env bash
set -euo pipefail
MODE="${1:-generate}"
case "$MODE" in
  generate|--check) ;;
  *) echo "usage: $0 [--check]" >&2; exit 2 ;;
esac
[[ $# -le 1 ]] || { echo "usage: $0 [--check]" >&2; exit 2; }
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT/lean"
lake build netwars_ir
cd "$ROOT"
GENERATED="$(mktemp -d "$ROOT/crates/netwars-ir/.generate.XXXXXX")"
trap 'rm -rf "$GENERATED"' EXIT
lean/.lake/build/bin/netwars_ir emit > "$GENERATED/lib.rs"
lean/.lake/build/bin/netwars_ir emit-combat > "$GENERATED/combat.rs"
lean/.lake/build/bin/netwars_ir emit-profile > "$GENERATED/modern-ir.yaml"
python3 tools/ir/spatial_table.py --check
python3 tools/ir/star_table.py --check
lean/.lake/build/bin/netwars_ir emit-spatial > "$GENERATED/spatial.rs"
rustfmt --edition 2021 "$GENERATED/lib.rs" "$GENERATED/combat.rs" "$GENERATED/spatial.rs"
if [[ "$MODE" == --check ]]; then
  diff -u crates/netwars-ir/src/lib.rs "$GENERATED/lib.rs"
  diff -u crates/netwars-ir/src/combat.rs "$GENERATED/combat.rs"
  diff -u profiles/modern-ir.yaml "$GENERATED/modern-ir.yaml"
  diff -u crates/netwars-spatial/src/lib.rs "$GENERATED/spatial.rs"
else
  # Never truncate the committed source before generation and formatting succeed.
  mv "$GENERATED/lib.rs" crates/netwars-ir/src/lib.rs
  mv "$GENERATED/combat.rs" crates/netwars-ir/src/combat.rs
  mv "$GENERATED/modern-ir.yaml" profiles/modern-ir.yaml
  mv "$GENERATED/spatial.rs" crates/netwars-spatial/src/lib.rs
fi
