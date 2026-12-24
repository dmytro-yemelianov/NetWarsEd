import NetWarsIR.SpatialTable

/- Specification-driven flight reconstruction. See spec/spatial-flight.md.
   This IR models the normal keyboard controller, not the complete DOS game. -/
namespace NetWarsIR.Spatial

inductive Axis where
  | x | y | z
  deriving DecidableEq, Repr

def axes : List Axis := [.x, .y, .z]
inductive Basis where
  | forward | right | up
  deriving DecidableEq, Repr
inductive Key where
  | pitchUp | pitchDown | yawLeft | yawRight | accelerate | decelerate | fire
  deriving DecidableEq, Repr
inductive Field where
  | pos (a : Axis) | vel (a : Axis) | basis (b : Basis) (a : Axis)
  | pitch | yaw | throttle | gate | fired
  | shotPos (a : Axis) | shotVel (a : Axis)
  | temporary (i : Fin 6)
  | targetPos (a : Axis) | observerPos (a : Axis) | relative (a : Axis)
  | range | speed | turnLimit | speedLimit | acceleration | roll | phase | active
  | targetActive | targetPhase | health | hit | ammo | allowed | available | launched | visualScale
  | worldTick
  | immunity | controlLock | effectTicks | spinPitch | spinRoll | spinYaw | rng
  | impactVel (a : Axis) | enemyHp
  | enemyActive | enemyPhase | enemyScale
  | ownerSpeed
  | shotAvailable | removed
  | observerBasis (b : Basis) (a : Axis)
  | spawnQuota (i : Fin 4) | spawnCursor | spawnDirection | spawnType
  | stage | spawnRemaining | spawnLimit
  | starDirection (a : Axis)
  | pickupCycle | boost | gunPower
  | score | scoreDelta | modelExponent | highScore (i : Fin 10)
  deriving DecidableEq, Repr

def Field.bits : Field → Nat
  | .basis .. | .observerBasis .. | .starDirection .. | .pitch | .yaw | .gate => 16
  | .throttle | .worldTick | .score | .scoreDelta | .highScore .. => 32
  | .targetPos .. | .observerPos .. | .relative .. | .temporary .. | .pos .. | .vel ..
  | .shotPos .. | .shotVel .. | .fired | .impactVel .. | .rng => 64
  | _ => 16

def wrap (bits : Nat) (n : Int) : Int :=
  let half : Int := 2 ^ (bits - 1)
  (n + half) % (2 * half) - half

inductive Ty where
  | number | condition
abbrev Ty.Value : Ty → Type
  | .number => Int
  | .condition => Bool

-- All arithmetic intermediate values are exact Ints. Narrowing is explicit.
-- The Rust backend uses i128 intermediates; the rules below stay within i128.
inductive Expr : Ty → Type where
  | boolean (b : Bool) : Expr .condition
  | literal (n : Int) : Expr .number
  | read (p : Field) : Expr .number
  | key (k : Key) : Expr .condition
  | add (a b : Expr .number) : Expr .number
  | sub (a b : Expr .number) : Expr .number
  | mul (a b : Expr .number) : Expr .number
  | quot (a b : Expr .number) : Expr .number
  | shift (bits : Nat) (a : Expr .number) : Expr .number
  | low (bits : Nat) (a : Expr .number) : Expr .number
  | narrow (bits : Nat) (a : Expr .number) : Expr .number
  | sin (a : Expr .number) : Expr .number
  | scale (component exponent : Expr .number) : Expr .number
  | eq (a b : Expr .number) : Expr .condition
  | lt (a b : Expr .number) : Expr .condition
  | or (a b : Expr .condition) : Expr .condition
  | and (a b : Expr .condition) : Expr .condition
  | not (a : Expr .condition) : Expr .condition
  | choose (c : Expr .condition) (a b : Expr t) : Expr t

private def Axis.index : Axis → Nat
  | .x => 0 | .y => 1 | .z => 2
private def Basis.index : Basis → Nat
  | .forward => 0 | .right => 1 | .up => 2
