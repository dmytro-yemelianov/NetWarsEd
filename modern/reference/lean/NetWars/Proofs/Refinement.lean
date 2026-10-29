import NetWars.Step
import GeneratedRust.NetwarsKernel

namespace NetWars

open netwars_kernel
open Aeneas Aeneas.Std Result ControlFlow Error

/-- Pointwise relation between two lists of equal length. -/
def All2 (R : α → β → Prop) : List α → List β → Prop
  | [], [] => True
  | a :: restA, b :: restB => R a b ∧ All2 R restA restB
  | _, _ => False

/-- Relates an extracted Rust fixed-point vector to a model vector. -/
def RelatedVec2 (rv : netwars_kernel.types.Vec2) (mv : Vec2) : Prop :=
  rv.x.val = mv.x ∧ rv.y.val = mv.y

/-- Relates an extracted Rust generation handle to a model handle. -/
def RelatedHandle (rh : netwars_kernel.types.Handle) (mh : Handle) : Prop :=
  rh.index.val = mh.index ∧ rh.generation.val = mh.generation

/-- Relates an extracted Rust ship slot to a model ship slot. -/
def RelatedShipSlot (rs : netwars_kernel.types.ShipSlot) (ms : ShipSlot) : Prop :=
  rs.alive = ms.alive ∧
  rs.generation.val = ms.generation ∧
  RelatedVec2 rs.pos ms.pos ∧
  RelatedVec2 rs.vel ms.vel ∧
  rs.heading.val = ms.heading ∧
  rs.cooldown.val = ms.cooldown ∧
  rs.hp.val = ms.hp ∧
  rs.score.val = ms.score

/-- Relates an extracted Rust projectile slot to a model projectile slot. -/
def RelatedProjSlot (rp : netwars_kernel.types.ProjSlot) (mp : ProjSlot) : Prop :=
  rp.alive = mp.alive ∧
  rp.generation.val = mp.generation ∧
  RelatedVec2 rp.pos mp.pos ∧
  RelatedVec2 rp.vel mp.vel ∧
  rp.ttl.val = mp.ttl ∧
  RelatedHandle rp.owner mp.owner

/-- Relates an extracted Rust GameState to a model GameState field by field. -/
def RelatedStates (r : netwars_kernel.types.GameState) (m : GameState) : Prop :=
  r.tick.val = m.tick ∧
  r.rng.val = m.rng ∧
  All2 RelatedShipSlot r.ships.val m.ships ∧
  All2 RelatedProjSlot r.projectiles.val m.projectiles

/-- Relates an extracted Rust ShipInput to a model ShipInput. -/
def RelatedShipInput (ri : netwars_kernel.step.ShipInput) (mi : ShipInput) : Prop :=
  ri.turn.val = mi.turn ∧
  ri.thrust.val = mi.thrust ∧
  ri.fire = mi.fire

/-- Relates an extracted Rust JointInput to a model JointInput. -/
def RelatedInputs (ri : netwars_kernel.step.JointInput) (mi : JointInput) : Prop :=
  All2 RelatedShipInput ri.ships.val mi.ships

/-- Unfolding equation for Aeneas `partial_fixpoint` loops. -/
theorem loop_unfold (body : α → Result (ControlFlow α β)) (x : α) :
    loop body x = (do
      let r ← body x
      match r with
      | ControlFlow.cont x => loop body x
      | ControlFlow.done x => ok x) := by
  conv =>
    lhs
    unfold loop
  rfl

/-!
### NW-I-001 Refinement Statement and Obstacle Record

The simulation refinement theorem connecting the extracted Rust microkernel
`netwars_kernel.step.step` to the Lean specification `NetWars.step` is:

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

As documented in `spec/decisions/0003-extraction-result.md`, proving this theorem
in full generality without unproven axioms is blocked by semantic representation differences
between Aeneas's monadic `partial_fixpoint` loops over in-place mutable arrays
(`Array.index_mut_usize` lenses across 6 loops) and the specification's pure functional
`List` recursions.

Per spec §11.3 and the project assurance discipline, the theorem statement is preserved
unweakened, no unproven placeholders are permitted in the codebase, claim `NW-I-001` is recorded as
`unsupported` in `assurance/claims.yaml`, and the kernel operates at assurance level
`diff_tested` backed by the 20-fixture differential conformance corpus.
-/

end NetWars
