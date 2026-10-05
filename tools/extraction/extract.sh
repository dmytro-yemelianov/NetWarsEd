#!/usr/bin/env bash
set -euo pipefail
CRATE="${1:?usage: extract.sh <crate-name>}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LOCK="$ROOT/assurance/toolchains.lock.json"

# The project builds its own pinned Charon and Aeneas under this directory.
# Other Charon/Aeneas builds on a machine (e.g. ~/src/charon, ~/src/aeneas) are
# NOT the pinned ones and must never be picked up by default.
TOOLCHAIN_DIR="$HOME/src/netwars-toolchain"
CHARON="${CHARON_BIN:-$TOOLCHAIN_DIR/charon/bin/charon}"
AENEAS="${AENEAS_BIN:-$TOOLCHAIN_DIR/aeneas/bin/aeneas}"

die() { echo "extract.sh: ERROR: $*" >&2; exit 1; }

realpath_of() { python3 -c 'import os,sys; print(os.path.realpath(sys.argv[1]))' "$1"; }

# Expected commit for a tool, read from the lock file (never hardcoded here).
lock_commit() {
  local c
  c="$(python3 - "$LOCK" "$1" <<'PY'
import json, sys
path, tool = sys.argv[1], sys.argv[2]
try:
    print(json.load(open(path))[tool]["commit"])
except Exception as e:
    sys.exit("cannot read %s.commit from %s: %s" % (tool, path, e))
PY
)" || die "cannot read the expected $1 commit from $LOCK"
  [[ "$c" =~ ^[0-9a-f]{40}$ ]] || die "$LOCK: $1.commit is not a full 40-hex commit: '$c'"
  printf '%s' "$c"
}

# Refuse to run unless binary $2 (tool $1) is the build of commit $3, the one
# recorded in the lock file. Applies identically to the default location and to
# a CHARON_BIN / AENEAS_BIN override: an override is not an escape hatch.
# Two independent checks: the git checkout the binary sits in must be at the
# expected commit, and the binary must report that same commit about itself.
# Sets VERIFIED_BIN to the absolute, symlink-resolved path that was checked; the
# caller must execute exactly that path, not the spelling it was given.
# What this does not prove is listed in spec/decisions/0001-bridge-feasibility.md.
verify_tool() {
  local name="$1" bin="$2" expected="$3" real tree top found out reported
  real="$(realpath_of "$bin")"
  tree="$(dirname "$(dirname "$real")")"
  top="$(git -C "$tree" rev-parse --show-toplevel 2>/dev/null)" ||
    die "$name binary $bin ($real) is not inside a git checkout, so its commit cannot be verified (expected <checkout>/bin/$name at commit $expected)"
  [[ "$(realpath_of "$top")" == "$(realpath_of "$tree")" ]] ||
    die "$name binary $bin ($real) is not at <checkout>/bin/$name: its git root is $top, not $tree"
  found="$(git -C "$tree" rev-parse HEAD)"
  [[ "$found" == "$expected" ]] ||
    die "$name commit mismatch: expected $expected (from $LOCK) but $bin comes from a checkout at $found ($tree)"
  git -C "$tree" diff --quiet HEAD -- ||
    die "$name checkout $tree is at the expected commit $expected but has modified tracked files; the binary may not correspond to that commit"
  # `charon version` prints "<crate version> (<full commit>)";
  # `aeneas -version` prints "aeneas <short commit>".
  case "$name" in
    charon) out="$("$real" version 2>&1 | head -n 1 || true)"
            reported="$(printf '%s\n' "$out" | sed -n 's/.*(\([0-9a-f]\{40\}\)).*/\1/p')" ;;
    aeneas) out="$("$real" -version 2>&1 | head -n 1 || true)"
            reported="$(printf '%s\n' "$out" | awk '$1 == "aeneas" { print $2; exit }')" ;;
    *) die "internal error: unknown tool '$name'" ;;
  esac
  [[ -n "$reported" ]] || die "$name: $bin does not report the commit it was built from (it printed: '$out'), so it cannot be verified"
  [[ ${#reported} -ge 7 ]] || die "$name reports a commit too short to verify: '$reported'"
  case "$expected" in
    "$reported"*) ;;
    *) die "$name commit mismatch: expected $expected (from $LOCK) but $bin reports commit '$reported'" ;;
  esac
  echo "toolchain OK: $name $expected ($real)"
  VERIFIED_BIN="$real"
}

