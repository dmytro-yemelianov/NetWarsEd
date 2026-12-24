import NetWarsIR.Missile

/- Bounded reconstruction of DOS NPCs. See spec/spatial-enemies.md and
   spec/spatial-raiders.md. Ramming/tumble is in Collision.lean. -/
namespace NetWarsIR.Spatial

def fighterHp : Nat := 2
def guardHp : Nat := 4
def typeOneHp : Nat := 2
def typeFourHp : Nat := 8
def playerShields : Nat := 32
def hostileCapacity : Nat := 8
def hostileLifetime : Nat := 24

private def projections : Stmt := .sequence [
  relativeTo Field.observerPos Field.pos, normalizeRelative,
  .assign (temp 1) (directionDot .right), .assign (temp 2) (directionDot .up),
  .assign (temp 3) (directionDot .forward),
  .assign .pitch (n 0), .assign .roll (n 0), .assign .yaw (n 0)]
private def aligned : Expr .condition := all [
  .lt (n (-128)) (r (temp 1)), .lt (r (temp 1)) (n 128),
  .lt (n (-128)) (r (temp 2)), .lt (r (temp 2)) (n 128)]
private def accelerate : Stmt := .branch (.lt (r .speed) (r .speedLimit))
  (.assign .speed (plus (r .speed) (r .acceleration))) noop
private def brake : Stmt := .branch (.lt (n 200) (r .speed))
  (.assign .speed (minus (r .speed) (r .acceleration))) noop
private def turnToward : Stmt := .sequence [
  clampedTurn .pitch (r (temp 2)), clampedTurn .yaw (r (temp 1))]

def fighterApproach : Stmt := .sequence [
  projections, .assign .allowed (n 0),
  .branch (negative (r (temp 3)))
    (.sequence [brake,
      .assign .pitch (.choose (negative (r (temp 2))) (neg (r .turnLimit)) (r .turnLimit))])
    (.branch aligned (.sequence [accelerate, .assign .allowed (n 1)]) turnToward)]

def fighterEvade : Stmt := .sequence [
  projections,
  .branch (.not (positive (r (temp 3))))
    (.sequence [accelerate,
      .branch aligned noop (.sequence [turnToward,
        .assign .pitch (neg (r .pitch)), .assign .yaw (neg (r .yaw))])])
    (.sequence [brake,
      .assign .pitch (.choose (.not (positive (r (temp 2)))) (r .turnLimit) (neg (r .turnLimit)))])]

private def emitHostileShot : Stmt := .sequence (
  [.assign .fired (n 1)] ++ axes.flatMap (fun a => [
    .assign (.shotPos a) (r (.pos a)),
    .assign (.shotVel a) (.scale (r (.basis .forward a)) (n 12))]))

private def fighterDecision : Stmt := .sequence [
  .branch (zero (r .phase))
    (.sequence [fighterApproach,
      .branch (all [.not (zero (r .allowed)), .eq (.low 2 (r .worldTick)) (n 0),
        .not (zero (r .available))]) emitHostileShot noop,
      .branch (.not (.lt (r .visualScale) (n 4))) (.assign .phase (n 1)) noop]) noop,
  -- A chase-to-evade transition executes evasion in this very update.
  .branch (.eq (r .phase) (n 1))
    (.sequence [fighterEvade,
      .branch (.lt (r .visualScale) (n 2)) (.assign .phase (n 0)) noop]) noop]

def fighterInit : Stmt := .sequence [
  .assign .active (n 2), .assign .phase (n 0), .assign .visualScale (n 0),
  .assign .speed (n 700), .assign .speedLimit (n 700),
  .assign .turnLimit (n 24), .assign .acceleration (n 0)]

def guardInit : Stmt := .sequence [
  .assign .active (n 3), .assign .phase (n 0), .assign .visualScale (n 0),
  .assign .speed (n 1100), .assign .speedLimit (n 1100),
  .assign .turnLimit (n 32), .assign .acceleration (n 0)]

-- The normal level setup can change type-1 speed, so it is supplied explicitly.
def typeOneInit : Stmt := .sequence [
  .assign .active (n 1), .assign .phase (n 0), .assign .visualScale (n 0),
  .assign .speed (r .ownerSpeed), .assign .speedLimit (r .ownerSpeed),
  .assign .turnLimit (n 24), .assign .acceleration (n 0)]

