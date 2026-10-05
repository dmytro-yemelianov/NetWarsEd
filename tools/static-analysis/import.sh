#!/usr/bin/env bash
set -euo pipefail

# tools/static-analysis/import.sh
# Imports unpacked x86-16 real mode binary into Ghidra headless and runs postscript to extract function map.
# Usage: ./tools/static-analysis/import.sh <unpacked.bin>

GHIDRA="${GHIDRA_HOME:-/opt/homebrew/Cellar/ghidra/12.1.3/libexec}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DUMP="${1:?usage: import.sh <unpacked.bin>}"

# Ghidra project path cannot contain hidden path components (such as .superset)
PROJ="/tmp/netwars-ghidra-proj-$$"
mkdir -p "$PROJ"
cleanup() {
    rm -rf "$PROJ"
}
trap cleanup EXIT

if [ ! -f "$DUMP" ]; then
    echo "Error: Unpacked dump not found: $DUMP" >&2
    exit 1
fi

OUT_YAML="$ROOT/spec/static/function-map.yaml"
mkdir -p "$(dirname "$OUT_YAML")"

# Execute Ghidra headless analysis using native Java postscript
"$GHIDRA/support/analyzeHeadless" "$PROJ" netwars \
  -import "$DUMP" \
  -processor "x86:LE:16:Real Mode" \
  -postScript "$ROOT/tools/static-analysis/postscript.java" "$OUT_YAML" \
  -scriptPath "$ROOT/tools/static-analysis" \
  -deleteProject

echo "Static analysis complete. Function map generated at $OUT_YAML"
