import NetWarsIR.Pickup

namespace NetWarsIR.Spatial

-- Startup 18f3 passes AX (the low word of DOS time) to 9d3a, which
-- initializes the 32-bit RNG state by zero-extending that word.
def seedRng : Stmt := .assign .rng (.low 16 (r .rng))

-- 5419 switches title/score screens only when the signed BIOS tick count
-- exceeds 200, then clears the count. Stage encodes title=0, scores=1.
def menuCycle : Stmt :=
  .branch (.lt (n 200) (r .health)) (.sequence [
    .assign .health (n 0),
    .assign .stage (.choose (zero (r .stage)) (n 1) (n 0))]) noop

-- 8766 decrements both signed screen coordinates before checking that the
-- complete 3x3 cross fits inside the 640x350 viewport.
def distantMarkerVisible : Stmt := .sequence [
  .assign .stage (minus (r .stage) (n 1)),
  .assign .health (minus (r .health) (n 1)),
  .assign .hit (.choose (all [
    .not (.lt (r .stage) (n (-320))), .not (.lt (n 317) (r .stage)),
    .not (.lt (r .health) (n (-175))), .not (.lt (n 172) (r .health))]) (n 1) (n 0))]

-- 46a3 calls 86f4 once for every star and again at x+1 for even
-- indices. Each call clips independently; bit 0/1 identify visible pixels.
private def starInside : Expr .condition := all [
  .not (.lt (r .stage) (n (-320))), .not (.lt (n 319) (r .stage)),
  .not (.lt (r .health) (n (-175))), .not (.lt (n 174) (r .health))]

def starPixelMask : Stmt := .sequence [
  .assign .hit (.choose starInside (n 1) (n 0)),
  .assign .stage (plus (r .stage) (n 1)),
  .branch (all [zero (.low 1 (r .targetActive)), starInside])
    (.assign .hit (plus (r .hit) (n 2))) noop]

-- 9566 returns the largest index in 0..255 whose table entry is no greater
-- than the unsigned input word. The original table entry i is floor(3*i/4)^2.
def circleWidthLookup : Stmt := .sequence [
  .assign (temp 0) (n 0), .assign (temp 1) (n 255),
  .repeat 8 (.sequence [
    .assign (temp 2) (.quot (plus (plus (r (temp 0)) (r (temp 1))) (n 1)) (n 2)),
    .assign (temp 3) (.shift 2 (times (r (temp 2)) (n 3))),
    .branch (.not (.lt (.low 16 (r .rng)) (times (r (temp 3)) (r (temp 3)))))
      (.assign (temp 0) (r (temp 2)))
      (.assign (temp 1) (minus (r (temp 2)) (n 1)))]),
  .assign .range (r (temp 0))]

-- 0714 forms signed 16-bit dx/dy, then divides dx:0000 by dy using
-- signed 32-bit division. Callers skip horizontal edges, so dy is nonzero.
def polygonEdgeSlope : Stmt :=
  .assign .score (.quot
    (times (.narrow 16 (minus (r .targetActive) (r .stage))) (n 65536))
    (.narrow 16 (minus (r .targetPhase) (r .health))))

-- 1050 computes the crossing of an infinite line with a vertical boundary.
-- Its two divisions are separately truncated; merging them changes rounding.
def lineBoundaryIntersection : Stmt := .sequence [
  .assign (temp 0) (.narrow 16 (minus (r .stage) (r .targetActive))),
  .assign (temp 1) (.narrow 16 (minus (r .health) (r .targetPhase))),
  .branch (zero (r (temp 0)))
    (.assign .hit (.choose (positive (r (temp 1))) (n 32767) (n (-32768))))
    (.assign .hit (plus (minus (r .health)
      (.quot (times (r (temp 1)) (r .stage)) (r (temp 0))))
      (.quot (times (r (temp 1)) (r .range)) (r (temp 0)))))]

-- 45c6 uses signed 32-bit addition and subtracts one million once when the
-- resulting signed score exceeds one million, not a general modulo operation.
def addScore : Stmt := .sequence [
  .assign .score (plus (r .score) (r .scoreDelta)),
  .branch (.lt (n 1000000) (r .score)) (.assign .score (minus (r .score) (n 1000000))) noop]

def enemyKillScore : Stmt := .sequence [
  .assign .scoreDelta (.choose (.eq (r .active) (n 1)) (n 100)
    (.choose (.eq (r .active) (n 2)) (n 150)
      (.choose (.eq (r .active) (n 3)) (n 200) (n 400)))),
  addScore]

def finishStage : Stmt := .sequence [
  .assign .scoreDelta (times (times (plus (r .stage) (n 1)) (r .targetActive)) (n 1000)),
  addScore,
  .assign .health (plus (r .health) (n 8)),
  .branch (.lt (n 32) (r .health)) (.assign .health (n 32)) noop]

