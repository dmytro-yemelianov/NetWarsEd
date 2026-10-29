#!/usr/bin/env bash
set -euo pipefail

# tools/assurance/check_no_manual_status.sh
# Verifies that assurance/claims.yaml was generated directly from build/proof evidence
# and was NOT manually modified.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

CLAIMS_FILE="$REPO_ROOT/assurance/claims.yaml"
GENERATOR="$REPO_ROOT/tools/assurance/generate_claims.py"

if [ ! -f "$CLAIMS_FILE" ]; then
    echo "Error: $CLAIMS_FILE does not exist" >&2
    exit 1
fi

TMP_GENERATED="$(mktemp /tmp/claims_generated.XXXXXX.yaml)"
cleanup() {
    rm -f "$TMP_GENERATED"
}
trap cleanup EXIT

python3 "$GENERATOR" > "$TMP_GENERATED"

if ! diff -u "$CLAIMS_FILE" "$TMP_GENERATED" > /tmp/claims_diff.txt 2>&1; then
    echo "================================================================================" >&2
    echo "FATAL: assurance/claims.yaml differs from generated evidence ledger!" >&2
    echo "Claim status must be derived from real build/test/proof results, never hand-edited." >&2
    echo "Diff:" >&2
    cat /tmp/claims_diff.txt >&2
    rm -f /tmp/claims_diff.txt
    
    # Identify the offending claim IDs
    OFFENDING_CLAIMS=$(python3 -c '
import sys

def parse_claims(path):
    claims = {}
    current_id = None
    with open(path) as f:
        for line in f:
            line = line.strip()
            if line.startswith("- id:"):
                current_id = line.split(":", 1)[1].strip()
            elif current_id and line.startswith("status:"):
                claims[current_id] = line.split(":", 1)[1].strip()
    return claims

c_actual = parse_claims("'"$CLAIMS_FILE"'")
c_gen = parse_claims("'"$TMP_GENERATED"'")

diff_ids = [cid for cid, s in c_actual.items() if c_gen.get(cid) != s]
if diff_ids:
    print(", ".join(diff_ids))
' 2>/dev/null || true)
    
    if [ -n "$OFFENDING_CLAIMS" ]; then
        echo "Hand-edited claim status detected for: $OFFENDING_CLAIMS" >&2
    fi
    echo "================================================================================" >&2
    exit 1
fi

rm -f /tmp/claims_diff.txt
echo "All claim statuses in assurance/claims.yaml match regenerated evidence ledger."
exit 0
