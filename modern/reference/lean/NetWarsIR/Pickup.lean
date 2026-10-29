import NetWarsIR.Collision

namespace NetWarsIR.Spatial

private def pickupRandom (a : Axis) : Stmt := .sequence [
  .assign .rng (.low 32 (plus (times (r .rng) (n 22695477)) (n 1))),
  .assign (.pos a) (times (minus (.shift 15 (times (.low 15 (.shift 16 (r .rng))) (n 20000))) (n 10000)) (n 65536))]

-- 6c79: only a free pickup slot consumes RNG and advances the cycle.
def pickupSpawn : Stmt := .sequence [
  .assign .launched (n 0),
  .branch (zero (r .active)) (.sequence [
    .assign .pickupCycle (plus (r .pickupCycle) (n 1)),
    .sequence (axes.map pickupRandom),
    .assign .active (.choose (.eq (.low 2 (r .pickupCycle)) (n 0)) (n 2)
      (.choose (.eq (.low 2 (r .pickupCycle)) (n 1)) (n 3)
        (.choose (.eq (.low 2 (r .pickupCycle)) (n 2)) (n 4) (n 1)))),
    .assign .launched (n 1)]) noop]

private def cappedAdd (field : Field) (delta limit : Int) : Stmt := .sequence [
  .assign field (plus (r field) (n delta)),
  .branch (.lt (n limit) (r field)) (.assign field (n limit)) noop]

def pickupReward : Stmt := .sequence [
  .branch (.eq (r .active) (n 1)) (cappedAdd .health 8 32) noop,
  .branch (.eq (r .active) (n 2)) (cappedAdd .ammo 3 32) noop,
  .branch (.eq (r .active) (n 3)) (cappedAdd .boost 1024 4096) noop,
  .branch (.eq (r .active) (n 4)) (cappedAdd .gunPower 64 256) noop]

-- A gun charge is consumed only when the new shot gets an actual slot.
def consumeGunCharge : Stmt :=
  .branch (positive (r .gunPower)) (.assign .gunPower (minus (r .gunPower) (n 1))) noop

-- The DOS hit routine consults the current global gun counter, not a flag
-- captured when that particular projectile was created.
def poweredGunDamage : Stmt := .sequence [
  .assign .health (minus (r .health) (n 1)),
  .branch (positive (r .gunPower)) (.assign .health (minus (r .health) (n 1))) noop,
  .branch (.lt (r .health) (n 1)) (.assign .targetPhase (n (-1))) noop]

-- 6e6a normal-mode path. Rendering itself is not modeled; input model
-- exponent is zero for all four normal-mode pickup models.
def pickupUpdate : Stmt := .sequence [
  .assign .hit (n 0),
  .branch (.not (zero (r .active)))
    (.branch (negative (r .active))
      (.sequence [.assign .visualScale (plus (r .visualScale) (n 1)),
        .branch (.lt (n 64) (r .visualScale))
          (.sequence [.assign .active (n 0), .assign .visualScale (n 0)]) noop])
      (.sequence [
        .assign (temp 5) (n 32), rotate .forward .right (temp 5), cross .up .forward .right,
        visualRange,
        .branch (.lt (r .visualScale) (n (-1))) (.assign .active (n 0)) noop,
        .branch (all [.lt (n 6) (r .visualScale), zero (r .immunity), positive (r .available)])
          (.sequence [pickupReward, .assign .active (n 0), .assign .hit (n 1)]) noop])) noop]

end NetWarsIR.Spatial
