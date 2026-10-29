import NetWarsIR.Enemy
import NetWarsIR.Star
import NetWarsIR.ModelProjection
import NetWarsIR.Pickup
import NetWarsIR.Mission

namespace NetWarsIR.Spatial

private def parseFields (fields : List Field) (tokens : List String) : Except String Machine := do
  if fields.length != tokens.length then throw "enemy wire field count mismatch"
  let mut s := initial
  for f in fields, token in tokens do
    let some value := token.toInt? | throw "invalid enemy integer"
    if wrap f.bits value != value then throw "enemy integer outside declared width"
    if f == .worldTick && (value < 0 || value > 65535) then throw "enemy tick outside u16"
    s := s.set! f.index value
  pure s
private def words (s : Machine) (fields : List Field) :=
  String.intercalate " " (fields.map (fun f => toString s[f.index]!))

def processFighter (tokens : List String) (live : Bool := false) : Except String String := do
  let s ← parseFields (missileFields ++ axes.map .observerPos ++ [.worldTick, .available]) tokens
  let s := s.set! Field.modelExponent.index (if live then 1 else 0)
  let out := fighterUpdate.eval s (fun _ => false)
  let header :=  words out (missileFields ++ [.fired])
  if out[Field.fired.index]! == 0 then
    pure (header ++ " " ++ String.intercalate " " (List.replicate 15 "0"))
  else
    let shotBasis := [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b))
    pure (header ++ " " ++ words out (axes.map .shotPos) ++ " " ++ words s shotBasis ++
      " " ++ words out (axes.map .shotVel))

def processGuard (tokens : List String) (live : Bool := false) : Except String String := do
  let s ← parseFields (missileFields ++ axes.map .observerPos ++ [.worldTick, .available] ++
    axes.map .targetPos) tokens
  let s := s.set! Field.modelExponent.index (if live then 1 else 0)
  let out := guardUpdate.eval s (fun _ => false)
  let header := words out (missileFields ++ [.fired])
  if out[Field.fired.index]! == 0 then
    pure (header ++ " " ++ String.intercalate " " (List.replicate 15 "0"))
  else
    let shotBasis := [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b))
    pure (header ++ " " ++ words out (axes.map .shotPos) ++ " " ++ words s shotBasis ++
      " " ++ words out (axes.map .shotVel))

def processHostile (tokens : List String) : Except String String := do
  let shape := axes.map .pos ++ [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b)) ++ [.gate]
  let s ← parseFields (shape ++ axes.map .targetPos ++ [.health]) tokens
  pure (words (hostileUpdate.eval s (fun _ => false)) (shape ++ [.health, .hit]))

def processHostileMissile (tokens : List String) : Except String String := do
  let s ← parseFields (missileFields ++ axes.map .observerPos ++ [.health]) tokens
  pure (words (hostileMissileUpdate.eval s (fun _ => false)) (missileFields ++ [.health, .hit]))

def processHostileLaunch (tokens : List String) : Except String String := do
  if tokens.length != 45 then throw "hostile launch expects slot22, source22, available"
  let slot ← parseFields missileFields (tokens.take 22)
  let source ← parseFields missileFields ((tokens.drop 22).take 22)
  if source[Field.active.index]! != 1 && source[Field.active.index]! != 4 then
    throw "hostile missile source must be type 1 or 4"
  let available ← parseFields [.available] (tokens.drop 44)
  let mut next := slot
  for f in axes.map Field.pos ++ [Basis.forward, .right, .up].flatMap (fun b => axes.map (Field.basis b)) do
    next := next.set! f.index source[f.index]!
  next := next.set! Field.targetActive.index source[Field.active.index]!
  next := next.set! Field.available.index available[Field.available.index]!
  let out := hostileMissileLaunch.eval next (fun _ => false)
  if out[Field.launched.index]! == 0 then
    pure ("0 " ++ String.intercalate " " (List.replicate 22 "0"))
  else pure (words out (.launched :: missileFields))

