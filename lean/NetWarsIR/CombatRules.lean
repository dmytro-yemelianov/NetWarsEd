import NetWarsIR.Combat

namespace NetWarsIR.Combat

private def sh (i : SIndex sd pd) (f : ShipField t) : Expr sd pd t := .read (.ship i f)
private def pj (i : PIndex pd) (f : ProjField t) : Expr sd pd t := .read (.projectile i f)

private def validate : Stmt 1 0 :=
  let s : SIndex 1 0 := .bound 0
  block [
    .require (.and (.le (.int (-maxTurn)) (.turn s)) (.le (.turn s) (.int maxTurn))) .invalidTurn,
    .require (.and (.le (.int 0) (.thrust s)) (.le (.thrust s) (.int maxThrust))) .invalidThrust]

private def motion : Stmt 1 0 :=
  let s : SIndex 1 0 := .bound 0
  .branch (sh s .alive) (block [
    .assign (.ship s .heading) (.rotate (sh s .heading) (.turn s)),
    .branch (.brake s) (block [
      .assign (.ship s .vx) (.damp (sh s .vx) (.int brakeRetention)),
      .assign (.ship s .vy) (.damp (sh s .vy) (.int brakeRetention))]) (block [
      .assign (.ship s .vx) (.add (sh s .vx) (.fixedMul (.mul (.thrust s) (.int thrustScale)) (.cos (sh s .heading)))),
      .assign (.ship s .vy) (.add (sh s .vy) (.fixedMul (.mul (.thrust s) (.int thrustScale)) (.sin (sh s .heading))))]),
    .assignPair (.ship s .vx) (.ship s .vy)
      (.cap (sh s .vx) (sh s .vy) (.int maxSpeed))
      (.cap (sh s .vy) (sh s .vx) (.int maxSpeed)),
    .assign (.ship s .x) (.wrap (.add (sh s .x) (sh s .vx))),
    .assign (.ship s .y) (.wrap (.add (sh s .y) (sh s .vy)))]) .skip

private def allocate : Stmt 1 1 :=
  let s : SIndex 1 1 := .bound 0
  let p : PIndex 1 := .bound 0
  .branch (.and (.not (pj p .alive)) (.and (.canIncrement (pj p .generation)) (.zero (sh s .cooldown))))
    (block [
      .assign (.projectile p .alive) (.bool true),
      .assign (.projectile p .generation) (.increment (pj p .generation)),
      .assign (.projectile p .x) (sh s .x), .assign (.projectile p .y) (sh s .y),
      .assign (.projectile p .vx) (.add (sh s .vx) (.fixedMul (.int projectileSpeed) (.cos (sh s .heading)))),
      .assign (.projectile p .vy) (.add (sh s .vy) (.fixedMul (.int projectileSpeed) (.sin (sh s .heading)))),
      .assign (.projectile p .ttl) (.word bulletAge),
      .assign (.projectile p .ownerSlot) (.slot s),
      .assign (.projectile p .ownerGeneration) (sh s .generation),
      .assign (.ship s .cooldown) (.word fireInterval),
      .emit (.spawned s p)]) .skip

private def weapons : Stmt 1 0 :=
  let s : SIndex 1 0 := .bound 0
  .branch (sh s .alive) (block [
    .assign (.ship s .cooldown) (.dec (sh s .cooldown)),
    .branch (.fire s)
      (.branch (.zero (sh s .cooldown))
        (block [.forProjectiles allocate,
          .branch (.zero (sh s .cooldown)) (.emit (.noCapacity s)) .skip])
        (.emit (.cooldown s))) .skip]) .skip

private def flight : Stmt 0 1 :=
  let p : PIndex 1 := .bound 0
  .branch (pj p .alive) (block [
    .assign (.projectile p .x) (.wrap (.add (pj p .x) (pj p .vx))),
    .assign (.projectile p .y) (.wrap (.add (pj p .y) (pj p .vy))),
    .assign (.projectile p .ttl) (.dec (pj p .ttl)),
    .branch (.zero (pj p .ttl)) (block [
      .assign (.projectile p .alive) (.bool false), .emit (.expired p)]) .skip]) .skip

private def collision : Stmt 1 1 :=
  let s : SIndex 1 1 := .bound 0
  let p : PIndex 1 := .bound 0
  let owner : SIndex 1 1 := .owner p
  let dx := Expr.wrap (.sub (pj p .x) (sh s .x))
  let dy := Expr.wrap (.sub (pj p .y) (sh s .y))
  let distance := Expr.add (.fixedMul dx dx) (.fixedMul dy dy)
  let radius := Expr.add (.int shipRadius) (.int projectileRadius)
  let reach := Expr.fixedMul radius radius
  let isOwner := Expr.and (.eqSlot (.slot s) (pj p .ownerSlot))
    (.eq32 (sh s .generation) (pj p .ownerGeneration))
  .branch (.and (pj p .alive) (.and (sh s .alive) (.and (.not isOwner) (.le distance reach))))
    (block [
      -- Marking the projectile dead makes later target slots ineligible.
      .assign (.projectile p .alive) (.bool false), .emit (.hit p s),
      .assign (.ship s .hp) (.sub (sh s .hp) (.int 1)),
      .branch (.le (sh s .hp) (.int 0)) (block [
        .assign (.ship s .alive) (.bool false), .emit (.destroyed s),
        .branch (.not (.eqSlot (.slot s) (.slot owner))) (block [
          .assign (.score owner) (.add (.read (.score owner)) (.int 1)),
          .emit (.score owner)]) .skip]) .skip]) .skip

-- Production battle rules: validated, transactional and deterministic by slot.
def combat : Stmt 0 0 := block [
  .forShips validate, .forShips motion, .forShips weapons,
  .forProjectiles flight, .forProjectiles (.forShips collision),
  .assign .tick (.increment (.read .tick))]

-- Identity allocation is also an IR program. MAX generations retire the slot;
-- they never wrap and therefore never resurrect a stale handle.
def spawn : Stmt 1 0 :=
  let s : SIndex 1 0 := .bound 0
  block [
    .require (.not (sh s .alive)) .occupied,
    .require (.canIncrement (sh s .generation)) .generationExhausted,
    .assign (.ship s .generation) (.increment (sh s .generation)),
    .assign (.ship s .alive) (.bool true),
    .assign (.ship s .x) (.wrap .spawnX), .assign (.ship s .y) (.wrap .spawnY),
    .assign (.ship s .vx) (.int 0), .assign (.ship s .vy) (.int 0),
    .assign (.ship s .heading) .spawnHeading,
    .assign (.ship s .cooldown) (.word 0), .assign (.ship s .hp) (.int initialHp)]

def executeSpawn (state : State) (slot : Fin shipCapacity) (pos : Vec2) (heading : UInt16) :=
  spawn.exec { pos, heading } ((fun _ => slot), Fin.elim0) { state }

end NetWarsIR.Combat
