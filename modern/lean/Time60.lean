import Lean

/-
  Typed integer IR for high-frequency motion. One 60 Hz update represents
  exactly 59659/196608 of the standard DOS BIOS interval. This module is an
  initial building block; it is not yet the complete high-frequency game.
-/
namespace NetWarsModern.Time60

inductive Variable where
  | velocity | remainder | total | delta
  deriving DecidableEq, Repr

inductive Expr where
  | variable (v : Variable)
  | literal (v : Int)
  | add (a b : Expr)
  | sub (a b : Expr)
  | mul (a b : Expr)
  | quotient (a b : Expr)
  deriving Repr

structure Env where
  velocity : Int := 0
  remainder : Int := 0
  total : Int := 0
  delta : Int := 0

def Env.read (env : Env) : Variable → Int
  | .velocity => env.velocity
  | .remainder => env.remainder
  | .total => env.total
  | .delta => env.delta

def Expr.eval (env : Env) : Expr → Int
  | .variable v => env.read v
  | .literal n => n
  | .add a b => a.eval env + b.eval env
  | .sub a b => a.eval env - b.eval env
  | .mul a b => a.eval env * b.eval env
  | .quotient a b => Int.tdiv (a.eval env) (b.eval env)

def Variable.rust : Variable → String
  | .velocity => "i128::from(velocity)"
  | .remainder => "self.remainder"
  | .total => "total"
  | .delta => "delta"

def Expr.rustPrec : Expr → Nat → String
  | .variable v, _ => v.rust
  | .literal n, _ => toString n ++ "i128"
  | .add a b, context =>
      let body := a.rustPrec 1 ++ " + " ++ b.rustPrec 2
      if context > 1 then "(" ++ body ++ ")" else body
  | .sub a b, context =>
      let body := a.rustPrec 1 ++ " - " ++ b.rustPrec 2
      if context > 1 then "(" ++ body ++ ")" else body
  | .mul a b, context =>
      let body := a.rustPrec 2 ++ " * " ++ b.rustPrec 3
      if context > 2 then "(" ++ body ++ ")" else body
  | .quotient a b, context =>
      let body := a.rustPrec 2 ++ " / " ++ b.rustPrec 3
      if context > 2 then "(" ++ body ++ ")" else body

def Expr.rust (expr : Expr) : String := expr.rustPrec 0

def numerator : Int := 59659
def denominator : Int := 196608

-- The ratio is simplified exactly, not a rounded 18.2 / 60 approximation.
theorem exactRatio : 1193180 * denominator = numerator * (65536 * 60) := by decide

def totalIR : Expr := .add (.mul (.variable .velocity) (.literal numerator)) (.variable .remainder)
def deltaIR : Expr := .quotient (.variable .total) (.literal denominator)
def carryIR : Expr := .sub (.variable .total) (.mul (.variable .delta) (.literal denominator))

def reference (velocity remainder : Int) : Int × Int :=
  let total := totalIR.eval { velocity, remainder }
  let delta := deltaIR.eval { total }
  let carry := carryIR.eval { total, delta }
  (delta, carry)

def checkCase (velocity remainder : Int) : Bool :=
  let (delta, carry) := reference velocity remainder
  delta * denominator + carry == velocity * numerator + remainder &&
    carry.natAbs < denominator.natAbs

def axisUnit : Int := 65536
def axisLimit : Int := 24 * axisUnit

-- Timers are expressed in 1/196608 of a BIOS interval. Subtracting the
-- numerator each 60 Hz step avoids repeatedly rounding durations to ticks.
def countdownStep (remaining : Nat) : Nat := remaining - 59659

-- A held gun fires once every three original timer intervals. Keep overshoot
-- in signed units so the cadence doesn't drift when the period is fractional.
def gunStep (cooldown : Int) (held : Bool) : Int × Bool :=
  if !held then (0, false)
  else if cooldown ≤ 0 then (cooldown + 3 * denominator - numerator, true)
  else (cooldown - numerator, false)

structure Vector where
  x : Int
  y : Int
  z : Int
  deriving Repr

def squareRootAux (n x : Nat) : Nat → Nat
  | 0 => x
  | fuel + 1 =>
    let next := (x + n / x) / 2
    if next ≥ x then x else squareRootAux n next fuel