def typeFourInit : Stmt := .sequence [
  .assign .active (n 4), .assign .phase (n 0), .assign .visualScale (n 0),
  .assign .speed (n 900), .assign .speedLimit (n 900),
  .assign .turnLimit (n 32), .assign .acceleration (n 0)]

-- 5d86 scans four quota entries starting at cursor, retaining the first
-- positive one. The host supplies the first free slot within the DOS bound.
private def chooseSpawnQuota (probe : Nat) : Stmt := .sequence [
  .assign (temp 0) (.low 2 (if probe == 0 then r .spawnCursor else plus (r .spawnCursor) (n probe))),
  .sequence ((List.finRange 4).map fun i =>
    .branch (all [zero (r .launched), .eq (r (temp 0)) (n i.val),
      positive (r (.spawnQuota i))])
      (.sequence [.assign (.spawnQuota i) (minus (r (.spawnQuota i)) (n 1)),
        .assign .spawnType (n (i.val + 1)), .assign .launched (n 1)]) noop)]

def spawnUpdate : Stmt := .sequence [
  .assign .launched (n 0), .assign .spawnType (n 0),
  .branch (positive (r .available)) (.sequence [
    .sequence ((List.range 4).map chooseSpawnQuota),
    .branch (positive (r .launched)) (.sequence [
      .branch (zero (r .targetActive)) (.assign .spawnType (n 4)) noop,
      .branch (.eq (r .spawnType) (n 1))
        (.sequence [typeOneInit, .assign .health (n typeOneHp)])
        (.branch (.eq (r .spawnType) (n 2))
          (.sequence [fighterInit, .assign .health (n fighterHp)])
          (.branch (.eq (r .spawnType) (n 3))
            (.sequence [guardInit, .assign .health (n guardHp)])
            (.sequence [typeFourInit, .assign .health (n typeFourHp),
              .branch (zero (r .targetActive)) (.assign .phase (n 4)) noop]))),
      .sequence (axes.map fun a => .assign (.pos a) (plus (r (.observerPos a))
        (.scale (.choose (.lt (.low 2 (r .spawnDirection)) (n 2))
          (r (.observerBasis .right a)) (r (.observerBasis .up a)))
          (.choose (zero (.low 1 (r .spawnDirection))) (n 16) (n (-16)))))),
      .assign .spawnCursor (plus (r .spawnCursor) (n 1)),
      .assign .spawnDirection (plus (r .spawnDirection) (n 1))]) noop]) noop]

-- 1bf4..1ce3, after linked-object restoration, before the stage intro screen.
def missionSetup : Stmt := .sequence [
  .assign .spawnLimit (.choose (.lt (r .stage) (n 13)) (n 4)
    (.choose (.lt (n 8) (minus (r .stage) (n 8))) (n 8) (minus (r .stage) (n 8)))),
  .assign .ownerSpeed (.choose (.lt (r .stage) (n 8)) (n 500)
    (.narrow 16 (plus (times (.narrow 16 (minus (r .stage) (n 7))) (n 100)) (n 500)))),
  .branch (.lt (n 1000) (r .ownerSpeed)) (.assign .ownerSpeed (n 1000)) noop,
  .assign (.spawnQuota 0) (n 8),
  .assign (.spawnQuota 1) (times (r .stage) (n 2)),
  .assign (.spawnQuota 2) (.choose (.lt (r .stage) (n 2)) (n 0) (times (minus (r .stage) (n 1)) (n 2))),
  .assign (.spawnQuota 3) (.choose (.lt (r .stage) (n 4)) (n 0) (times (minus (r .stage) (n 3)) (n 2))),
  .assign .spawnRemaining (n 0),
  .sequence ((List.finRange 4).map fun i => .sequence [
    .branch (.lt (n 8) (r (.spawnQuota i))) (.assign (.spawnQuota i) (n 8)) noop,
    .assign .spawnRemaining (plus (r .spawnRemaining) (r (.spawnQuota i)))]),
  .branch (zero (r .targetActive)) (.sequence [
    .assign (.spawnQuota 0) (n 0), .assign (.spawnQuota 1) (n 0),
    .assign (.spawnQuota 2) (n 0), .assign (.spawnQuota 3) (r .spawnRemaining)]) noop,
  .assign .spawnCursor (n 0), .assign .spawnDirection (n 0)]