def processLinked (tokens : List String) (live : Bool := false) : Except String String := do
  if tokens.length != 50 then throw "linked expects object22, home3, owner22, observer3"
  let owner ← parseFields missileFields ((tokens.drop 25).take 22)
  let body ← parseFields missileFields (tokens.take 22)
  let point := if body[Field.phase.index]! == 3 then (tokens.drop 22).take 3
    else (tokens.drop 25).take 3
  let s ← parseFields (missileFields ++ axes.map .targetPos ++ [.targetPhase, .ownerSpeed] ++
    axes.map .observerPos) (tokens.take 22 ++ point ++
      [toString owner[Field.phase.index]!, toString owner[Field.speed.index]!] ++ tokens.drop 47)
  let s := s.set! Field.modelExponent.index (if live then 1 else 0)
  pure (words (linkedUpdate.eval s (fun _ => false)) missileFields)

def processRaider (tokens : List String) (live : Bool := false) : Except String String := do
  if tokens.length != 49 then throw "raider expects NPC22, player3, object22, missile-slot and bullet-slot"
  let body ← parseFields missileFields (tokens.take 22)
  let linked ← parseFields missileFields ((tokens.drop 25).take 22)
  let s ← parseFields (missileFields ++ axes.map .observerPos ++ axes.map .targetPos ++
    [.targetActive, .targetPhase, .available, .shotAvailable])
    (tokens.take 25 ++ (tokens.drop 25).take 3 ++
      [toString linked[Field.active.index]!, toString linked[Field.phase.index]!] ++ tokens.drop 47)
  let s := s.set! Field.modelExponent.index (if live then 1 else 0)
  let out := raiderUpdate.eval s (fun _ => false)
  let updated := (linked.set! Field.active.index out[Field.targetActive.index]!).set!
    Field.phase.index out[Field.targetPhase.index]!
  let header := words out missileFields ++ " " ++ words updated missileFields ++ " " ++
    words out [.hit, .removed, .launched, .fired]
  if out[Field.fired.index]! == 0 then
    pure (header ++ " " ++ String.intercalate " " (List.replicate 15 "0"))
  else
    let shotBasis := [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b))
    pure (header ++ " " ++ words out (axes.map .shotPos) ++ " " ++ words body shotBasis ++
      " " ++ words out (axes.map .shotVel))

def processNpcSpawn (tokens : List String) : Except String String := do
  let shape := missileFields ++ axes.map .observerPos ++
    [Basis.forward, .right, .up].flatMap (fun b => axes.map (Field.observerBasis b)) ++
    (List.finRange 4).map Field.spawnQuota ++
    [.spawnCursor, .spawnDirection, .targetActive, .available, .health, .ownerSpeed]
  let s ← parseFields shape tokens
  let out := spawnUpdate.eval s (fun _ => false)
  pure (words out (missileFields ++ (List.finRange 4).map Field.spawnQuota ++
    [.spawnCursor, .spawnDirection, .health, .launched]))

def processMissionSetup (tokens : List String) : Except String String := do
  let s ← parseFields [.stage, .targetActive] tokens
  let out := missionSetup.eval s (fun _ => false)
  pure (words out ((List.finRange 4).map Field.spawnQuota ++
    [.spawnRemaining, .spawnLimit, .ownerSpeed, .spawnCursor, .spawnDirection]))

def processStar (tokens : List String) : Except String String := do
  let shape := [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b)) ++
    axes.map .starDirection
  let s ← parseFields shape tokens
  let out := starProjection.eval s (fun _ => false)
  pure (words out [.hit, .shotPos .x, .shotPos .y])

def processFaceWinding (tokens : List String) : Except String String := do
  let s ← parseFields (axes.map .targetPos ++ axes.map .observerPos) tokens
  pure (words (faceWinding.eval s (fun _ => false)) [.hit])

def processProjectileProjection (tokens : List String) : Except String String := do
  let shape := axes.map .pos ++ [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b)) ++
    axes.map .targetPos ++ [.targetActive]
  let s ← parseFields shape tokens
  let out := projectileProjection.eval s (fun _ => false)
  if out[Field.hit.index]! == 0 then
    pure "0 0 0 0 0 0 0 0"
  else
    pure (words out [.hit, .health, .ammo, .shotPos .x, .shotPos .y,
      .shotVel .x, .shotVel .y, .shotVel .z])

