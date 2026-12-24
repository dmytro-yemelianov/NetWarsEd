/- Checked by generate_claims.py. Each `example` repeats a claimed theorem's full
   statement, so weakening the theorem under its old name breaks this file. -/
import NetWars.Proofs.Invariants
open NetWars

example : WellFormed GameState.empty := NW_M_001

example : ∀ (s : GameState) (j : JointInput) (s' : GameState) (es : List Event),
    WellFormed s → step s j = some (s', es) → WellFormed s' ∧ s'.rng = s.rng := NW_M_002

example : ∀ (s : GameState) (j : JointInput) (s' : GameState) (es : List Event),
    WellFormed s → step s j = some (s', es) → ∀ p : Handle, hitCount es p ≤ 1 := NW_M_005

#print axioms NetWars.NW_M_001
#print axioms NetWars.NW_M_002
#print axioms NetWars.NW_M_005
