import NetWarsIR.Enemy

/- Model-0 type-2 body contact and normal-keyboard tumble reconstruction.
   Original 082c/64fa/3560/1f3e; see spec/spatial-collisions.md. -/
namespace NetWarsIR.Spatial

def collisionFields : List Field :=
  [.immunity, .controlLock, .effectTicks, .spinPitch, .spinRoll, .spinYaw, .rng]

def impactVectors : List (List Int) := [
  [0, 0, 4194304], [0, 0, -4194304], [0, 4194304, 0], [0, -4194304, 0]]

-- Native warning texts share the 2b82 display countdown with impact feedback.
def shortNotice : Stmt := .assign .effectTicks (n 16)
def pickupNotice : Stmt := .assign .effectTicks (n 32)

-- Main-loop decrements run before the controller, not after an impact.
def collisionBegin : Stmt := .sequence ([Field.immunity, .controlLock].map (fun f =>
  .branch (positive (r f)) (.assign f (minus (r f) (n 1))) noop))
def collisionEnd : Stmt :=
  .branch (positive (r .effectTicks)) (.assign .effectTicks (minus (r .effectTicks) (n 1))) noop

private def decay (f : Field) : Stmt := .sequence [
  .branch (positive (r f)) (.assign f (minus (r f) (n 1))) noop,
  .branch (negative (r f)) (.assign f (plus (r f) (n 1))) noop]

-- Each draw advances the 32-bit source RNG (zero therefore advances to 1).
-- The handler selects the top bit of the resulting 15-bit random value.
private def spinDraw (out : Field) : Stmt := .sequence [
  .assign .rng (.low 32 (plus (times (r .rng) (n 22695477)) (n 1))),
  .assign out (minus (times (.low 1 (.shift 30 (r .rng))) (n 96)) (n 48))]

def playerImpact : Stmt := .sequence ([
  .assign .immunity (n 8), .assign .controlLock (n 48), .assign .effectTicks (n 48),
  spinDraw .spinPitch, spinDraw .spinRoll, .assign .spinYaw (n 0)] ++
  axes.map (fun a => .assign (.vel a) (r (.impactVel a))))

-- Same normal input contract as flight. No alternative mouse/joystick mode.
-- Positive lock forces decaying rates. Nonzero lock skips velocity correction;
-- these tests deliberately differ for a negative raw counter.
def pilotOrientation : Stmt := .sequence [
  .assign .fired (n 0), flightRates,
  .branch (positive (r .controlLock))
    (.sequence [decay .spinPitch, decay .spinRoll, decay .spinYaw,
      .assign .pitch (r .spinPitch), .assign .yaw (r .spinYaw)]) noop,
  flightPitch,
  .branch (all [positive (r .controlLock), .not (zero (r .spinRoll))])
    (.sequence [rotate .right .up .spinRoll, cross .forward .right .up]) noop,
  flightYaw]

def pilotFlight : Stmt := .sequence [
  pilotOrientation, flightActions,
  .branch (zero (r .controlLock)) flightCorrection noop,
  integrate]

def poweredPilotFlight : Stmt := .sequence [
  pilotOrientation, flightActions,
  .branch (zero (r .controlLock)) flightBoostCorrection noop,
  integrate]

-- 1f3e continues keyboard attitude and tumble after shields reach zero, but
-- skips weapons, throttle, velocity correction and position integration.
def deadPilotFlight : Stmt := pilotOrientation

-- Mouse position is the DOS cursor's logical 640x350 coordinate. 1f3e
-- subtracts the screen center, adds four with 16-bit wrap, then shifts;
-- near the center it applies a small asymmetric dead zone.
def mouseRates : Stmt := .sequence [
  .assign .pitch (.shift 2 (.narrow 16 (plus (minus (r (.impactVel .y)) (n 175)) (n 4)))),
  .assign .yaw (.shift 3 (.narrow 16 (plus (minus (r (.impactVel .x)) (n 320)) (n 4)))),
  .branch (negative (r .pitch)) (.assign .pitch (plus (r .pitch) (n 1))) noop,
  .branch (negative (r .yaw)) (.assign .yaw (plus (r .yaw) (n 1))) noop,
  .branch (zero (r .yaw)) (.sequence [
    .branch (.lt (n 320) (r (.impactVel .x))) (.assign .yaw (n 1)) noop,
    .branch (.lt (r (.impactVel .x)) (n 312)) (.assign .yaw (n (-1))) noop]) noop,
  .branch (zero (r .pitch)) (.sequence [
    .branch (.lt (n 175) (r (.impactVel .y))) (.assign .pitch (n 1)) noop,
    .branch (.lt (r (.impactVel .y)) (n 167)) (.assign .pitch (n (-1))) noop]) noop]