def processExplosionProjection (tokens : List String) : Except String String := do
  let shape := axes.map .pos ++ [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b)) ++
    axes.map .targetPos ++ [.targetActive, .targetPhase] ++ axes.map .starDirection
  let s ← parseFields shape tokens
  let view := explosionView.eval s (fun _ => false)
  if view[Field.hit.index]! == 0 then
    pure "0 0 0 0 0 0"
  else
    let mut fragment := view
    for a in axes do
      fragment := fragment.set! (Field.targetPos a).index view[(Field.shotPos a).index]!
    fragment := fragment.set! Field.health.index view[(Field.shotVel .x).index]!
    let out := explosionFragment.eval fragment (fun _ => false)
    if out[Field.hit.index]! == 0 then
      pure "0 0 0 0 0 0"
    else
      pure (words out [.hit, .ammo, .shotPos .x, .shotPos .y, .shotVel .x, .shotVel .y])

def processModelProjection (tokens : List String) : Except String String := do
  let shape := axes.map .pos ++ [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b)) ++
    axes.map .targetPos ++ [Basis.forward, .right, .up].flatMap (fun b => axes.map (.observerBasis b)) ++
    [.modelExponent] ++ axes.map .starDirection
  let s ← parseFields shape tokens
  let view := modelView.eval s (fun _ => false)
  let header := words view [.hit, .range, temp 1, temp 2, temp 3, .targetActive, .health]
  if view[Field.hit.index]! != 2 then
    pure (header ++ " 0 0 0 0 0")
  else
    let mut vertex := view
    for a in axes do
      vertex := vertex.set! (Field.targetPos a).index view[(Field.shotPos a).index]!
      vertex := vertex.set! (Field.observerPos a).index view[(Field.shotVel a).index]!
      vertex := vertex.set! (Field.relative a).index view[(Field.impactVel a).index]!
    for (a, field) in [(Axis.x, temp 1), (.y, temp 2), (.z, temp 3)] do
      vertex := vertex.set! (Field.impactVel a).index view[field.index]!
      vertex := vertex.set! (Field.shotPos a).index 0
    let out := modelVertex.eval vertex (fun _ => false)
    pure (header ++ " " ++ words out [.hit, .shotPos .x, .shotPos .y, .shotPos .z, .shotVel .x])

def processPickupSpawn (tokens : List String) : Except String String := do
  let s ← parseFields (missileFields ++ [.pickupCycle, .rng]) tokens
  if s[Field.rng.index]! < 0 || s[Field.rng.index]! > 4294967295 then throw "rng outside u32"
  let out := pickupSpawn.eval s (fun _ => false)
  pure (words out (missileFields ++ [.pickupCycle, .rng, .launched]))

def processPickup (tokens : List String) : Except String String := do
  let s ← parseFields (missileFields ++ axes.map .observerPos ++
    [.immunity, .available, .health, .ammo, .boost, .gunPower]) tokens
  let out := pickupUpdate.eval s (fun _ => false)
  pure (words out (missileFields ++ [.health, .ammo, .boost, .gunPower, .hit]))

def processPoweredGun (tokens : List String) : Except String String := do
  let s ← parseFields [.health, .targetPhase, .gunPower] tokens
  pure (words (poweredGunDamage.eval s (fun _ => false)) [.health, .targetPhase])

def processGunCharge (tokens : List String) : Except String String := do
  let s ← parseFields [.gunPower] tokens
  pure (words (consumeGunCharge.eval s (fun _ => false)) [.gunPower])

def processScore (tokens : List String) : Except String String := do
  let s ← parseFields [.score, .scoreDelta] tokens
  pure (words (addScore.eval s (fun _ => false)) [.score])

def processEnemyScore (tokens : List String) : Except String String := do
  let s ← parseFields [.score, .active] tokens
  if s[Field.active.index]! < 1 || s[Field.active.index]! > 4 then throw "enemy kind outside 1..4"
  pure (words (enemyKillScore.eval s (fun _ => false)) [.score])