def Field.index : Field → Nat
  | .pos a => a.index
  | .vel a => 3 + a.index
  | .basis b a => 6 + 3 * b.index + a.index
  | .pitch => 15 | .yaw => 16 | .throttle => 17 | .gate => 18 | .fired => 19
  | .shotPos a => 20 + a.index | .shotVel a => 23 + a.index
  | .temporary i => 26 + i.val
  | .targetPos a => 32 + a.index
  | .observerPos a => 35 + a.index
  | .relative a => 38 + a.index
  | .range => 41 | .speed => 42 | .turnLimit => 43 | .speedLimit => 44
  | .acceleration => 45 | .roll => 46 | .phase => 47 | .active => 48
  | .targetActive => 49 | .targetPhase => 50 | .health => 51 | .hit => 52
  | .ammo => 53 | .allowed => 54 | .available => 55 | .launched => 56 | .visualScale => 57
  | .worldTick => 58
  | .immunity => 59 | .controlLock => 60 | .effectTicks => 61
  | .spinPitch => 62 | .spinRoll => 63 | .spinYaw => 64 | .rng => 65
  | .impactVel a => 66 + a.index | .enemyHp => 69
  | .enemyActive => 70 | .enemyPhase => 71 | .enemyScale => 72
  | .ownerSpeed => 73
  | .shotAvailable => 74 | .removed => 75
  | .observerBasis b a => 76 + 3 * b.index + a.index
  | .spawnQuota i => 85 + i.val
  | .spawnCursor => 89 | .spawnDirection => 90 | .spawnType => 91
  | .stage => 92 | .spawnRemaining => 93 | .spawnLimit => 94
  | .starDirection a => 95 + a.index
  | .pickupCycle => 98 | .boost => 99 | .gunPower => 100
  | .score => 101 | .scoreDelta => 102 | .modelExponent => 103
  | .highScore i => 104 + i.val

-- All indices are supplied by Field, never by an external integer.
abbrev Machine := Array Int
abbrev Input := Key → Bool

def scale (component exponent : Int) : Int :=
  let value := if exponent < 0 then wrap 16 (-component) else component
  wrap 32 (value * 2 ^ (min 32 exponent.natAbs))

def Expr.eval (s : Machine) (input : Input) : Expr t → t.Value
  | .boolean b => b
  | .literal n => n
  | .read p => s[p.index]!
  | .key k => input k
  | .add a b => a.eval s input + b.eval s input
  | .sub a b => a.eval s input - b.eval s input
  | .mul a b => a.eval s input * b.eval s input
  | .quot a b => Int.tdiv (a.eval s input) (b.eval s input)
  | .shift n a => a.eval s input / (2 ^ n : Int)
  | .low n a => a.eval s input % (2 ^ n : Int)
  | .narrow n a => wrap n (a.eval s input)
  | .sin a => sineTable[(a.eval s input % 2048).toNat]!
  | .scale a n => NetWarsIR.Spatial.scale (a.eval s input) (n.eval s input)
  | .eq a b => a.eval s input == b.eval s input
  | .lt a b => a.eval s input < b.eval s input
  | .or a b => a.eval s input || b.eval s input
  | .and a b => a.eval s input && b.eval s input
  | .not a => !(a.eval s input)
  | .choose c a b => if c.eval s input then a.eval s input else b.eval s input

inductive Stmt where
  | assign (p : Field) (e : Expr .number)
  | sequence (statements : List Stmt)
  | branch (c : Expr .condition) (yes no : Stmt)
  | repeat (count : Nat) (body : Stmt)

def Stmt.eval (s : Machine) (input : Input) : Stmt → Machine
  | .assign p e =>
    let value := wrap p.bits (e.eval s input)
    s.set! p.index value
  | .sequence statements => statements.foldl (fun next statement => statement.eval next input) s
  | .branch c yes no => if c.eval s input then yes.eval s input else no.eval s input
  | .repeat count body => (List.range count).foldl (fun next _ => body.eval next input) s

