#!/usr/bin/env bash
set -euo pipefail

# Static PKLITE decompression for the pinned NetWars v2.06 EXE. This does NOT
# execute DOS or produce a runtime memory dump/register observation.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
[[ $# -le 1 ]] || { echo "usage: $0 [output.bin]" >&2; exit 2; }
OUT_FILE="${1:-$REPO_ROOT/out/unpacked-v206.bin}"
REFERENCE_ZIP="${NETWARS_REFERENCE_ZIP:-$REPO_ROOT/NetWars_DOS_EN_v206.zip}"
REFERENCE_EXE="${NETWARS_REFERENCE_EXE:-$REPO_ROOT/references/netwars.exe}"
python3 - "$OUT_FILE" "$REFERENCE_EXE" "$REFERENCE_ZIP" <<'PY'
import os, pathlib, sys
dest = pathlib.Path(sys.argv[1])
for source in map(pathlib.Path, sys.argv[2:]):
    same = dest.resolve() == source.resolve()
    if dest.exists() and source.exists():
        same = same or os.path.samefile(dest, source)
    if same:
        raise SystemExit('Rejected: output must not overwrite a reference artifact')
PY
TMP_DIR="$(mktemp -d /tmp/netwars-unpack.XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT

if [[ -f "$REFERENCE_EXE" ]]; then
    cp "$REFERENCE_EXE" "$TMP_DIR/netwars.exe"
elif [[ -f "$REFERENCE_ZIP" ]]; then
    unzip -p "$REFERENCE_ZIP" netwars.exe > "$TMP_DIR/netwars.exe"
else
    echo "Reference not found. Set NETWARS_REFERENCE_EXE or NETWARS_REFERENCE_ZIP." >&2
    exit 1
fi

python3 - "$TMP_DIR/netwars.exe" <<'PY'
import hashlib, pathlib, sys
p = pathlib.Path(sys.argv[1])
expected = 'cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967'
if hashlib.sha256(p.read_bytes()).hexdigest() != expected:
    raise SystemExit('Rejected: reference EXE SHA-256 differs from pinned DOS v2.06')
PY

# The utility uses C++ raw strings. Build a private helper rather than reuse an
# unverified or stale executable. Offset 0 silently produced a corrupt image.
"${CXX:-clang++}" -x c++ -std=c++11 -O2 "$SCRIPT_DIR/depklite.c" -o "$TMP_DIR/depklite"
"$TMP_DIR/depklite" -o "$TMP_DIR/unpacked.bin" "$TMP_DIR/netwars.exe" 0x330

# Fail closed before replacing any existing result. These identities are for
# the exact packed EXE above, not a heuristic valid for other PKLITE builds.
python3 - "$TMP_DIR/unpacked.bin" "$OUT_FILE" <<'PY'
import hashlib, os, pathlib, sys, tempfile
source, dest = map(pathlib.Path, sys.argv[1:])
data = source.read_bytes()
expected = '79f5a7663f7804b507032c2ad26cd3cce6d40b407e66926b5bba4113aa89464b'
digest = hashlib.sha256(data).hexdigest()
if len(data) != 115306 or digest != expected:
    raise SystemExit('Rejected: decompressed module differs from validated v2.06 image')
dest.parent.mkdir(parents=True, exist_ok=True)
fd, tmp = tempfile.mkstemp(prefix='.netwars-unpack-', dir=dest.parent)
try:
    with os.fdopen(fd, 'wb') as f:
        f.write(data)
    os.replace(tmp, dest)
finally:
    if os.path.exists(tmp): os.unlink(tmp)
print(f'Statically decompressed module: {dest}\nBytes: {len(data)}\nSHA-256: {digest}')
print('Compression stream offset: 0x330. No DOS runtime/register observation is claimed.')
PY
