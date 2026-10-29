# Mechanics Specification and Rule Corpus Taxonomy

This document governs the representation, classification, and validation of simulation mechanics across NetWars profiles.

## Rule Record Structure

Every rule in `spec/rules/` must satisfy the schema pinned in `spec/rules/schema.yaml` with twelve mandatory fields:

1. `rule_id`: Globally unique identifier (`NW-R-XXXX`).
2. `profile_id`: Target profile (e.g. `modern`, `netwarsgl-reference`, `classic-dos`).
3. `revision`: Monotonic revision integer (starting at 1).
4. `statement`: Unambiguous description of the mechanic.
5. `source_locator`: Evidence locator or design rationale.
6. `confidence`: Classification level (`observed`, `inferred`, `proposed`, `disputed`).
7. `input_domain`: Preconditions on inputs and state for which this rule applies.
8. `observation_contract`: Observable events or state transitions produced.
9. `lean_definition`: Lean specification identifier or theorem.
10. `rust_entry_point`: Rust implementation entry point.
11. `fixtures`: Fixture scenarios in `tests/fixtures/` exercising this mechanic.
12. `claims`: Associated claims in `assurance/claims.yaml`.

---

## Confidence Vocabulary

Mechanics are classified by epistemic confidence:

### 1. `observed`
- **Definition**: Measured and proven byte-for-byte against the reference DOS executable using the pinned DOSBox-X oracle stand (`tools/oracle-adapter/`).
- **What it does NOT mean**: It does *not* mean "we read the disassembly and think this is how it works."
- **Requirement**: `source_locator` must resolve to a valid, committed evidence manifest in `evidence/manifests/*.yaml`.

### 2. `inferred`
- **Definition**: Reconstructed from secondary sources (e.g. NetWarsGL C++ source code) or static disassembly without live execution evidence.
- **What it does NOT mean**: It does *not* mean the original 1993 DOS binary behaved identically.
- **Requirement**: `source_locator` must cite the secondary archive by cryptographic hash (e.g. SHA-256 of `netwarsgl-src.zip`) and exact source line/symbol.

### 3. `proposed`
- **Definition**: Modern engine design decisions authored for stability, fairness, or formal verification feasibility.
- **What it does NOT mean**: It does *not* describe the historical Novell game.
- **Requirement**: May *never* be assigned to a legacy profile (`classic-dos` or `advanced-dos`). Our own choices cannot be filed as historical measurements.

### 4. `disputed`
- **Definition**: Disagreements between sources (e.g. NetWarsGL differs from DOSBox-X oracle observations).

---

## Rule Promotion Discipline

Promotion between confidence levels follows strict rules:

- **Proposed -> Inferred**: Cannot happen directly; modern decisions remain `proposed`.
- **Inferred -> Observed**: Requires executing an oracle scenario reproducing the mechanic, passing the double-run determinism gate, and recording an evidence manifest in `evidence/manifests/*.yaml`.
- **Promotion to `observed` can NEVER be done by editing a field in YAML.** Any rule claiming `observed` without an accompanying verified manifest is rejected by `tools/assurance/validate_rules.py`.