-- 75d2 steers toward the supplied waypoint. Unlike missile guidance, it does
-- not accelerate or brake and uses a strict 256 alignment band.
def guardWaypoint : Stmt := .sequence [
  relativeTo Field.targetPos Field.pos, normalizeRelative,
  .assign (temp 1) (directionDot .right), .assign (temp 2) (directionDot .up),
  .assign (temp 3) (directionDot .forward),
  .assign .pitch (n 0), .assign .roll (n 0), .assign .yaw (n 0),
  .branch (negative (r (temp 3)))
    (.assign .pitch (.choose (negative (r (temp 2))) (neg (r .turnLimit)) (r .turnLimit)))
    (.branch (all [.lt (n (-256)) (r (temp 1)), .lt (r (temp 1)) (n 256),
      .lt (n (-256)) (r (temp 2)), .lt (r (temp 2)) (n 256)]) noop turnToward)]

private def guardDecision : Stmt :=
  .branch (zero (r .phase))
    (.sequence [guardWaypoint,
      .branch (.lt (r .range) (n 2)) (.assign .speed (r .speedLimit))
        (.branch (positive (r .speed)) (.assign .speed (minus (r .speed) (n 100)))
          (.sequence [.assign .speed (n 0), .assign .phase (n 1)]))])
    (.branch (.eq (r .phase) (n 1))
      (.sequence [fighterApproach,
        .branch (all [.not (zero (r .allowed)), .eq (.low 1 (r .worldTick)) (n 1),
          .not (zero (r .available))]) emitHostileShot noop]) noop)

private def drift : Stmt := .sequence (axes.map (fun a =>
  .assign (.pos a) (plus (r (.pos a)) (.narrow 32 (times (r (.basis .forward a)) (r .speed))))))

-- 7477 turns the NPC away from its linked object; it returns aligned only
-- when the object is behind/on-plane and lies strictly within the 256 band.
def retreatAlignment : Stmt := .sequence [
  relativeTo Field.targetPos Field.pos, normalizeRelative,
  .assign (temp 1) (directionDot .right), .assign (temp 2) (directionDot .up),
  .assign (temp 3) (directionDot .forward), .assign .allowed (n 0),
  .assign .pitch (n 0), .assign .roll (n 0), .assign .yaw (n 0),
  .branch (.not (positive (r (temp 3))))
    (.branch (all [.lt (n (-256)) (r (temp 1)), .lt (r (temp 1)) (n 256),
      .lt (n (-256)) (r (temp 2)), .lt (r (temp 2)) (n 256)])
      (.assign .allowed (n 1))
      (.sequence [turnToward, .assign .pitch (neg (r .pitch)), .assign .yaw (neg (r .yaw))]))
    (.assign .pitch (.choose (negative (r (temp 2))) (r .turnLimit) (neg (r .turnLimit))))]

private def claimLinked (nextPhase : Int) : Stmt :=
  .branch (all [positive (r .targetActive), zero (r .targetPhase)])
    (.sequence [.assign .hit (n 1), .assign .targetPhase (n 1), .assign .phase (n nextPhase)])
    (.assign .phase (n 0))

private def tryHostileMissile : Stmt :=
  .branch (.not (zero (r .available))) (.assign .launched (n 1)) noop

private def typeOneDecision : Stmt :=
  .branch (zero (r .phase))
    (.sequence [fighterApproach,
      .branch (all [.not (zero (r .allowed)), .lt (n 1) (r .visualScale)])
        (.sequence [tryHostileMissile,
          .branch (.not (zero (r .launched))) (.assign .phase (n 1)) noop]) noop,
      .branch (.lt (n 3) (r .visualScale)) (.assign .phase (n 1)) noop])
    (.branch (.eq (r .phase) (n 1))
      (.sequence [fighterEvade,
        .branch (.lt (r .visualScale) (n 2)) (claimLinked 2) noop])
      (.branch (.eq (r .phase) (n 2))
        (.branch (.eq (r .targetPhase) (n (-1))) (.assign .phase (n 0))
          (.sequence [missileGuidance,
            .branch (all [.lt (n 2) (r .range), .lt (n 200) (r .speed)])
              (.assign .speed (minus (r .speed) (n 50))) noop,
            .branch (.lt (n 5) (r .range))
              (.sequence [.assign .speed (n 0), .assign .phase (n 3), .assign .targetPhase (n 2)]) noop]))
        (.branch (.eq (r .phase) (n 3))
          (.branch (.eq (r .targetPhase) (n (-1))) (.assign .phase (n 0))
            (.sequence [retreatAlignment,
              .branch (.not (zero (r .allowed))) (.assign .phase (n 4)) noop]))
          (.branch (.eq (r .phase) (n 4))
            (.branch (.eq (r .targetPhase) (n (-1))) (.assign .phase (n 0))
              (.sequence [
                .branch (.lt (r .speed) (r .speedLimit)) (.assign .speed (plus (r .speed) (n 50))) noop,
                .assign .pitch (n 0), .assign .yaw (n 0),
                .branch (negative (r .visualScale))
                  (.sequence [.assign .active (n 0), .assign .targetActive (n 0), .assign .removed (n 1)]) noop])) noop))))

