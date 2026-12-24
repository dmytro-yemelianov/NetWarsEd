import NetWarsIR.Collision

namespace NetWarsIR.Spatial

private def read (fields : List Field) (tokens : List String) : Except String Machine := do
  if fields.length != tokens.length then throw "collision wire field count mismatch"
  let mut s := initial
  for f in fields, token in tokens do
    let some v := token.toInt? | throw "invalid collision integer"
    if wrap f.bits v != v then throw "collision integer outside declared width"
    if f == .rng && (v < 0 || 4294967295 < v) then throw "collision rng outside u32"
    if f == .worldTick && (v < 0 || 65535 < v) then throw "collision tick outside u16"
    s := s.set! f.index v
  pure s

private def words (s : Machine) (fields : List Field) :=
  String.intercalate " " (fields.map (fun f => toString s[f.index]!))

private def pilotFields := stateFields ++ collisionFields

def processImpact (tokens : List String) : Except String String := do
  let s ← read (pilotFields ++ axes.map .impactVel) tokens
  pure (words (playerImpact.eval s (fun _ => false)) pilotFields)

def processPilot (tokens : List String) : Except String String := do
  if tokens.length != 33 then throw "pilot expects 26 state words and 7 flags"
  let s ← read pilotFields (tokens.take 26)
  let keys : List Key := [.pitchUp, .pitchDown, .yawLeft, .yawRight, .accelerate, .decelerate, .fire]
  let mut input : Input := fun _ => false
  for key in keys, flag in tokens.drop 26 do
    if flag != "0" && flag != "1" then throw "pilot flag must be boolean"
    let previous := input
    input := fun k => if k == key then flag == "1" else previous k
  pure (words (pilotFlight.eval s input) (pilotFields ++ [.fired] ++ shotFields))

def processDeadPilot (tokens : List String) : Except String String := do
  if tokens.length != 33 then throw "dead_pilot expects 26 state words and 7 flags"
  let s ← read pilotFields (tokens.take 26)
  let keys : List Key := [.pitchUp, .pitchDown, .yawLeft, .yawRight, .accelerate, .decelerate, .fire]
  let mut input : Input := fun _ => false
  for key in keys, flag in tokens.drop 26 do
    if flag != "0" && flag != "1" then throw "pilot flag must be boolean"
    let previous := input
    input := fun k => if k == key then flag == "1" else previous k
  pure (words (deadPilotFlight.eval s input) (pilotFields ++ [.fired] ++ shotFields))

def processPoweredPilot (tokens : List String) : Except String String := do
  if tokens.length != 34 then throw "powered_pilot expects state26, boost and flags7"
  let s ← read (pilotFields ++ [.boost]) (tokens.take 27)
  let keys : List Key := [.pitchUp, .pitchDown, .yawLeft, .yawRight, .accelerate, .decelerate, .fire]
  let mut input : Input := fun _ => false
  for key in keys, flag in tokens.drop 27 do
    if flag != "0" && flag != "1" then throw "pilot flag must be boolean"
    let previous := input
    input := fun k => if k == key then flag == "1" else previous k
  pure (words (poweredPilotFlight.eval s input) (pilotFields ++ [.boost, .fired] ++ shotFields))

def processMousePilot (tokens : List String) (dead : Bool) : Except String String := do
  let count := if dead then 28 else 29
  if tokens.length != count + 7 then throw "mouse pilot expects state, optional boost, cursor and flags"
  let fields := pilotFields ++ (if dead then [] else [.boost]) ++ [.impactVel .x, .impactVel .y]
  let s ← read fields (tokens.take count)
  for f in [Field.impactVel .x, .impactVel .y] do
    let value := s[f.index]!
    if wrap 16 value != value then throw "mouse coordinate outside i16"
  let keys : List Key := [.pitchUp, .pitchDown, .yawLeft, .yawRight, .accelerate, .decelerate, .fire]
  let mut input : Input := fun _ => false
  for key in keys, flag in tokens.drop count do
    if flag != "0" && flag != "1" then throw "pilot flag must be boolean"
    let previous := input
    input := fun k => if k == key then flag == "1" else previous k
  let result := (if dead then mouseDeadPilotFlight else mousePoweredPilotFlight).eval s input
  pure (words result (pilotFields ++ (if dead then [] else [.boost]) ++ [.fired] ++ shotFields))

def processMouseCallbackY (tokens : List String) : Except String String := do
  let s ← read [.impactVel .y, .targetActive, .targetPhase] tokens
  if wrap 16 s[(Field.impactVel .y).index]! != s[(Field.impactVel .y).index]! then
    throw "mouse coordinate outside i16"
  for field in [Field.targetActive, .targetPhase] do
    if s[field.index]! < 0 || s[field.index]! > 1 then throw "mouse flag must be boolean"
  pure (words (mouseCallbackY.eval s (fun _ => false)) [.pitch])

def processDeathCountdown (tokens : List String) : Except String String := do
  let s ← read [.health] tokens
  pure (words (deathCountdown.eval s (fun _ => false)) [.health, .hit])

def processDeathResolution (tokens : List String) : Except String String := do
  let s ← read [.health, .score, .scoreDelta, .targetActive] tokens
  if s[Field.targetActive.index]! < 0 || s[Field.targetActive.index]! > 1 then throw "ack must be boolean"
  pure (words (deathResolution.eval s (fun _ => false)) [.health, .enemyHp, .hit, .targetActive])

def processRam (tokens : List String) (live : Bool := false) : Except String String := do
  if tokens.length != 55 then throw "ram expects 55 words"
  let player ← read (pilotFields ++ axes.map .impactVel ++ [.enemyHp, .health, .worldTick, .available])
    (tokens.drop 22)
  let mut body ← read missileFields (tokens.take 22)
  for a in axes do
    body := body.set! (Field.observerPos a).index player[(Field.pos a).index]!
  for f in [Field.worldTick, .available] do
    body := body.set! f.index player[f.index]!
  body := body.set! Field.modelExponent.index (if live then 1 else 0)
  let player := player.set! Field.modelExponent.index (if live then 1 else 0)
  let moved := fighterUpdate.eval body (fun _ => false)
  let withBody := ((player.set! Field.enemyActive.index moved[Field.active.index]!).set!
    Field.enemyPhase.index moved[Field.phase.index]!).set! Field.enemyScale.index moved[Field.visualScale.index]!
  let result := ramDamage.eval withBody (fun _ => false)
  let after := ((moved.set! Field.active.index result[Field.enemyActive.index]!).set!
    Field.phase.index result[Field.enemyPhase.index]!).set! Field.visualScale.index result[Field.enemyScale.index]!
  let header := words after missileFields ++ " " ++
    words result (pilotFields ++ [.enemyHp, .health, .hit]) ++ " " ++ words moved [.fired]
  if moved[Field.fired.index]! == 0 then
    pure (header ++ " " ++ String.intercalate " " (List.replicate 15 "0"))
  else
    let basisFields := [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b))
    pure (header ++ " " ++ words moved (axes.map .shotPos) ++ " " ++ words body basisFields ++
      " " ++ words moved (axes.map .shotVel))

end NetWarsIR.Spatial
