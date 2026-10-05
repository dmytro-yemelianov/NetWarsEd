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
  split <;> split <;> omega

theorem fxAdd_wf (a b : Fx) : WellFormedFx (fxAdd a b) :=
  clamp_in_range _

theorem fxSub_wf (a b : Fx) : WellFormedFx (fxSub a b) :=
  clamp_in_range _

theorem fxMul_wf (a b : Fx) : WellFormedFx (fxMul a b) :=
  clamp_in_range _

end NetWars