private def typeFourDecision : Stmt :=
  .branch (zero (r .phase))
    (.sequence [fighterApproach,
      .branch (.not (zero (r .allowed)))
        (.sequence [tryHostileMissile, .assign .phase (n 1)]) noop,
      .branch (.lt (n 4) (r .visualScale)) (.assign .phase (n 1)) noop])
    (.branch (.eq (r .phase) (n 1))
      (.sequence [fighterEvade, .branch (.lt (r .visualScale) (n 1)) (.assign .phase (n 2)) noop])
      (.branch (.eq (r .phase) (n 2)) (claimLinked 3)
        (.branch (.eq (r .phase) (n 3))
          (.branch (.eq (r .targetPhase) (n (-1))) (.assign .phase (n 0))
            (.sequence [missileGuidance,
              .branch (all [.lt (n 2) (r .range), .lt (n 200) (r .speed)])
                (.assign .speed (minus (r .speed) (n 100))) noop,
              .branch (.lt (n 5) (r .range))
                (.sequence [.assign .speed (n 0), .assign .phase (n 4),
                  .assign .targetPhase (n (-1)), .assign .removed (n 1)]) noop]))
          (.branch (.eq (r .phase) (n 4))
            (.sequence [.assign .acceleration (n 50), fighterApproach,
              .branch (all [.not (zero (r .allowed)), .not (zero (r .shotAvailable))]) emitHostileShot noop]) noop))))

-- A caller supplies the first eligible linked object when acquiring, or the
-- previously bound one in later phases. Event fields describe pool mutations.
def raiderUpdate : Stmt := .sequence [
  .assign .fired (n 0), .assign .launched (n 0), .assign .hit (n 0), .assign .removed (n 0),
  .branch (.or (.eq (r .active) (n 1)) (.eq (r .active) (n 4)))
    (.branch (.eq (r .phase) (n (-1))) (.sequence [drift, explosion])
      (.sequence [
        .branch (.eq (r .active) (n 1)) typeOneDecision typeFourDecision,
        missileMotion, visualRange])) noop]

def fighterUpdate : Stmt := .sequence [
  .assign .fired (n 0),
  .branch (.eq (r .active) (n 2))
    (.branch (.eq (r .phase) (n (-1))) (.sequence [drift, explosion])
      (.sequence [fighterDecision, missileMotion, visualRange])) noop]

def guardUpdate : Stmt := .sequence [
  .assign .fired (n 0),
  .branch (.eq (r .active) (n 3))
    (.branch (.eq (r .phase) (n (-1))) (.sequence [drift, explosion])
      (.sequence [guardDecision, missileMotion, visualRange])) noop]

def enemyUpdate : Stmt :=
  .branch (.eq (r .active) (n 3)) guardUpdate fighterUpdate

-- 5efb chooses variant from the firing NPC's type. The caller supplies an
-- actually free slot and copies position/basis before running this initializer.
def hostileMissileLaunch : Stmt := .sequence [
  .assign .launched (n 0),
  .branch (.not (zero (r .available)))
    (.sequence [
      .assign .launched (n 1),
      .assign .active (.choose (.eq (r .targetActive) (n 1)) (n 1) (n 2)),
      .assign .phase (n 0), .assign .visualScale (n 0),
      .assign .speed (n 1600), .assign .speedLimit (n 1600),
      .assign .turnLimit (.choose (.eq (r .active) (n 1)) (n 8) (n 32)),
      .assign .acceleration (.choose (.eq (r .active) (n 1)) (n 0) (n 50))]) noop]

-- 6653 homes via the NPC approach helper, then moves before contact. Variant 1
-- retires when the observer range becomes negative; variant 2 does not.
def hostileMissileUpdate : Stmt := .sequence [
  .assign .hit (n 0),
  .branch (positive (r .active))
    (.branch (.eq (r .phase) (n (-1))) explosion
      (.sequence [fighterApproach, missileMotion, visualRange,
        .branch (all [negative (r .visualScale), .eq (r .active) (n 1)])
          (.assign .active (n 0)) noop,
        .branch (all [.lt (n 5) (r .visualScale), positive (r .health)])
          (.sequence [.assign .hit (n 1), .assign .health (minus (r .health) (n 1)),
            .assign .phase (n (-1)), .assign .visualScale (n 0)]) noop])) noop]

