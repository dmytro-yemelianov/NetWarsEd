#!/usr/bin/env bash
set -euo pipefail

# tools/oracle-adapter/run_scenario.sh
# Executes an explicitly input-free startup capture in DOSBox-X.
# Gameplay/input scenarios are rejected: this adapter does not replay input.
# Usage: ./tools/oracle-adapter/run_scenario.sh <scenario-file> <output-dir>

if [ $# -lt 2 ]; then
    echo "Usage: $0 <scenario-file> <output-dir>" >&2
    exit 1
fi

SCENARIO_FILE="$1"
OUTPUT_DIR="$2"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

# 1. Check and validate the scenario file before any emulator is launched.
if [ ! -f "$SCENARIO_FILE" ]; then
    # Try relative to SCRIPT_DIR
    if [ -f "$SCRIPT_DIR/$SCENARIO_FILE" ]; then
        SCENARIO_FILE="$SCRIPT_DIR/$SCENARIO_FILE"
    else
        echo "Error: scenario file not found: $SCENARIO_FILE" >&2
        exit 1
    fi
fi

# This intentionally accepts only the small startup-capture schema below.  Do
# not add an input-looking field without implementing a deterministic replay
# path and recording it in the evidence manifest.
if ! awk '
    /^[[:space:]]*($|#)/ { next }
    /^schema_version: 1[[:space:]]*$/ { schema++; next }
    /^scenario_id: [A-Za-z0-9_.-]+[[:space:]]*$/ { id++; next }
    /^scenario_kind: startup_capture[[:space:]]*$/ { kind++; next }
    /^duration_seconds: [1-9][0-9]*[[:space:]]*$/ { duration++; next }
    /^binary: netwars\.exe[[:space:]]*$/ { binary++; next }
    /^inputs: \[\][[:space:]]*$/ { inputs++; next }
    /^capture:[[:space:]]*$/ { capture++; next }
    /^  type: video_and_final_frame[[:space:]]*$/ { capture_type++; next }
    /^  sample_frame: final[[:space:]]*$/ { sample++; next }
    { exit 1 }
    END {
        if (schema != 1 || id != 1 || kind != 1 || duration != 1 || binary != 1 || inputs != 1 || capture != 1 || capture_type != 1 || sample != 1) exit 1
    }
' "$SCENARIO_FILE"; then
    echo "Error: unsupported scenario. This adapter supports only schema_version: 1 startup_capture scenarios with inputs: []. No gameplay input is replayed." >&2
    exit 1
fi

TIME_LIMIT="$(awk -F ': ' '/^duration_seconds: / { print $2 }' "$SCENARIO_FILE")"

# 2. Verify DOSBox-X and ffmpeg are installed.
if ! command -v dosbox-x >/dev/null 2>&1; then
    echo "Error: dosbox-x not found in PATH. Install via Homebrew: brew install dosbox-x" >&2
    exit 1
fi

if ! command -v ffmpeg >/dev/null 2>&1; then
    echo "Error: ffmpeg not found in PATH." >&2
    exit 1
fi

# 3. Require a fresh output destination before staging or launching anything.
# Reusing a directory could allow a stale AVI or PNG from a prior run to be
# mistaken for this run's capture.
if [ -e "$OUTPUT_DIR" ] || [ -L "$OUTPUT_DIR" ]; then
    echo "Error: output directory already exists; choose a fresh destination to prevent stale-capture reuse: $OUTPUT_DIR" >&2
    exit 1
fi

# 4. Verify reference binary digest against references/manifest.yaml
MANIFEST="$REPO_ROOT/references/manifest.yaml"
if [ ! -f "$MANIFEST" ]; then
    echo "Error: references/manifest.yaml not found at $MANIFEST" >&2
    exit 1
fi

EXPECTED_DIGEST="cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967"
REFERENCE_ZIP="$REPO_ROOT/NetWars_DOS_EN_v206.zip"
REFERENCE_EXE="${NETWARS_ORACLE_REFERENCE_EXE:-$REPO_ROOT/references/netwars.exe}"

TMP_DIR="$(mktemp -d /tmp/netwars-oracle-run.XXXXXX)"
cleanup() {
    rm -rf "$TMP_DIR"
}
trap cleanup EXIT

STAGING_DIR="$TMP_DIR/staging"
mkdir -p "$STAGING_DIR"

if [ -f "$REFERENCE_ZIP" ]; then
    unzip -q "$REFERENCE_ZIP" -d "$STAGING_DIR"
elif [ -f "$REFERENCE_EXE" ]; then
    cp "$REFERENCE_EXE" "$STAGING_DIR/netwars.exe"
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

# 5. Prepare the fresh output directory.
mkdir -p "$OUTPUT_DIR"
ABS_OUT_DIR="$(cd "$OUTPUT_DIR" && pwd)"
CAPTURE_DIR="$ABS_OUT_DIR/captures"
mkdir -p "$CAPTURE_DIR"

CONF_PATH="$SCRIPT_DIR/dosbox-x.conf"

# 6. Run DOSBox-X with pinned config. The scenario has already been validated
# as input-free, so this is a startup capture, not a behavioral oracle run.

if ! dosbox-x \
    -conf "$CONF_PATH" \
    -nogui -nomenu -fastlaunch \
    -time-limit "$TIME_LIMIT" \
    -set "dosbox captures=$CAPTURE_DIR" \
    -c "time 00:00:00.00" \
    -c "date 01-01-1994" \
    -c "mount c $STAGING_DIR" \
    -c "c:" \
    -c "cls" \
    -c "dx-capture /v netwars.exe" \
    -c "exit" \
    > "$ABS_OUT_DIR/raw_run.log" 2>&1; then
    echo "Error: DOSBox-X failed; no startup capture was produced." >&2
    exit 1
fi

# 6. Extract the final frame
if [ -f "$CAPTURE_DIR/netwars_001.avi" ]; then
    CAPTURE_PATH="$CAPTURE_DIR/netwars_001.avi"
elif [ -f "$CAPTURE_DIR/netwars_000.avi" ]; then
    CAPTURE_PATH="$CAPTURE_DIR/netwars_000.avi"
else
    echo "Error: DOSBox-X exited without an AVI capture; refusing success." >&2
    exit 1
fi

if ! ffmpeg -y -sseof -1 -i "$CAPTURE_PATH" \
    -update 1 -frames:v 1 "$ABS_OUT_DIR/final_frame.png" >/dev/null 2>&1; then
    echo "Error: final-frame extraction failed; refusing success." >&2
    exit 1
fi

if [ ! -s "$ABS_OUT_DIR/final_frame.png" ]; then
    echo "Error: final-frame extraction produced no frame; refusing success." >&2
    exit 1
fi

# 7. Normalize run.log to eliminate per-run temporary and output paths.
sed -e "s|$TMP_DIR|<RUN_TMP_DIR>|g" -e "s|$ABS_OUT_DIR|<OUTPUT_DIR>|g" \
    "$ABS_OUT_DIR/raw_run.log" > "$ABS_OUT_DIR/run.log"
rm -f "$ABS_OUT_DIR/raw_run.log"

echo "Startup capture completed successfully in $OUTPUT_DIR (no gameplay input was applied)."
