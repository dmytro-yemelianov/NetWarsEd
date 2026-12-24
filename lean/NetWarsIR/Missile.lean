import NetWarsIR.Spatial

/- Recovered behavior specification: spec/static/missile-rea-2026-10-28.md.
   Original routines: 5fe9 launch, 66f0 lifecycle, 7312 guidance, 0dca motion.
   Model geometry/rendering and whole-game timing are outside this IR. -/
namespace NetWarsIR.Spatial

def middle (axis : Axis) : N := .narrow 32 (.shift 16 (r (.relative axis)))
def any : List (Expr .condition) → Expr .condition
  | [] => .boolean false
  | first :: rest => rest.foldl Expr.or first
def all : List (Expr .condition) → Expr .condition
  | [] => .boolean true
  | first :: rest => rest.foldl Expr.and first
private def outside (limit : Int) (axis : Axis) : Expr .condition :=
  .or (.lt (middle axis) (n (-limit))) (.not (.lt (middle axis) (n limit)))

-- Actual helpers compare bits 16..47, then shift the whole 64-bit coordinate.
-- 64 down-shifts and at most 72 up-shifts cover this fixed-width input domain.
def normalizeRelativeFrom (initial : N) : Stmt := .sequence [
  .assign .range initial,
  .repeat 64 (.branch (any (axes.map (outside 16385)))
    (.sequence (axes.map (fun a => .assign (.relative a) (.shift 1 (r (.relative a)))) ++
      [.assign .range (minus (r .range) (n 1))])) noop),
  .repeat 72 (.branch (.and (.not (.eq (r .range) (n 8)))
    (.not (any (axes.map (outside 8192)))))
    (.sequence (axes.map (fun a => .assign (.relative a) (times (r (.relative a)) (n 2))) ++
      [.assign .range (plus (r .range) (n 1))])) noop)]

def normalizeRelative : Stmt := normalizeRelativeFrom (n 0)

def relativeTo (source destination : Axis → Field) : Stmt :=
  .sequence (axes.map (fun a => .assign (.relative a) (minus (r (source a)) (r (destination a)))))
def directionDot (basis : Basis) : N := .narrow 16 (.shift 14 (sum (axes.map (fun a =>
  times (r (.basis basis a)) (.narrow 16 (.shift 16 (r (.relative a))))))))
def clampedTurn (field : Field) (value : N) : Stmt := .sequence [
  .assign field (.shift 7 value),
  .branch (zero (r field)) (.assign field (n 1)) noop,
  .branch (.lt (r .turnLimit) (r field)) (.assign field (r .turnLimit)) noop,
  .branch (.lt (r field) (neg (r .turnLimit))) (.assign field (neg (r .turnLimit))) noop]

def missileGuidance : Stmt := .sequence [
  relativeTo Field.targetPos Field.pos,
  normalizeRelative,
  .assign (temp 1) (directionDot .right),
  .assign (temp 2) (directionDot .up),
  .assign (temp 3) (directionDot .forward),
  .assign .pitch (n 0), .assign .roll (n 0), .assign .yaw (n 0),
  .branch (negative (r (temp 3)))
    (.sequence [
      .branch (positive (r .speed)) (.assign .speed (minus (r .speed) (r .acceleration))) noop,
      .assign .pitch (.choose (negative (r (temp 2))) (neg (r .turnLimit)) (r .turnLimit))])
    (.branch (all [ .lt (n (-256)) (r (temp 1)), .lt (r (temp 1)) (n 256),
                    .lt (n (-256)) (r (temp 2)), .lt (r (temp 2)) (n 256)])
      (.branch (.lt (r .speed) (r .speedLimit))
        (.assign .speed (plus (r .speed) (r .acceleration))) noop)
      (.sequence [clampedTurn .pitch (r (temp 2)), clampedTurn .yaw (r (temp 1))]))]

def missileMotion : Stmt := .sequence [
  .branch (zero (r .pitch)) noop (.sequence [rotate .forward .up .pitch, cross .forward .right .up]),
  .branch (zero (r .roll)) noop (.sequence [rotate .right .up .roll, cross .forward .right .up]),
  .branch (zero (r .yaw)) noop (.sequence [rotate .forward .right .yaw, cross .up .forward .right]),
  .sequence (axes.map (fun a => .assign (.pos a) (plus (r (.pos a))
    (.narrow 32 (times (r (.basis .forward a)) (r .speed))))))]

-- There is no TTL. Field +64 is used by the explosion renderer as a particle count.
def missileLaunch : Stmt := .sequence [
  .assign .launched (n 0),
  .branch (all [.not (zero (r .allowed)), .not (zero (r .ammo)), .not (zero (r .available))])
    (.sequence ([.assign .launched (n 1), .assign .ammo (minus (r .ammo) (n 1))] ++
      axes.map (fun a => .assign (.pos a) (plus (r (.pos a)) (.scale (r (.basis .up a)) (n 8)))) ++ [
      .assign .active (n 1), .assign .visualScale (n 0),
      .assign .phase (.choose (zero (r .targetActive)) (n 1) (n 0)),
      .assign .speed (n 1600), .assign .turnLimit (n 128),
      .assign .speedLimit (n 1600), .assign .acceleration (n 100)])) noop]

