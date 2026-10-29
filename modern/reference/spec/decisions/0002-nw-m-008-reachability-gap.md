# 0002: NW-M-008 Reachability Gap

- Date: 2026-10-05
- Status: accepted
- Decision: **mark `not_run`** (do not weaken theorem statement)

## Question

Can theorem `NW_M_008` as originally stated:
```lean
theorem NW_M_008
    (h : maxProjectiles ≥ maxShips * ((bulletMaxAge + fireInterval - 1) / fireInterval))
    (s : GameState) (j : JointInput) (s' : GameState) (es : List Event)
    (hwf : WellFormed s) (hs : step s j = some (s', es)) :
    ¬ (Event.fireRejected ⟨0, 0⟩ FireReject.noCapacity ∈ es)
```
be proved directly from the structural hypothesis `WellFormed s`?

## Answer

No. The theorem as stated is false for arbitrary `WellFormed` states without a reachability precondition.

### Root Cause Analysis

1. `WellFormed` is defined purely structurally in `lean/NetWars/Types.lean`:
   - `s.ships.length = maxShips`
   - `s.projectiles.length = maxProjectiles`
   - `∀ p ∈ s.projectiles, p.ttl ≤ bulletMaxAge`
   - `∀ sh ∈ s.ships, sh.heading < bamFullTurn`
2. `WellFormed` does not place any constraint on the number of live projectiles (`p.alive = true`) in the projectile store.
3. Consequently, there exist well-formed states where all `maxProjectiles` (64) slots are occupied and alive. If a ship requests to fire in such a state, `allocProj` finds no dead slot and emits `Event.fireRejected ⟨0, 0⟩ FireReject.noCapacity`.
4. In fact, this rejection behavior is an intentional safety feature of the microkernel and is explicitly tested by the unit test suite in `crates/netwars-kernel/tests/weapons.rs` (`firing_into_a_full_store_is_rejected_not_silently_dropped`).
5. For the static capacity inequality:
   $$\text{maxProjectiles} \ge \text{maxShips} \times \lceil\text{bulletMaxAge} / \text{fireInterval}\rceil$$
   to guarantee that `noCapacity` is never emitted, the state `s` must be *dynamically reachable* from `GameState.empty` through valid execution steps, where an inductive invariant bounds the number of live projectiles owned by each ship to at most $\lceil\text{bulletMaxAge} / \text{fireInterval}\rceil$.
6. Proving full multi-step dynamic reachability of the full game simulation requires formalizing trace semantics and global temporal invariants, which exceeds the scope of the model invariants in Task 8.

## Resolution

Per the strict assurance discipline in the task brief and plan:
> "If a proof proves intractable, do **not** weaken the theorem statement to make it pass. Record the obstacle in `spec/decisions/`, mark that claim `not_run` in `assurance/claims.yaml`, and move on. A weakened theorem that still carries its original name is the one outcome this project cannot tolerate."

We therefore:
1. Do not weaken `NW_M_008` to an ad-hoc or weakened lemma under the same name.
2. Leave claim `NW-M-008` marked as `not_run` in `assurance/claims.yaml`.
3. Note that the static capacity bound ($64 \ge 4 \times 15 = 60$) and runtime non-exhaustion continue to be validated empirically by unit tests and conformance suites in the Rust kernel (`capacity_inequality_holds_for_the_configured_profile`).
