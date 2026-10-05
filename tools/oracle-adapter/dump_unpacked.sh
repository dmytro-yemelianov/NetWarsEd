#!/usr/bin/env bash
set -euo pipefail

# tools/oracle-adapter/dump_unpacked.sh
# Unpacks the reference NetWars DOS executable (cca1f579...) into a raw decompressed memory image.
# Usage: ./tools/oracle-adapter/dump_unpacked.sh [output-file]

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

OUT_FILE="${1:-$REPO_ROOT/out/unpacked.bin}"
mkdir -p "$(dirname "$OUT_FILE")"

# 1. Verify reference binary digest against references/manifest.yaml
MANIFEST="$REPO_ROOT/references/manifest.yaml"
if [ ! -f "$MANIFEST" ]; then
    echo "Error: references/manifest.yaml not found at $MANIFEST" >&2
    exit 1
fi

EXPECTED_DIGEST="cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967"
REFERENCE_ZIP="$REPO_ROOT/NetWars_DOS_EN_v206.zip"

TMP_DIR="$(mktemp -d /tmp/netwars-dump-run.XXXXXX)"
cleanup() {
    rm -rf "$TMP_DIR"
}
trap cleanup EXIT

if [ -f "$REFERENCE_ZIP" ]; then
    unzip -q "$REFERENCE_ZIP" netwars.exe -d "$TMP_DIR"
elif [ -f "$REPO_ROOT/references/netwars.exe" ]; then
    cp "$REPO_ROOT/references/netwars.exe" "$TMP_DIR/netwars.exe"
else
    echo "Error: NetWars executable or archive not found." >&2
    exit 1
fi

EXE_PATH="$TMP_DIR/netwars.exe"
if [ ! -f "$EXE_PATH" ]; then
    echo "Error: netwars.exe not found in archive" >&2
    exit 1
fi

ACTUAL_DIGEST="$(sha256sum "$EXE_PATH" | awk '{print $1}')"
if [ "$ACTUAL_DIGEST" != "$EXPECTED_DIGEST" ]; then
    echo "FATAL: Executable digest mismatch!" >&2
    echo "  Expected: $EXPECTED_DIGEST" >&2
    echo "  Actual:   $ACTUAL_DIGEST" >&2
    exit 1
fi

# 2. Build decompressor if missing
DEPKLITE="$SCRIPT_DIR/depklite"
if [ ! -x "$DEPKLITE" ] || [ "$SCRIPT_DIR/depklite.c" -nt "$DEPKLITE" ]; then
    clang -O2 -Wall -Wextra "$SCRIPT_DIR/depklite.c" -o "$DEPKLITE"
fi

# 3. Decompress the executable image
"$DEPKLITE" -o "$OUT_FILE" "$EXE_PATH" > /dev/null

if [ ! -s "$OUT_FILE" ]; then
    echo "Error: Decompressed image is empty or was not created: $OUT_FILE" >&2
    exit 1
fi

DUMP_DIGEST="$(sha256sum "$OUT_FILE" | awk '{print $1}')"
DUMP_SIZE="$(wc -c < "$OUT_FILE" | tr -d ' ')"

echo "Unpacked image generated successfully:"
echo "  File:              $OUT_FILE"
echo "  Size:              $DUMP_SIZE bytes"
echo "  SHA-256:           $DUMP_DIGEST"
echo "  Break Address:     0A00:0000"
echo "  Segment Registers: CS=0A00, DS=0A00, ES=0A00, SS=0000"