def processFinishStage (tokens : List String) : Except String String := do
  let s ← parseFields [.stage, .targetActive, .score, .health] tokens
  pure (words (finishStage.eval s (fun _ => false)) [.score, .health, .scoreDelta])

def processHighScore (tokens : List String) : Except String String := do
  let scores := (List.finRange 10).map Field.highScore
  let s ← parseFields (scores ++ [.score]) tokens
  pure (words (highScoreInsert.eval s (fun _ => false)) (scores ++ [.launched]))

def processSeedRng (tokens : List String) : Except String String := do
  let s ← parseFields [.rng] tokens
  pure (words (seedRng.eval s (fun _ => false)) [.rng])

def processMenuCycle (tokens : List String) : Except String String := do
  let s ← parseFields [.stage, .health] tokens
  if s[Field.stage.index]! < 0 || s[Field.stage.index]! > 1 then throw "invalid menu screen"
  pure (words (menuCycle.eval s (fun _ => false)) [.stage, .health])

def processDistantMarker (tokens : List String) : Except String String := do
  let s ← parseFields [.stage, .health] tokens
  pure (words (distantMarkerVisible.eval s (fun _ => false)) [.hit])

def processStarPixels (tokens : List String) : Except String String := do
  let s ← parseFields [.stage, .health, .targetActive] tokens
  pure (words (starPixelMask.eval s (fun _ => false)) [.hit])

def processCircleWidth (tokens : List String) : Except String String := do
  let s ← parseFields [.rng] tokens
  pure (words (circleWidthLookup.eval s (fun _ => false)) [.range])

def processPolygonSlope (tokens : List String) : Except String String := do
  let s ← parseFields [.stage, .health, .targetActive, .targetPhase] tokens
  if s[Field.health.index]! == s[Field.targetPhase.index]! then throw "horizontal polygon edge"
  pure (words (polygonEdgeSlope.eval s (fun _ => false)) [.score])

def processLineBoundary (tokens : List String) : Except String String := do
  let s ← parseFields [.stage, .health, .targetActive, .targetPhase, .range] tokens
  pure (words (lineBoundaryIntersection.eval s (fun _ => false)) [.hit])

def processInitialsEdit (tokens : List String) : Except String String := do
  let s ← parseFields [.health, .targetActive] tokens
  if s[Field.health.index]! < 0 || s[Field.health.index]! > 3 then throw "initials length outside 0..3"
  pure (words (initialsEdit.eval s (fun _ => false)) [.health, .hit])

def processLevelSelect (tokens : List String) : Except String String := do
  let s ← parseFields [.stage, .targetActive] tokens
  pure (words (levelSelect.eval s (fun _ => false)) [.stage, .hit])

def processStageIntro (tokens : List String) : Except String String := do
  let s ← parseFields stateFields tokens
  pure (words (stageIntroStep.eval s (fun _ => false)) stateFields)

def processHudVelocity (tokens : List String) : Except String String := do
  let s ← parseFields stateFields tokens
  pure (words (hudVelocity.eval s (fun _ => false)) (axes.map .shotPos))

def processSpeakerTick (tokens : List String) : Except String String := do
  let s ← parseFields [.health, .targetActive] tokens
  pure (words (speakerTick.eval s (fun _ => false)) [.health, .hit, .ammo])

def processRadarBlip (tokens : List String) : Except String String := do
  let s ← parseFields (axes.map .starDirection ++ [.range, .targetActive]) tokens
  pure (words (radarBlip.eval s (fun _ => false)) [.hit, .shotPos .x, .shotPos .z, .shotPos .y])

def processInterstageModel (tokens : List String) : Except String String := do
  let s ← parseFields stateFields tokens
  pure (words (interstageModelStep.eval s (fun _ => false)) stateFields)

def processResetEnemy (tokens : List String) : Except String String := do
  let s ← parseFields missileFields tokens
  pure (words (resetStageEnemy.eval s (fun _ => false)) missileFields)

def processResetLinked (tokens : List String) : Except String String := do
  let s ← parseFields (missileFields ++ axes.map .targetPos ++ [.available]) tokens
  pure (words (resetStageLinked.eval s (fun _ => false)) missileFields)

end NetWarsIR.Spatial