-- The installed mouse callback mirrors y only in reverse mode outside menus.
-- 3bcb=1 marks the menu path, which preserves raw device coordinates.
def mouseCallbackY : Stmt := .assign .pitch
  (.choose (all [.not (zero (r .targetActive)), .not (.eq (r .targetPhase) (n 1))])
    (.narrow 16 (minus (n 350) (r (.impactVel .y)))) (r (.impactVel .y)))

-- Unlike keyboard mode, impact spin adds to the mouse's rates.
def mousePilotOrientation : Stmt := .sequence [
  .assign .fired (n 0), mouseRates,
  .branch (positive (r .controlLock))
    (.sequence [decay .spinPitch, decay .spinRoll, decay .spinYaw,
      .assign .pitch (plus (r .pitch) (r .spinPitch)),
      .assign .yaw (plus (r .yaw) (r .spinYaw))]) noop,
  flightPitch,
  .branch (all [positive (r .controlLock), .not (zero (r .spinRoll))])
    (.sequence [rotate .right .up .spinRoll, cross .forward .right .up]) noop,
  flightYaw]

def mousePoweredPilotFlight : Stmt := .sequence [
  mousePilotOrientation, flightActions,
  .branch (zero (r .controlLock)) flightBoostCorrection noop,
  integrate]

def mouseDeadPilotFlight : Stmt := mousePilotOrientation

-- 4761 clears pending acknowledgement while a positive death counter decays.
-- At zero the native game waits for input or exits via its high-score path.
def deathCountdown : Stmt := .sequence [
  .assign .hit (n 0),
  .branch (positive (r .health)) (.assign .health (minus (r .health) (n 1)))
    (.assign .hit (n 1))]

-- Single-player 4761: pending input is cleared during the countdown; after
-- it, score strictly above the lowest high score exits immediately, otherwise
-- acknowledgement exits. The native return restores shields to 32.
-- hit: 0=counting, 1=waiting, 2=high-score exit, 3=acknowledged exit.
def deathResolution : Stmt := .sequence [
  .assign .hit (n 0), .assign .enemyHp (n 0),
  .branch (positive (r .health))
    (.sequence [.assign .health (minus (r .health) (n 1)), .assign .targetActive (n 0)])
    (.branch (.lt (r .scoreDelta) (r .score))
      (.sequence [.assign .hit (n 2), .assign .enemyHp (n 32)])
      (.branch (.not (zero (r .targetActive)))
        (.sequence [.assign .hit (n 3), .assign .enemyHp (n 32), .assign .targetActive (n 0)])
        (.assign .hit (n 1))))]

-- Called after step_fighter computed the model-0 observer-distance scale.
-- A lethal player hit skips playerImpact, but still damages the enemy.
def ramDamage : Stmt := .sequence [
  .assign .hit (n 0),
  .branch (all [.or (.or (.eq (r .enemyActive) (n 1)) (.eq (r .enemyActive) (n 2)))
    (.or (.eq (r .enemyActive) (n 3)) (.eq (r .enemyActive) (n 4))),
    .not (.eq (r .enemyPhase) (n (-1))),
    .lt (n 6) (r .enemyScale), zero (r .immunity), positive (r .health)])
    (.sequence [
      .assign .hit (n 1), .assign .health (minus (r .health) (n 1)),
      .branch (positive (r .health)) playerImpact (.assign .health (n 0)),
      .assign .enemyHp (minus (r .enemyHp) (n 1)),
      .branch (zero (r .enemyHp))
        (.sequence [.assign .enemyPhase (n (-1)), .assign .enemyScale (r .modelExponent)]) noop]) noop]

-- 64fa checks acquisition after ram damage, using the just-written scale
-- even when this same contact killed the NPC. Caller gates on pre-update life.
def fighterContact : Stmt := .sequence [
  contactProjection, .assign .range (r .enemyScale), contactBox]

end NetWarsIR.Spatial