def squareRoot (n : Nat) : Nat :=
  if n == 0 then 0 else squareRootAux n (n + 1) 128

def unitVector (v : Vector) : Option Vector :=
  let magnitude := squareRoot ((v.x * v.x + v.y * v.y + v.z * v.z) * 268435456).toNat
  if magnitude == 0 then none else
    some { x := Int.tdiv (v.x * 268435456) magnitude,
           y := Int.tdiv (v.y * 268435456) magnitude,
           z := Int.tdiv (v.z * 268435456) magnitude }

def cross (a b : Vector) : Vector :=
  { x := a.y * b.z - a.z * b.y,
    y := a.z * b.x - a.x * b.z,
    z := a.x * b.y - a.y * b.x }

def normaliseBasis (forward up : Vector) : Option (Vector × Vector × Vector) := do
  let f ← unitVector forward
  let r ← unitVector (cross up f)
  let u ← unitVector (cross f r)
  pure (f, r, u)

structure AxisState where
  value : Int := 0
  carry : Int := 0
  deriving Repr

-- Continuous-time counterpart of the original keyboard ramp: positive has
-- priority, reversal resets the old rate, and neutral input decelerates.
def axisStep (state : AxisState) (negative positive : Bool) : AxisState :=
  let driven := negative || positive
  let direction : Int := if positive then 1 else if negative then -1
    else if state.value > 0 then -1 else if state.value < 0 then 1 else 0
  let reversing := driven && ((direction > 0 && state.value < 0) ||
                               (direction < 0 && state.value > 0))
  let base : Int := if reversing then 0 else state.value
  let carry : Int := if reversing then 0 else state.carry
  if direction == 0 then { value := 0, carry := 0 }
  else if driven && ((direction > 0 && base ≥ axisLimit) || (direction < 0 && base ≤ -axisLimit)) then
    { value := base, carry := 0 }
  else
    let (delta, nextCarry) := reference (direction * 2 * axisUnit) carry
    let next := base + delta
    if !driven && ((base > 0 && next ≤ 0) || (base < 0 && next ≥ 0)) then
      { value := 0, carry := 0 }
    else if driven && direction > 0 && next ≥ axisLimit then { value := axisLimit, carry := 0 }
    else if driven && direction < 0 && next ≤ -axisLimit then { value := -axisLimit, carry := 0 }
    else { value := next, carry := nextCarry }

structure ThrottleState where
  value : Int := 0
  accelerateCarry : Int := 0
  decelerateCarry : Int := 0

def throttleStep (state : ThrottleState) (accelerate decelerate : Bool) : ThrottleState :=
  let maximum := 144 * axisUnit
  let minimum := -112 * axisUnit
  let (value, accelCarry) := if accelerate && state.value < maximum then
    let (delta, carry) := reference (8 * axisUnit) state.accelerateCarry
    if state.value + delta ≥ maximum then (maximum, 0) else (state.value + delta, carry)
    else (state.value, 0)
  let (value, decelCarry) := if decelerate && value > minimum then
    let (delta, carry) := reference (-8 * axisUnit) state.decelerateCarry
    if value + delta ≤ minimum then (minimum, 0) else (value + delta, carry)
    else (value, 0)
  { value, accelerateCarry := accelCarry, decelerateCarry := decelCarry }