abbrev N := Expr .number
def n := Expr.literal
def r := Expr.read
def plus := Expr.add
def minus := Expr.sub
def times := Expr.mul
def neg (a : N) := minus (n 0) a
def zero (a : N) := Expr.eq a (n 0)
def positive (a : N) := Expr.lt (n 0) a
def negative (a : N) := Expr.lt a (n 0)
def temp (i : Fin 6) := Field.temporary i
def noop := Stmt.sequence []

private def ramp (field : Field) (negativeKey positiveKey : Key) : Stmt :=
  let rate := r field
  .sequence [
    .branch (.or (.eq rate (n 1)) (.eq rate (n (-1)))) (.assign field (n 0)) noop,
    .branch (.key positiveKey)
      (.sequence [
        .branch (negative rate) (.assign field (n 0)) noop,
        .branch (.lt rate (n 24)) (.assign field (plus rate (n 2))) noop])
      (.branch (.key negativeKey)
        (.sequence [
          .branch (positive rate) (.assign field (n 0)) noop,
          .branch (.lt (n (-24)) rate) (.assign field (minus rate (n 2))) noop])
        (.sequence [
          .branch (positive rate) (.assign field (minus rate (n 2))) noop,
          .branch (negative rate) (.assign field (plus rate (n 2))) noop]))]

-- The two word subtractions do not propagate borrow in the observed routine.
-- Preserve this behavior rather than replacing it with an ordinary cross product.
private def crossComponent (a b c d : N) : N :=
  let p := times a b
  let q := times c d
  .narrow 16 (plus (times (minus (.shift 16 p) (.shift 16 q)) (n 4))
    (.shift 14 (.low 16 (minus p q))))

def cross (a b out : Basis) : Stmt :=
  let v := fun basis axis => r (.basis basis axis)
  .sequence [
    .assign (.basis out .x) (crossComponent (v a .y) (v b .z) (v b .y) (v a .z)),
    .assign (.basis out .y) (crossComponent (v a .z) (v b .x) (v b .z) (v a .x)),
    .assign (.basis out .z) (crossComponent (v a .x) (v b .y) (v b .x) (v a .y))]

def sum : List N → N
  | [] => n 0
  | first :: rest => rest.foldl plus first

def rotate (a b : Basis) (angle : Field) : Stmt :=
  let sn := Expr.sin (r angle)
  let cs := Expr.sin (plus (r angle) (n 512))
  .sequence ([.sequence (axes.map (fun axis =>
    .assign (.basis a axis) (.shift 14 (plus
      (times (r (.basis a axis)) cs) (times (r (.basis b axis)) sn))))),
    .assign (temp 0) (minus (.shift 15 (sum (axes.map (fun axis =>
      times (r (.basis a axis)) (r (.basis a axis)))))) (n 8192)),
    .sequence (axes.map (fun axis =>
      let component := r (.basis a axis)
      .assign (.basis a axis) (.choose (zero component) (n 0)
        (.choose (negative component) (plus component (r (temp 0)))
          (minus component (r (temp 0)))))))])

private def projection (basis : Basis) : N :=
  .narrow 16 (.shift 14 (sum (axes.map (fun axis =>
    times (.narrow 16 (.shift 16 (r (.vel axis)))) (r (.basis basis axis))))))

-- 1f3e stores these pre-correction velocity projections for HUD 250f.
def hudVelocity : Stmt := .sequence [
  .assign (.shotPos .x) (projection .right),
  .assign (.shotPos .y) (projection .up),
  .assign (.shotPos .z) (projection .forward)]

private def correction (basis : Basis) (error : N) : Stmt :=
  let magnitude := Expr.choose (negative error) (neg error) error
  let exponent := plus (n 1) (sum ([2, 4, 8, 16].map (fun threshold =>
    Expr.choose (.lt (n threshold) magnitude) (n 1) (n 0))))
  .branch (zero error) noop (.sequence (
    [.assign (temp 4) (.choose (positive error) exponent (neg exponent))] ++
    axes.map (fun axis => .assign (.vel axis) (plus (r (.vel axis))
      (.scale (r (.basis basis axis)) (r (temp 4)))))))

