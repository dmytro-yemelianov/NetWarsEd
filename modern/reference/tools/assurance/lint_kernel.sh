#!/usr/bin/env bash
set -euo pipefail

# tools/assurance/lint_kernel.sh
# Enforces the kernel architectural boundaries:
# 1. `#![no_std]` is active
# 2. No floating-point types (`f32`, `f64`)
# 3. No panic constructs (`panic!`, `unwrap()`, `expect()`, `todo!`, `unimplemented!`)
# 4. No std or heap allocation (`std::`, `extern crate alloc`)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
KERNEL_SRC="$REPO_ROOT/crates/netwars-kernel/src"

if [ ! -d "$KERNEL_SRC" ]; then
    echo "Error: $KERNEL_SRC not found" >&2
    exit 1
fi

ERRORS=0

# 1. Check #![no_std]
if ! grep -q "#\!\[no_std\]" "$KERNEL_SRC/lib.rs"; then
    echo "LINT ERROR: crates/netwars-kernel/src/lib.rs is missing #![no_std]" >&2
    ERRORS=$((ERRORS + 1))
fi

# 2. Check forbidden tokens in kernel source
FORBIDDEN_PATTERN="(\bf32\b|\bf64\b|panic!|unwrap\(|expect\(|todo!|unimplemented!|std::|extern crate std|extern crate alloc)"

if grep -rnE "$FORBIDDEN_PATTERN" "$KERNEL_SRC/" > /tmp/kernel_lint_violations.txt 2>&1; then
    echo "LINT ERROR: Forbidden constructs found in crates/netwars-kernel/src/:" >&2
    cat /tmp/kernel_lint_violations.txt >&2
    rm -f /tmp/kernel_lint_violations.txt
    ERRORS=$((ERRORS + 1))
fi
rm -f /tmp/kernel_lint_violations.txt

if [ "$ERRORS" -gt 0 ]; then
    echo "Kernel lint failed with $ERRORS error(s)." >&2
    exit 1
fi

echo "Kernel forbidden-construct lint passed."
exit 0