EXPECTED_CHARON="$(lock_commit charon)"
EXPECTED_AENEAS="$(lock_commit aeneas)"

[[ -f "$CHARON" && -x "$CHARON" ]] || die "charon binary not found or not executable: $CHARON (build it under $TOOLCHAIN_DIR/charon, see spec/decisions/0001-bridge-feasibility.md)"
[[ -f "$AENEAS" && -x "$AENEAS" ]] || die "aeneas binary not found or not executable: $AENEAS (build it under $TOOLCHAIN_DIR/aeneas, see spec/decisions/0001-bridge-feasibility.md)"

# From here on only the absolute, resolved paths that were verified are used.
# The caller's spelling (possibly relative to its own cwd) is discarded, so the
# file that was checked is the file that runs even after the `cd` below.
verify_tool charon "$CHARON" "$EXPECTED_CHARON"; CHARON="$VERIFIED_BIN"
verify_tool aeneas "$AENEAS" "$EXPECTED_AENEAS"; AENEAS="$VERIFIED_BIN"

GEN="$ROOT/lean/GeneratedRust"
CRATE_US="${CRATE//-/_}"
# Aeneas derives the Lean module name from the .llbc file name: a hyphenated
# name yields an un-importable `Netwars-probe`, an underscored one `NetwarsProbe`.
LLBC="$GEN/$CRATE_US.llbc"

# Remove every generated artefact of this crate: its LLBC, and each .lean file
# whose second line is the crate marker Aeneas writes ("-- [<crate>]"), which is
# also present in the partial file it writes after an error. Matching on that
# marker avoids depending on Aeneas's file-naming rule and leaves other crates'
# output alone.
clean_generated() {
  local f
  rm -f "$LLBC"
  for f in "$GEN"/*.lean; do
    [[ -e "$f" ]] || continue
    if [[ "$(sed -n 2p "$f")" == "-- [$CRATE_US]" ]]; then rm -f "$f"; fi
  done
}

# A stale file from an earlier (possibly unpinned) run must never survive into a
# later `lake build`. Clear before running, and clear again on any failure so a
# partial file from a failed Aeneas run cannot be mistaken for output.
clean_generated
trap 'rc=$?; if [[ $rc -ne 0 ]]; then echo "extract.sh: extraction of $CRATE failed (exit $rc); removing its generated output" >&2; clean_generated; fi' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

cd "$ROOT/crates/$CRATE"
# --preset=aeneas is mandatory: Aeneas rejects an LLBC produced without it.
"$CHARON" cargo --preset=aeneas --dest-file "$LLBC"

mkdir -p "$GEN"
# -max-recdepth: a 1024-element global array does not elaborate under the
# default maxRecDepth of 2048 ("maximum recursion depth has been reached").
"$AENEAS" -backend lean \
  -max-recdepth 8192 \
  -dest "$GEN" \
  "$LLBC"

# Everything was cleared above, so a matching file here was written by this run.
fresh=0
for f in "$GEN"/*.lean; do
  [[ -e "$f" ]] || continue
  if [[ "$(sed -n 2p "$f")" == "-- [$CRATE_US]" ]]; then fresh=1; fi
done
[[ "$fresh" -eq 1 ]] || die "Aeneas exited 0 but wrote no Lean file for $CRATE_US in $GEN"

echo "extraction OK: lean/GeneratedRust/"