private def identityBasis : Stmt := .sequence (
  [Basis.forward, .right, .up].flatMap (fun b => axes.map fun a =>
    .assign (.basis b a) (n (if (b == .forward && a == .z) || (b == .right && a == .x) ||
      (b == .up && a == .y) then 16384 else 0))))

-- 5419 uses an ascending ten-entry signed score table, discards the lowest
-- entry only for a strictly better score and inserts after existing ties.
private def scorePairs : List (Fin 10 × Fin 10) :=
  [(0,1),(1,2),(2,3),(3,4),(4,5),(5,6),(6,7),(7,8),(8,9)]

def highScoreInsert : Stmt := .sequence [
  .assign .launched (n 0), .assign .allowed (n 0),
  .branch (.lt (r (.highScore 0)) (r .score)) (.sequence [
    .assign .launched (n 1),
    .sequence (scorePairs.map fun (left, right) =>
      .branch (zero (r .allowed))
        (.branch (.lt (r .score) (r (.highScore right)))
          (.sequence [.assign (.highScore left) (r .score), .assign .allowed (n 1)])
          (.assign (.highScore left) (r (.highScore right)))) noop),
    .branch (zero (r .allowed)) (.assign (.highScore 9) (r .score)) noop]) noop]

-- 52e8: edit at most three initials. hit: 0 unchanged, 1 append,
-- 2 erase, 3 commit. targetActive is the 16-bit DOS key code.
def initialsEdit : Stmt := .sequence [
  .assign .hit (n 0),
  .branch (.or (.eq (r .targetActive) (n 8)) (.eq (r .targetActive) (n 21248)))
    (.branch (positive (r .health))
      (.sequence [.assign .health (minus (r .health) (n 1)), .assign .hit (n 2)]) noop)
    (.branch (.or (.eq (r .targetActive) (n 13)) (.eq (r .targetActive) (n 27)))
      (.assign .hit (n 3))
      (.branch (all [.lt (r .health) (n 3), .lt (n 32) (r .targetActive), .lt (r .targetActive) (n 256)])
        (.sequence [.assign .health (plus (r .health) (n 1)), .assign .hit (n 1)]) noop))]

-- Keyboard path of 4110: up/down select one of eight levels. hit is
-- 0=continue, 1=accept, 2=escape back to the prior screen.
def levelSelect : Stmt := .sequence [
  .assign .hit (n 0),
  .branch (.eq (r .targetActive) (n 18432)) (.assign .stage (minus (r .stage) (n 1))) noop,
  .branch (.eq (r .targetActive) (n 20480)) (.assign .stage (plus (r .stage) (n 1))) noop,
  .branch (.lt (n 7) (r .stage)) (.assign .stage (n 7)) noop,
  .branch (negative (r .stage)) (.assign .stage (n 0)) noop,
  .branch (.eq (r .targetActive) (n 13)) (.assign .hit (n 1))
    (.branch (.eq (r .targetActive) (n 27)) (.assign .hit (n 2)) noop)]

-- 4c8a rotates the player's right/up basis once per intro frame, then
-- reconstructs up from forward and right before checking acknowledgement.
def stageIntroStep : Stmt := .sequence [
  .assign (temp 5) (n (-16)), rotate .right .up (temp 5), cross .forward .right .up]

-- 43a2 spins the displayed linked-object model twice per interstage frame.
def interstageModelStep : Stmt := .sequence [
  .assign (temp 5) (n 32), rotate .forward .up (temp 5), cross .forward .right .up,
  rotate .right .up (temp 5), cross .forward .right .up]

-- 9610 advances one PC-speaker table word on each BIOS timer interrupt;
-- the next interrupt after the last word switches the speaker gate off.
def speakerTick : Stmt := .sequence [
  .assign .hit (n 0), .assign .ammo (n 0),
  .branch (.not (zero (r .health))) (.sequence [
    .assign .health (minus (r .health) (n 1)),
    .assign .ammo (r .targetActive), .assign .hit (n 1)]) noop]

-- Normal-mode stage setup 1d11 clears the shared notice countdown.
def resetStageNotice : Stmt := .assign .effectTicks (n 0)

-- 5ce6 resets only these fields; yaw and several slot fields persist.
def resetStageEnemy : Stmt := .sequence ([
  .assign .active (n 0), .assign .phase (n 0), .assign .pitch (n 0), .assign .roll (n 0),
  identityBasis] ++ axes.map (fun a => .assign (.pos a) (n 0)))

-- 7718 may mark every slot active; 773e then initializes active objects only.
def resetStageLinked : Stmt := .sequence [
  .branch (positive (r .available)) (.assign .active (n 1)) noop,
  .branch (positive (r .active)) (.sequence ([identityBasis,
    .assign .phase (n 0), .assign .turnLimit (n 128), .assign .speed (n 0),
    .assign .acceleration (n 0)] ++ axes.map (fun a => .assign (.pos a) (r (.targetPos a))))) noop]

end NetWarsIR.Spatial
