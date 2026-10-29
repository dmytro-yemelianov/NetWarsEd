#!/usr/bin/env bash
set -euo pipefail

# tools/static-analysis/import.sh
# Imports the identity-checked, derived DOS MZ analysis image. Raw dumps are
# rejected: a flat import loses the real-mode segment/relocation context.
# Usage: ./tools/static-analysis/import.sh <derived-analysis.exe> [output.yaml]

GHIDRA="${GHIDRA_HOME:-/opt/homebrew/Cellar/ghidra/12.1.3/libexec}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DUMP="${1:?usage: import.sh <derived-analysis.exe> [output.yaml]}"
OUT_YAML="${2:-$ROOT/out/function-map-v206-rea.yaml}"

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

python3 - "$DUMP" "$OUT_YAML" <<'PY'
import hashlib, os, pathlib, sys
source, dest = map(pathlib.Path, sys.argv[1:])
data = source.read_bytes()
if data[:2] != b'MZ' or hashlib.sha256(data).hexdigest() != 'eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4':
    raise SystemExit('Rejected: use build_classic_analysis_image.py to prepare the validated derived v2.06 DOS MZ image; raw/old dumps are unsupported')
if source.resolve() == dest.resolve() or (dest.exists() and os.path.samefile(source, dest)):
    raise SystemExit('Rejected: output must not overwrite input')
PY
mkdir -p "$(dirname "$OUT_YAML")"

# Execute Ghidra headless analysis using native Java postscript
"$GHIDRA/support/analyzeHeadless" "$PROJ" netwars \
  -import "$DUMP" \
  -loader MzLoader -processor "x86:LE:16:Real Mode" \
  -postScript "$ROOT/tools/static-analysis/postscript.java" "$OUT_YAML" \
  -scriptPath "$ROOT/tools/static-analysis" \
  -deleteProject

echo "Static analysis complete. Function map generated at $OUT_YAML"
