namespace NetWars

/-- Fixed-point value: a 32-bit signed integer interpreted as Q16.16. -/
abbrev Fx := Int

def fxShift : Nat := 16
def fxOne   : Fx := 65536
def fxMin   : Fx := -2147483648
def fxMax   : Fx := 2147483647

/-- Clamp an arbitrary-precision intermediate into the representable range. -/
def clamp (v : Int) : Fx :=
  if v > fxMax then fxMax else if v < fxMin then fxMin else v

/-- A value is well-formed when it is inside the representable range. -/
def WellFormedFx (a : Fx) : Prop := fxMin ≤ a ∧ a ≤ fxMax

def fxAdd (a b : Fx) : Fx := clamp (a + b)
def fxSub (a b : Fx) : Fx := clamp (a - b)

/-- Arithmetic shift right floors toward negative infinity, matching Rust's
    `>>` on a signed integer. `Int.fdiv` is the flooring division. -/
def fxMul (a b : Fx) : Fx := clamp (Int.fdiv (a * b) 65536)

theorem clamp_in_range (v : Int) : WellFormedFx (clamp v) := by
  unfold clamp WellFormedFx fxMin fxMax
  split
  · decide
  · split
    · decide
    · rename_i h1 h2
      have le1 : -2147483648 ≤ v := Int.not_lt.mp h2
      have le2 : v ≤ 2147483647 := Int.not_lt.mp h1
      exact ⟨le1, le2⟩

theorem fxAdd_wf (a b : Fx) : WellFormedFx (fxAdd a b) :=
  clamp_in_range _

theorem fxSub_wf (a b : Fx) : WellFormedFx (fxSub a b) :=
  clamp_in_range _

theorem fxMul_wf (a b : Fx) : WellFormedFx (fxMul a b) :=
  clamp_in_range _

/-- Binary angular measure: 65536 units per full turn. -/
abbrev Bam := Nat

def bamFullTurn : Nat := 65536
def bamQuarter  : Bam := 16384

def bamAdd (a b : Bam) : Bam := (a + b) % bamFullTurn

theorem bamAdd_lt_turn (a b : Bam) : bamAdd a b < bamFullTurn := by
  unfold bamAdd bamFullTurn
  exact Nat.mod_lt _ (by decide)

/-- The table index is always inside the table. This is the proof obligation
    the Rust lookup relies on to be total. -/
theorem bam_index_in_range (a : Bam) (h : a < bamFullTurn) : a / 64 < 1024 := by
  unfold bamFullTurn at h
  exact Nat.div_lt_of_lt_mul h

opaque bamSin (a : Bam) : Fx
def bamCos (a : Bam) : Fx := bamSin (bamAdd a bamQuarter)

end NetWars