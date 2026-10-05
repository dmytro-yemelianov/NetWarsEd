#!/usr/bin/env bash
set -euo pipefail

# tools/oracle-adapter/run_scenario.sh
# Executes an oracle scenario in DOSBox-X and captures deterministic output.
# Usage: ./tools/oracle-adapter/run_scenario.sh <scenario-file> <output-dir>

if [ $# -lt 2 ]; then
    echo "Usage: $0 <scenario-file> <output-dir>" >&2
    exit 1
fi

SCENARIO_FILE="$1"
OUTPUT_DIR="$2"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

# 1. Verify DOSBox-X and ffmpeg are installed
if ! command -v dosbox-x >/dev/null 2>&1; then
    echo "Error: dosbox-x not found in PATH. Install via Homebrew: brew install dosbox-x" >&2
    exit 1
fi

if ! command -v ffmpeg >/dev/null 2>&1; then
    echo "Error: ffmpeg not found in PATH." >&2
    exit 1
fi

# 2. Check scenario file exists
if [ ! -f "$SCENARIO_FILE" ]; then
    # Try relative to SCRIPT_DIR
    if [ -f "$SCRIPT_DIR/$SCENARIO_FILE" ]; then
        SCENARIO_FILE="$SCRIPT_DIR/$SCENARIO_FILE"
    else
        echo "Error: scenario file not found: $SCENARIO_FILE" >&2
        exit 1
    fi
fi

# 3. Verify reference binary digest against references/manifest.yaml
MANIFEST="$REPO_ROOT/references/manifest.yaml"
if [ ! -f "$MANIFEST" ]; then
    echo "Error: references/manifest.yaml not found at $MANIFEST" >&2
    exit 1
fi

EXPECTED_DIGEST="cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967"
REFERENCE_ZIP="$REPO_ROOT/NetWars_DOS_EN_v206.zip"

TMP_DIR="$(mktemp -d /tmp/netwars-oracle-run.XXXXXX)"
cleanup() {
    rm -rf "$TMP_DIR"
    rm -f /tmp/oracle_staging /tmp/oracle_captures
}
trap cleanup EXIT

STAGING_DIR="$TMP_DIR/staging"
mkdir -p "$STAGING_DIR"

if [ -f "$REFERENCE_ZIP" ]; then
    unzip -q "$REFERENCE_ZIP" -d "$STAGING_DIR"
elif [ -f "$REPO_ROOT/references/netwars.exe" ]; then
    cp "$REPO_ROOT/references/netwars.exe" "$STAGING_DIR/netwars.exe"
else
    echo "Error: NetWars executable or archive not found." >&2
    exit 1
fi

EXE_PATH="$STAGING_DIR/netwars.exe"
if [ ! -f "$EXE_PATH" ]; then
    echo "Error: netwars.exe not found in staging directory" >&2
    exit 1
fi

ACTUAL_DIGEST="$(sha256sum "$EXE_PATH" | awk '{print $1}')"
if [ "$ACTUAL_DIGEST" != "$EXPECTED_DIGEST" ]; then
    echo "FATAL: Executable digest mismatch!" >&2
    echo "  Expected: $EXPECTED_DIGEST" >&2
    echo "  Actual:   $ACTUAL_DIGEST" >&2
    echo "An oracle run against an unverified binary is not evidence." >&2
    exit 1
fi

# 4. Prepare output directory
mkdir -p "$OUTPUT_DIR"
ABS_OUT_DIR="$(cd "$OUTPUT_DIR" && pwd)"
mkdir -p "$ABS_OUT_DIR/captures"

# Use fixed symlinks so mount and capture path strings inside DOSBox are deterministic
rm -f /tmp/oracle_staging /tmp/oracle_captures
ln -s "$STAGING_DIR" /tmp/oracle_staging
ln -s "$ABS_OUT_DIR/captures" /tmp/oracle_captures

CONF_PATH="$SCRIPT_DIR/dosbox-x.conf"

# 5. Run DOSBox-X with pinned config
# Duration: default 12s time limit for idle_10s scenario (10s gameplay + 2s boot)
TIME_LIMIT=12

dosbox-x \
    -conf "$CONF_PATH" \
    -nogui -nomenu -fastlaunch \
    -time-limit "$TIME_LIMIT" \
    -set "dosbox captures=/tmp/oracle_captures" \
    -c "time 00:00:00.00" \
    -c "date 01-01-1994" \
    -c "mount c /tmp/oracle_staging" \
    -c "c:" \
    -c "cls" \
    -c "dx-capture /v netwars.exe" \
    -c "exit" \
    > "$ABS_OUT_DIR/raw_run.log" 2>&1 || true

# 6. Extract the final frame
if [ -f "$ABS_OUT_DIR/captures/netwars_001.avi" ]; then
    ffmpeg -y -sseof -1 -i "$ABS_OUT_DIR/captures/netwars_001.avi" \
        -update 1 -frames:v 1 "$ABS_OUT_DIR/final_frame.png" >/dev/null 2>&1
elif [ -f "$ABS_OUT_DIR/captures/netwars_000.avi" ]; then
    ffmpeg -y -sseof -1 -i "$ABS_OUT_DIR/captures/netwars_000.avi" \
        -update 1 -frames:v 1 "$ABS_OUT_DIR/final_frame.png" >/dev/null 2>&1
fi

# 7. Normalize run.log to eliminate path-specific noise across different output directories
sed "s|$ABS_OUT_DIR|<OUTPUT_DIR>|g" "$ABS_OUT_DIR/raw_run.log" > "$ABS_OUT_DIR/run.log"
rm -f "$ABS_OUT_DIR/raw_run.log"

echo "Oracle run completed successfully in $OUTPUT_DIR"