def rust : String :=
  "// GENERATED by modern/lean/Time60.lean; do not edit.\n" ++
  "/// Exact fraction of one DOS BIOS interval in one 60 Hz simulation tick.\n" ++
  "pub const DOS_INTERVAL_NUMERATOR: i128 = 59659;\n" ++
  "pub const DOS_INTERVAL_DENOMINATOR: i128 = 196608;\n\n" ++
  "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\n" ++
  "pub struct FractionalStepper { remainder: i128 }\n\n" ++
  "impl FractionalStepper {\n" ++
  "    pub fn remainder(&self) -> i128 { self.remainder }\n" ++
  "    pub fn reset(&mut self) { self.remainder = 0; }\n" ++
  "    pub fn advance(&mut self, position: i64, velocity: i64) -> i64 {\n" ++
  "        let total = " ++ totalIR.rust ++ ";\n" ++
  "        let delta = " ++ deltaIR.rust ++ ";\n" ++
  "        self.remainder = " ++ carryIR.rust ++ ";\n" ++
  "        position.wrapping_add(delta as i64)\n" ++
  "    }\n" ++
  "}\n\n" ++
  "/// Q16 keyboard angular rate, advanced once per 60 Hz update.\n" ++
  "pub const AXIS_RATE_UNIT: i64 = 65536;\n" ++
  "pub const AXIS_RATE_LIMIT: i64 = 24 * AXIS_RATE_UNIT;\n" ++
  "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\n" ++
  "pub struct AxisRate60 { value: i64, fractional: FractionalStepper }\n" ++
  "impl AxisRate60 {\n" ++
  "    pub fn from_dos_rate(rate: i16) -> Self { Self { value: i64::from(rate) * AXIS_RATE_UNIT, fractional: FractionalStepper::default() } }\n" ++
  "    pub fn value(&self) -> i64 { self.value }\n" ++
  "    pub fn set_mouse_rate(&mut self, rate: i16) { self.value = i64::from(rate) * AXIS_RATE_UNIT; self.fractional.reset(); }\n" ++
  "    pub fn remainder(&self) -> i128 { self.fractional.remainder() }\n" ++
  "    pub fn step(&mut self, negative: bool, positive: bool) -> i64 {\n" ++
  "        let driven = negative || positive;\n" ++
  "        let direction: i64 = if positive { 1 } else if negative || self.value > 0 { -1 } else if self.value < 0 { 1 } else { 0 };\n" ++
  "        if driven && ((direction > 0 && self.value < 0) || (direction < 0 && self.value > 0)) { self.value = 0; self.fractional.reset(); }\n" ++
  "        if direction == 0 { self.value = 0; self.fractional.reset(); return 0; }\n" ++
  "        let base = self.value;\n" ++
  "        if driven && ((direction > 0 && base >= AXIS_RATE_LIMIT) || (direction < 0 && base <= -AXIS_RATE_LIMIT)) { self.fractional.reset(); return base; }\n" ++
  "        let next = self.fractional.advance(base, direction * 2 * AXIS_RATE_UNIT);\n" ++
  "        if !driven && ((base > 0 && next <= 0) || (base < 0 && next >= 0)) { self.value = 0; self.fractional.reset(); }\n" ++
  "        else if driven && direction > 0 && next >= AXIS_RATE_LIMIT { self.value = AXIS_RATE_LIMIT; self.fractional.reset(); }\n" ++
  "        else if driven && direction < 0 && next <= -AXIS_RATE_LIMIT { self.value = -AXIS_RATE_LIMIT; self.fractional.reset(); }\n" ++
  "        else { self.value = next; }\n" ++
  "        self.value\n" ++
  "    }\n" ++
  "}\n\n" ++
  "/// Countdown expressed in exact fractions of one DOS timer interval.\n" ++
  "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\n" ++
  "pub struct Countdown60 { remaining: u64 }\n" ++
  "impl Countdown60 {\n" ++
  "    pub fn from_dos_ticks(ticks: u32) -> Self { Self { remaining: u64::from(ticks) * 196608 } }\n" ++
  "    pub fn remaining(&self) -> u64 { self.remaining }\n" ++
  "    pub fn expired(&self) -> bool { self.remaining == 0 }\n" ++
  "    pub fn step(&mut self) -> bool { self.remaining = self.remaining.saturating_sub(59659); self.expired() }\n" ++
  "}\n\n" ++
  "/// Original throttle limits and input priority, integrated at 60 Hz in Q16.\n" ++
  "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\n" ++
  "pub struct Throttle60 { value: i64, accelerate: FractionalStepper, decelerate: FractionalStepper }\n" ++
  "impl Throttle60 {\n" ++
  "    pub fn from_dos_throttle(throttle: i32) -> Option<Self> {\n" ++
  "        if !(-112..=144).contains(&throttle) { None } else { Some(Self { value: i64::from(throttle) * 65536, ..Self::default() }) }\n" ++
  "    }\n" ++
  "    pub fn value(&self) -> i64 { self.value }\n" ++
  "    pub fn carries(&self) -> (i128, i128) { (self.accelerate.remainder(), self.decelerate.remainder()) }\n" ++
  "    pub fn step(&mut self, accelerate: bool, decelerate: bool) -> i64 {\n" ++
  "        const UNIT: i64 = 65536;\n" ++
  "        if accelerate && self.value < 144 * UNIT {\n" ++
  "            self.value = self.accelerate.advance(self.value, 8 * UNIT);\n" ++
  "            if self.value >= 144 * UNIT { self.value = 144 * UNIT; self.accelerate.reset(); }\n" ++
  "        } else { self.accelerate.reset(); }\n" ++
  "        if decelerate && self.value > -112 * UNIT {\n" ++
  "            self.value = self.decelerate.advance(self.value, -8 * UNIT);\n" ++
  "            if self.value <= -112 * UNIT { self.value = -112 * UNIT; self.decelerate.reset(); }\n" ++
  "        } else { self.decelerate.reset(); }\n" ++
  "        self.value\n" ++
  "    }\n" ++
  "}\n\n" ++
  "/// Exact long-term gun cadence; release resets the gate.\n" ++
  "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\n" ++
  "pub struct GunCadence60 { cooldown: i64 }\n" ++
  "impl GunCadence60 {\n" ++
  "    pub fn cooldown(&self) -> i64 { self.cooldown }\n" ++
  "    pub fn step(&mut self, held: bool) -> bool {\n" ++
  "        if !held { self.cooldown = 0; return false; }\n" ++
  "        let fire = self.cooldown <= 0;\n" ++
  "        if fire { self.cooldown += 3 * 196608; }\n" ++
  "        self.cooldown -= 59659;\n" ++
  "        fire\n" ++
  "    }\n" ++
  "}\n\n" ++
  "/// Re-orthonormalise a Q14 basis after repeated integer rotations.\n" ++
  "pub fn normalise_basis(basis: netwars_spatial::Basis) -> netwars_spatial::Basis {\n" ++
  "    use netwars_spatial::{Axis3, Basis};\n" ++
  "    fn vector(a: Axis3) -> [i64; 3] { [i64::from(a.x), i64::from(a.y), i64::from(a.z)] }\n" ++
  "    fn unit(v: [i64; 3]) -> Option<[i64; 3]> {\n" ++
  "        let squared = v.map(i128::from).map(|component| component * component);\n" ++
  "        let len = (((squared[0] + squared[1] + squared[2]) as u128) * 268435456).isqrt() as i128;\n" ++
  "        if len == 0 { None } else { Some(v.map(|component| (i128::from(component) * 268435456 / len) as i64)) }\n" ++
  "    }\n" ++
  "    fn cross(a: [i64; 3], b: [i64; 3]) -> [i64; 3] { [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]] }\n" ++
  "    fn axis(a: [i64; 3]) -> Axis3 { Axis3 { x: a[0] as i16, y: a[1] as i16, z: a[2] as i16 } }\n" ++
  "    let Some(f) = unit(vector(basis.forward)) else { return Basis::default(); };\n" ++
  "    let Some(r) = unit(cross(vector(basis.up), f)) else { return Basis::default(); };\n" ++
  "    let Some(u) = unit(cross(f, r)) else { return Basis::default(); };\n" ++
  "    Basis { forward: axis(f), right: axis(r), up: axis(u) }\n" ++
  "}\n"