-- Six initial home positions from the original 31e8/31f4/3200 tables,
-- transformed by the canonical initial basis. Other phases need a linked owner.
def linkedPositions : List (List Int) := [
  [-65536000, 0, 0], [0, 0, -65536000], [65536000, 0, 0],
  [0, 0, 65536000], [0, -65536000, 0], [0, 65536000, 0]]

def linkedInit : Stmt := .sequence ([
  .assign .active (n 1), .assign .phase (n 0), .assign .visualScale (n 0),
  .assign .turnLimit (n 128), .assign .speed (n 0), .assign .acceleration (n 0)] ++
  axes.map (fun a => .assign (.pos a) (r (.targetPos a))))

-- 786e phase 0: stationary spin, then common rotation/range processing.
def linkedIdle : Stmt :=
  .branch (.and (.not (zero (r .active))) (zero (r .phase)))
    (.sequence [.assign .pitch (n 32), .assign .roll (n 32), .assign .yaw (n 0),
      .assign .speed (n 0), missileMotion, visualRange]) noop

-- Original 786e branches once on the starting phase. Phase 2 still homes
-- toward a destroyed owner on the transition update before entering phase 3.
def linkedUpdate : Stmt :=
  .branch (.not (zero (r .active)))
    (.branch (.eq (r .phase) (n (-1)))
      (.sequence [.assign .visualScale (plus (r .visualScale) (n 1)),
        .branch (.not (.lt (r .visualScale) (n 64))) (.assign .active (n 0)) noop])
      (.sequence [
        .branch (zero (r .phase))
          (.sequence [.assign .pitch (n 32), .assign .roll (n 32),
            .assign .yaw (n 0), .assign .speed (n 0)])
          (.branch (.eq (r .phase) (n 1))
            (.branch (.eq (r .targetPhase) (n (-1))) (.assign .phase (n 0)) noop)
            (.branch (.eq (r .phase) (n 2))
              (.sequence [
                .branch (.eq (r .targetPhase) (n (-1))) (.assign .phase (n 3)) noop,
                missileGuidance, .assign .speed (r .ownerSpeed)])
              (.branch (.eq (r .phase) (n 3))
                (.sequence [guardWaypoint, .assign .speed (n 200),
                  .branch (.lt (n 6) (r .range))
                    (.sequence [.assign .phase (n 0), .assign .speed (n 0)]) noop]) noop))),
        missileMotion, visualRange])) noop

-- Original 79c6 uses its wider local bound on RIGHT, not the forward axis.
-- Preserve that observable asymmetry instead of substituting the gun box.
def hostileContact : Stmt := .sequence [
  relativeTo Field.targetPos Field.pos, .assign .hit (n 0),
  .branch (all (axes.flatMap (fun a => [
    .not (.lt (middle a) (n (-1024))), .not (.lt (n 1024) (middle a))])))
    (.sequence [
      .assign (temp 1) (directionDot .right), .assign (temp 2) (directionDot .up),
      .assign (temp 3) (directionDot .forward),
      .assign .hit (.choose (all [
        .not (.lt (r (temp 1)) (n (-1024))), .not (.lt (n 1024) (r (temp 1))),
        .not (.lt (r (temp 2)) (n (-256))), .not (.lt (n 256) (r (temp 2))),
        .not (.lt (r (temp 3)) (n (-256))), .not (.lt (n 256) (r (temp 3)))]) (n 1) (n 0))]) noop]

def hostileUpdate : Stmt := .sequence [
  .assign .hit (n 0),
  .branch (.not (zero (r .gate)))
    (.sequence ([.assign .gate (minus (r .gate) (n 1))] ++
      axes.map (fun a => .assign (.pos a) (plus (r (.pos a)) (.scale (r (.basis .forward a)) (n 12)))) ++ [
      .branch (.not (zero (r .health)))
        (.sequence [hostileContact,
          .branch (.not (zero (r .hit)))
            (.sequence [.assign .gate (n 0), .assign .health (minus (r .health) (n 1))]) noop]) noop])) noop]

end NetWarsIR.Spatial