def visualRange : Stmt := .sequence [
  relativeTo Field.pos Field.observerPos, normalizeRelativeFrom (r .modelExponent), .assign .visualScale (r .range)]

def explosion : Stmt := .sequence [
  .assign .visualScale (plus (r .visualScale) (n 1)),
  .branch (.lt (n 64) (r .visualScale)) (.assign .active (n 0)) noop]

private def missileHit : Stmt := .sequence [
  .assign .hit (n 1), .assign .health (minus (r .health) (n 16)),
  .branch (.lt (r .health) (n 1))
    (.sequence [.assign .health (n 0), .assign .targetPhase (n (-1))]) noop,
  .assign .phase (n (-1)),
  -- Native loop immediately revisits this slot once in the explosion branch.
  .assign .visualScale (n 2)]

def missileUpdate : Stmt := .sequence [
  .assign .hit (n 0),
  .branch (positive (r .active))
    (.branch (.eq (r .phase) (n (-1))) explosion
      (.sequence [
        .branch (zero (r .phase))
          (.branch (.or (zero (r .targetActive)) (.eq (r .targetPhase) (n (-1))))
            (.assign .phase (n 1))
            (.sequence [missileGuidance,
              .branch (.lt (n 5) (r .range)) missileHit noop]))
          (.branch (.eq (r .phase) (n 1))
            (.sequence [.assign .pitch (n 0), .assign .yaw (n 0),
              .branch (negative (r .visualScale)) (.assign .active (n 0)) noop]) noop),
        .branch (zero (r .hit)) (.sequence [missileMotion, visualRange]) noop])) noop]

-- Acquisition follows the recovered center-of-view box. Practice targets use
-- model exponent 0; no original model geometry is needed or copied.
def contactProjection : Stmt := .sequence [
  relativeTo Field.targetPos Field.pos, normalizeRelativeFrom (r .modelExponent),
  .assign (temp 1) (directionDot .right), .assign (temp 2) (directionDot .up),
  .assign (temp 3) (directionDot .forward)]

def contactBox : Stmt := .sequence [
  .assign (temp 4) (n 192), .assign (temp 5) (r .range),
  .repeat 64 (.branch (positive (r (temp 5)))
    (.sequence [.assign (temp 4) (.narrow 16 (times (r (temp 4)) (n 2))),
      .assign (temp 5) (minus (r (temp 5)) (n 1))])
    (.branch (negative (r (temp 5)))
      (.sequence [.assign (temp 4) (.shift 1 (r (temp 4))),
        .assign (temp 5) (plus (r (temp 5)) (n 1))]) noop)),
  .assign .allowed (.choose (all [positive (r (temp 3)),
    .lt (neg (r (temp 4))) (r (temp 1)), .lt (r (temp 1)) (r (temp 4)),
    .lt (neg (r (temp 4))) (r (temp 2)), .lt (r (temp 2)) (r (temp 4))]) (n 1) (n 0))]

def contact : Stmt := .sequence [contactProjection, contactBox]

def missileFields : List Field :=
  axes.map .pos ++ [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b)) ++
  [.pitch, .roll, .yaw, .speed, .turnLimit, .speedLimit, .acceleration, .active, .phase, .visualScale]

-- Original 33db, restricted to model exponents 0 and 1 used by supported targets.
-- Broad bounds use signed bits16..47; the narrow box is in the BULLET basis.
def bulletHit : Stmt := .sequence [
  relativeTo Field.targetPos Field.pos,
  .assign (temp 4) (.choose (zero (r .modelExponent)) (n 96) (n 192)),
  .assign .hit (n 0),
  .branch (all (axes.flatMap (fun a => [
    .not (.lt (middle a) (n (-512))), .not (.lt (n 512) (middle a))])))
    (.sequence [
      .assign (temp 1) (directionDot .right), .assign (temp 2) (directionDot .up),
      .assign (temp 3) (directionDot .forward),
      .assign .hit (.choose (all [
        .not (.lt (r (temp 3)) (n (-512))), .not (.lt (n 512) (r (temp 3))),
        .not (.lt (r (temp 1)) (neg (r (temp 4)))), .not (.lt (r (temp 4)) (r (temp 1))),
        .not (.lt (r (temp 2)) (neg (r (temp 4)))), .not (.lt (r (temp 4)) (r (temp 2)))]) (n 1) (n 0))]) noop]

def gunDamage : Stmt := .sequence [
  .assign .health (minus (r .health) (n 1)),
  .branch (.lt (r .health) (n 1)) (.assign .targetPhase (n (-1))) noop]

end NetWarsIR.Spatial