end NetWarsModern.Time60

def main (args : List String) : IO UInt32 := do
  match args with
  | ["emit"] =>
      let stdout ← IO.getStdout
      stdout.putStr NetWarsModern.Time60.rust
      pure 0
  | ["verify"] =>
      let velocities : List Int := [0, 1, -1, 700, -700, 9223372036854775807, -9223372036854775808]
      let remainders : List Int := [0, 1, -1, 196607, -196607]
      if velocities.all (fun v => remainders.all (NetWarsModern.Time60.checkCase v)) then
        IO.println "Time60 typed IR: 35 reference cases passed"
        pure 0
      else
        IO.eprintln "Time60 typed IR reference check failed"
        pure 1
  | ["replay"] =>
      let stdin ← IO.getStdin
      let stdout ← IO.getStdout
      repeat
        let line ← stdin.getLine
        if line.isEmpty then break
        let tokens := (line.trimAscii.toString.splitOn " ").filter (fun token => !token.isEmpty)
        match tokens with
        | ["gun", cooldown, held] =>
            match cooldown.toInt? with
            | some cooldown =>
                if held != "0" && held != "1" then
                  IO.eprintln "Time60 gun flag must be 0 or 1"
                  return 1
                let (next, fired) := NetWarsModern.Time60.gunStep cooldown (held == "1")
                stdout.putStrLn s!"{next} {if fired then 1 else 0}"
            | none =>
                IO.eprintln "Time60 gun cooldown must be an integer"
                return 1
        | ["throttle", value, accelCarry, decelCarry, accelerate, decelerate] =>
            match value.toInt?, accelCarry.toInt?, decelCarry.toInt? with
            | some value, some accelCarry, some decelCarry =>
                if (accelerate != "0" && accelerate != "1") || (decelerate != "0" && decelerate != "1") then
                  IO.eprintln "Time60 throttle flags must be 0 or 1"
                  return 1
                let next := NetWarsModern.Time60.throttleStep { value, accelerateCarry := accelCarry, decelerateCarry := decelCarry } (accelerate == "1") (decelerate == "1")
                stdout.putStrLn s!"{next.value} {next.accelerateCarry} {next.decelerateCarry}"
            | _, _, _ =>
                IO.eprintln "Time60 throttle state must be integers"
                return 1
        | ["basis", fx, fy, fz, ux, uy, uz] =>
            match fx.toInt?, fy.toInt?, fz.toInt?, ux.toInt?, uy.toInt?, uz.toInt? with
            | some fx, some fy, some fz, some ux, some uy, some uz =>
                let result := NetWarsModern.Time60.normaliseBasis {x := fx, y := fy, z := fz} {x := ux, y := uy, z := uz}
                match result with
                | none => stdout.putStrLn "0 0 16384 16384 0 0 0 16384 0"
                | some (f, r, u) => stdout.putStrLn s!"{f.x} {f.y} {f.z} {r.x} {r.y} {r.z} {u.x} {u.y} {u.z}"
            | _, _, _, _, _, _ =>
                IO.eprintln "Time60 basis requires integers"
                return 1
        | ["countdown", remaining] =>
            match remaining.toNat? with
            | some value => stdout.putStrLn s!"{NetWarsModern.Time60.countdownStep value}"
            | none =>
                IO.eprintln "Time60 countdown requires a nonnegative integer"
                return 1
        | ["axis", value, carry, negative, positive] =>
            match value.toInt?, carry.toInt? with
            | some v, some r =>
                if v < -32768 * NetWarsModern.Time60.axisUnit || v > 32767 * NetWarsModern.Time60.axisUnit ||
                    r ≤ -NetWarsModern.Time60.denominator || r ≥ NetWarsModern.Time60.denominator ||
                    (negative != "0" && negative != "1") || (positive != "0" && positive != "1") then
                  IO.eprintln "Time60 axis input is outside the declared bounds"
                  return 1
                let next := NetWarsModern.Time60.axisStep { value := v, carry := r } (negative == "1") (positive == "1")
                stdout.putStrLn s!"{next.value} {next.carry}"
            | _, _ =>
                IO.eprintln "Time60 axis input must be integers and boolean flags"
                return 1
        | [velocity, remainder] =>
            match velocity.toInt?, remainder.toInt? with
            | some v, some r =>
                if v < -9223372036854775808 || v > 9223372036854775807 ||
                    r ≤ -NetWarsModern.Time60.denominator || r ≥ NetWarsModern.Time60.denominator then
                  IO.eprintln "Time60 replay input is outside the declared bounds"
                  return 1
                let (delta, carry) := NetWarsModern.Time60.reference v r
                stdout.putStrLn s!"{delta} {carry}"
            | _, _ =>
                IO.eprintln "Time60 replay expects integer inputs"
                return 1
        | _ =>
            IO.eprintln "Time60 replay expects velocity and remainder"
            return 1
      pure 0
  | _ =>
      IO.eprintln "usage: lean --run Time60.lean emit|verify|replay"
      pure 2
