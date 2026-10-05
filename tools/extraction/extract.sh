#!/usr/bin/env bash
set -euo pipefail
CRATE="${1:?usage: extract.sh <crate-name>}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
CHARON="${CHARON_BIN:-$HOME/src/charon/bin/charon}"
AENEAS="${AENEAS_BIN:-$HOME/src/aeneas/bin/aeneas}"

# Aeneas derives the Lean module name from the .llbc file name: a hyphenated
# name yields an un-importable `Netwars-probe`, an underscored one `NetwarsProbe`.
LLBC="$ROOT/lean/GeneratedRust/${CRATE//-/_}.llbc"

cd "$ROOT/crates/$CRATE"
# --preset=aeneas is mandatory: Aeneas rejects an LLBC produced without it.
"$CHARON" cargo --preset=aeneas --dest-file "$LLBC"

mkdir -p "$ROOT/lean/GeneratedRust"
# -max-recdepth: a 1024-element global array does not elaborate under the
# default maxRecDepth of 2048 ("maximum recursion depth has been reached").
"$AENEAS" -backend lean \
  -max-recdepth 8192 \
  -dest "$ROOT/lean/GeneratedRust" \
  "$LLBC"

echo "extraction OK: lean/GeneratedRust/"
