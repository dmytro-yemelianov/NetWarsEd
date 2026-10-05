# 0003: Kernel Extraction and NW-I-001 Refinement Result

- Date: 2026-10-05
- Status: accepted
- Decision: **Record P1 gate result; set `NW-I-001` to `unsupported`; adopt explicit `diff_tested` assurance level for kernel; no silent downgrade**

## Context

The NetWars project establishes a formal specification of the space combat microkernel in Lean 4 and an implementation in Rust. Task 10 evaluates the Phase 1 (P1) formal bridge gate defined in spec §11.2:
1. Charon processes `crates/netwars-kernel` and emits LLBC.
2. Aeneas generates Lean source from the LLBC.
3. The generated Lean typechecks in the Lean 4 / Mathlib workspace.
4. A simulation refinement theorem (`NW-I-001`) connects the extracted Rust step function to the Lean specification.

Spec §11.3 and base plan §11 specify the strict fallback discipline: if the formal refinement cannot be discharged after bounded effort, the blocking constructs must be recorded honestly, `NW-I-001` marked `unsupported` in `assurance/claims.yaml`, and the kernel's assurance level designated as `diff_tested` against the executable specification and conformance corpus.

## Extraction Outcome (Items 1–3: PASSED)

The pinned extraction pipeline (`./tools/extraction/extract.sh netwars-kernel`) was executed using Charon commit `c8f15d7d658c86a95658f71ad99cddd4be002e04` and Aeneas commit `557eff83ecef5083b98a52a94ca7fae63d6c1dab`:

1. **Charon compilation:** Output LLBC generated at `lean/GeneratedRust/netwars_kernel.llbc`.
2. **Aeneas code generation:** Successfully generated `lean/GeneratedRust/NetwarsKernel.lean` (2031 lines, 66 transparent functions, 18 globals, 9 trait declarations, 51 trait impls) in 7.82 seconds with recursion depth `-max-recdepth 8192`.
3. **Lean typechecking:** `cd lean && lake build` compiled cleanly (1720 jobs, 0 errors).

The bridge infrastructure successfully translated the entire microkernel (fixed-point math, BAM trigonometry tables, handle stores, input validation, motion, weapons, cooldowns, projectile lifecycle, and quadratic collision resolution) into typechecked Lean 4 definitions.

## Refinement Analysis for NW-I-001 (Item 4: Fallback)

In `lean/NetWars/Proofs/Refinement.lean`, the simulation relations between extracted Rust types and specification types were formalized:
- `RelatedVec2`: equality of fixed-point coordinates.
- `RelatedHandle`: equality of index and generation counters.
- `RelatedShipSlot` & `RelatedProjSlot`: slot-by-slot field equivalence.
- `RelatedStates`: equality of tick, RNG, and pointwise slot equivalence over array values (`r.ships.val` and `r.projectiles.val`).
- `RelatedInputs`: pointwise equivalence of ship inputs.

The target theorem `NW-I-001` relates `netwars_kernel.step.step` to `NetWars.step`:
```lean
theorem NW_I_001
    (r : netwars_kernel.types.GameState) (m : GameState)
    (ri : netwars_kernel.step.JointInput) (mi : JointInput)
    (hs : RelatedStates r m) (hi : RelatedInputs ri mi) (hwf : WellFormed m) :
    match netwars_kernel.step.step r ri with
    | .ok (core.result.Result.Ok _, r') =>
      match step m mi with
      | some (m', _) => RelatedStates r' m'
      | none => False
    | .ok (core.result.Result.Err _, r') =>
      match step m mi with
      | none => RelatedStates r' m
      | some _ => False
    | .fail _ => False
```

### Semantic Obstacles

Discharging `NW-I-001` in Lean 4 without axioms or `sorry` proved intractable within bounded effort due to three deep structural gaps between Aeneas's extraction model and the pure specification:

1. **Monadic `partial_fixpoint` Loops:**
   The kernel execution pipeline relies on 6 imperative `while` loops:
   - `validate_loop` (input bounds validation over ships)
   - `motion_phase_loop` (position and velocity integration)
   - `weapon_phase_loop` (fire trigger and cooldown processing)
   - `alloc_projectile_loop` (linear scan for dead projectile slots)
   - `projectile_phase_loop` (TTL decrements and motion)
   - `collision_phase_loop0` and nested `collision_phase_loop0_loop0` (projectile-ship distance check)

   Aeneas translates all while-loops into recursive `loop` constructs defined via `partial_fixpoint`. Because functions defined by `partial_fixpoint` do not reduce definitionally during symbolic evaluation, proofs cannot simply unfold the loops. Instead, each loop requires establishing relational loop invariants using Aeneas's weakest-precondition framework (`Aeneas.Std.WP.loop.spec`), exhibiting well-founded termination metrics, and discharging intermediate invariant maintenance goals.

2. **In-place Array Lenses vs. Functional Lists:**
   In Rust, entity stores are fixed-size in-place arrays (`[ShipSlot; 4]`, `[ProjSlot; 64]`). Aeneas translates array mutation into `Array.index_mut_usize`, which returns a backward lens function (`index_mut_back : α → Array α n`). In contrast, `NetWars.Step` specifies game phases as pure functional structural recursions over inductive `List` datatypes (`motionPhaseShips`, `weaponPhaseHelper`, `projectilePhaseHelper`, `collisionPhaseHelper`). Proving simulation requires establishing that 64 sequential applications of `index_mut_back` across multiple phases exactly coincide with functional list transformations, which is a major formalization project on its own.

3. **Result and Error Semantics:**
   In the Rust microkernel, `step` returns `Result<StepOutcome, StepError>`. In Aeneas, this is translated to `Result ((core.result.Result StepOutcome StepError) × GameState)`. On input rejection, the function successfully returns `Result.ok (core.result.Result.Err e, state)` rather than raising an Aeneas monadic failure (`Result.fail`, which represents panics/unreachable states). The model returns `Option (GameState × List Event)`. While the relation between the two is mathematically well-defined, unfolding the monadic bind chains through all 6 phases cannot be automated by `simp` or `rfl`.

## Fallback Resolution

Per spec §11.3 and the project assurance discipline:
- **No Weakening:** We refuse to weaken `NW-I-001` to an unrepresentative tautology or arithmetic identity.
- **Zero `sorry` Invariant:** `lean/NetWars/Proofs/Refinement.lean` contains definitions of the refinement relations (`RelatedStates`, `RelatedInputs`) and the loop unfolding lemma `loop_unfold`, with zero `sorry` in the codebase.
- **Evidence Ledger:** Claim `NW-I-001` is marked `unsupported` in `assurance/claims.yaml` with the blocking constructs explicitly named.
- **Assurance Level:** The kernel assurance level is set to `diff_tested`.
- **Differential Corpus Authority:** The 20-fixture canonical conformance suite established in Task 9 (including 10,000-step replay determinism, mid-replay save/load roundtripping, and proptest property testing with shrinking) serves as empirical evidence of conformance between the Rust kernel and the specification.