private def boostedCorrection (basis : Basis) (error : N) : Stmt :=
  let current := r (temp 5)
  let magnitude := Expr.choose (negative current) (neg current) current
  let exponent := plus (n 1) (sum ([2, 4, 8, 16].map (fun threshold =>
    Expr.choose (.lt (n threshold) magnitude) (n 1) (n 0))))
  .sequence [.assign (temp 5) error,
  .branch (zero current) noop (.sequence (
    [.assign (temp 4) exponent,
     .branch (Expr.and (positive (r .boost)) (.lt (n 32) magnitude))
       (.sequence [.assign (temp 4) (plus (r (temp 4)) (n 1)),
         .assign .boost (minus (r .boost) (n 1))]) noop,
     .branch (negative current) (.assign (temp 4) (neg (r (temp 4)))) noop] ++
    axes.map (fun axis => .assign (.vel axis) (plus (r (.vel axis))
      (.scale (r (.basis basis axis)) (r (temp 4)))))))]

def integrate : Stmt := .sequence (axes.map (fun axis =>
  .assign (.pos axis) (plus (r (.pos axis)) (r (.vel axis)))))

def flightRates : Stmt := .sequence [
  ramp .pitch .pitchUp .pitchDown,
  ramp .yaw .yawLeft .yawRight]

def flightPitch : Stmt :=
  .branch (zero (r .pitch)) noop (.sequence [rotate .forward .up .pitch,
    cross .forward .right .up])
def flightYaw : Stmt :=
  .branch (zero (r .yaw)) noop (.sequence [rotate .forward .right .yaw,
    cross .up .forward .right])

def flightActions : Stmt := .sequence [
  .branch (.key .accelerate)
    (.branch (.lt (r .throttle) (n 144)) (.assign .throttle (plus (r .throttle) (n 8))) noop) noop,
  .branch (.key .decelerate)
    (.branch (.lt (n (-112)) (r .throttle)) (.assign .throttle (minus (r .throttle) (n 8))) noop) noop,
  .branch (.key .fire)
    (.branch (zero (r .gate))
      (.sequence ([.assign .fired (n 1), .assign .gate (n 2)] ++ axes.flatMap (fun axis => [
        .assign (.shotPos axis) (plus (r (.pos axis)) (.scale (r (.basis .up axis)) (n 8))),
        .assign (.shotVel axis) (plus (r (.vel axis)) (.scale (r (.basis .forward axis)) (n 12)))])))
      (.assign .gate (minus (r .gate) (n 1))))
    (.assign .gate (n 0))]

def flightCorrection : Stmt := .sequence [
  .assign (temp 1) (projection .right),
  .assign (temp 2) (projection .up),
  .assign (temp 3) (projection .forward),
  correction .right (neg (r (temp 1))),
  correction .up (neg (r (temp 2))),
  correction .forward (.narrow 16 (minus (r .throttle) (r (temp 3))))]

def flightBoostCorrection : Stmt := .sequence [
  .assign (temp 1) (projection .right),
  .assign (temp 2) (projection .up),
  .assign (temp 3) (projection .forward),
  boostedCorrection .right (neg (r (temp 1))),
  boostedCorrection .up (neg (r (temp 2))),
  boostedCorrection .forward (.narrow 16 (minus
    (.choose (zero (r .boost)) (r .throttle) (.narrow 16 (times (r .throttle) (n 2))))
    (r (temp 3))))]

def flight : Stmt := .sequence [
  .assign .fired (n 0), flightRates, flightPitch, flightYaw,
  flightActions, flightCorrection, integrate]

def stateFields : List Field :=
  axes.map .pos ++ axes.map .vel ++
  [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b)) ++
  [.pitch, .yaw, .throttle, .gate]

def shotFields : List Field := axes.map .shotPos ++ axes.map .shotVel

def initial : Machine :=
  ((Array.replicate 114 0).set! 8 16384).set! 9 16384 |>.set! 13 16384

end NetWarsIR.Spatial
