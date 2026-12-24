#!/usr/bin/env bash
set -euo pipefail

# Stub-based regression checks. No emulator or reference executable is run.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RUNNER="$SCRIPT_DIR/../run_scenario.sh"
TMP_DIR="$(mktemp -d /tmp/netwars-oracle-test.XXXXXX)"
cleanup() { rm -rf "$TMP_DIR"; }
trap cleanup EXIT

BIN_DIR="$TMP_DIR/bin"
mkdir -p "$BIN_DIR"
MARKER="$TMP_DIR/dosbox-invoked"

cat > "$BIN_DIR/dosbox-x" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
: "${DOSBOX_STUB_MARKER:?}"
touch "$DOSBOX_STUB_MARKER"
exit "${DOSBOX_STUB_STATUS:-0}"
EOF
cat > "$BIN_DIR/ffmpeg" <<'EOF'
#!/usr/bin/env bash
exit 99
EOF
cat > "$BIN_DIR/sha256sum" <<'EOF'
#!/usr/bin/env bash
echo "cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967  $1"
EOF
chmod +x "$BIN_DIR/dosbox-x" "$BIN_DIR/ffmpeg" "$BIN_DIR/sha256sum"

INPUT_SCENARIO="$TMP_DIR/requires-input.yaml"
cat > "$INPUT_SCENARIO" <<'EOF'
schema_version: 1
scenario_id: requires_input
scenario_kind: gameplay
duration_seconds: 12
binary: netwars.exe
inputs:
  - type: key_down
capture:
  type: video_and_final_frame
  sample_frame: final
EOF

if DOSBOX_STUB_MARKER="$MARKER" PATH="$BIN_DIR:$PATH" "$RUNNER" "$INPUT_SCENARIO" "$TMP_DIR/input-out" >"$TMP_DIR/input.log" 2>&1; then
    echo "FAIL: input-requiring scenario unexpectedly succeeded" >&2
    exit 1
fi
if [ -e "$MARKER" ]; then
    echo "FAIL: input-requiring scenario reached DOSBox-X" >&2
    exit 1
fi

STARTUP_SCENARIO="$TMP_DIR/startup.yaml"
cat > "$STARTUP_SCENARIO" <<'EOF'
schema_version: 1
scenario_id: startup_capture_test
scenario_kind: startup_capture
duration_seconds: 12
binary: netwars.exe
inputs: []
capture:
  type: video_and_final_frame
  sample_frame: final
EOF
FAKE_EXE="$TMP_DIR/netwars.exe"
: > "$FAKE_EXE"

if DOSBOX_STUB_MARKER="$MARKER" NETWARS_ORACLE_REFERENCE_EXE="$FAKE_EXE" PATH="$BIN_DIR:$PATH" "$RUNNER" "$STARTUP_SCENARIO" "$TMP_DIR/no-capture-out" >"$TMP_DIR/no-capture.log" 2>&1; then
    echo "FAIL: run without AVI unexpectedly succeeded" >&2
    exit 1
fi
if [ ! -e "$MARKER" ]; then
    echo "FAIL: startup-capture test did not reach DOSBox-X stub" >&2
    exit 1
fi
if grep -q 'completed successfully' "$TMP_DIR/no-capture.log"; then
    echo "FAIL: no-capture failure printed success" >&2
    exit 1
fi

rm -f "$MARKER"
STALE_OUT="$TMP_DIR/stale-output"
mkdir -p "$STALE_OUT/captures"
printf 'stale avi' > "$STALE_OUT/captures/netwars_001.avi"
printf 'stale png' > "$STALE_OUT/final_frame.png"
STALE_AVI_HASH="$(shasum -a 256 "$STALE_OUT/captures/netwars_001.avi" | awk '{print $1}')"
STALE_PNG_HASH="$(shasum -a 256 "$STALE_OUT/final_frame.png" | awk '{print $1}')"

if DOSBOX_STUB_MARKER="$MARKER" PATH="$BIN_DIR:$PATH" "$RUNNER" "$STARTUP_SCENARIO" "$STALE_OUT" >"$TMP_DIR/stale.log" 2>&1; then
    echo "FAIL: stale output destination unexpectedly succeeded" >&2
    exit 1
fi
if [ -e "$MARKER" ]; then
    echo "FAIL: stale output destination reached DOSBox-X" >&2
    exit 1
fi
if ! grep -q 'output directory already exists' "$TMP_DIR/stale.log"; then
    echo "FAIL: stale output destination did not fail for stale-capture reuse" >&2
    exit 1
fi
if [ "$STALE_AVI_HASH" != "$(shasum -a 256 "$STALE_OUT/captures/netwars_001.avi" | awk '{print $1}')" ] || \
   [ "$STALE_PNG_HASH" != "$(shasum -a 256 "$STALE_OUT/final_frame.png" | awk '{print $1}')" ]; then
    echo "FAIL: stale output files were modified" >&2
    exit 1
fi

echo "PASS: input scenario rejected before DOSBox-X; missing AVI and stale output fail closed without success"
