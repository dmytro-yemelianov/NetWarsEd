import NetWarsIR.Missile

namespace NetWarsIR.Spatial

private def readFields (s : Machine) (fields : List Field) (tokens : List String) : Except String Machine := do
  if fields.length != tokens.length then throw "missile wire field count mismatch"
  let mut next := s
  for f in fields, token in tokens do
    let some value := token.toInt? | throw "invalid missile integer"
    if wrap f.bits value != value then throw "missile integer outside declared width"
    next := next.set! f.index value
  pure next

private def words (s : Machine) (fields : List Field) :=
  String.intercalate " " (fields.map (fun f => toString s[f.index]!))

def processMissile (tokens : List String) : Except String String := do
  let fields := missileFields ++ axes.map .targetPos ++ [.targetActive, .targetPhase, .health] ++ axes.map .observerPos
  let s ← readFields initial fields tokens
  let result := missileUpdate.eval s (fun _ => false)
  pure (words result (missileFields ++ [.hit, .health, .targetPhase]))

def processLaunch (tokens : List String) : Except String String := do
  let ship := axes.map .pos ++ [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b))
  let fields := missileFields ++ ship ++ [.ammo, .allowed, .available, .targetActive]
  let s ← readFields initial fields tokens
  let result := missileLaunch.eval s (fun _ => false)
  if result[Field.launched.index]! == 0 then
    pure (words result [.launched, .ammo] ++ " " ++ String.intercalate " " (List.replicate 22 "0"))
  else pure (words result ([.launched, .ammo] ++ missileFields))

def processContact (tokens : List String) : Except String String := do
  let fields := axes.map .pos ++ [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b)) ++ axes.map .targetPos
  let s ← readFields initial fields tokens
  let result := contact.eval s (fun _ => false)
  pure (words result [temp 1, temp 2, temp 3, .range, .allowed])

def processBullet (tokens : List String) (live : Bool := false) : Except String String := do
  let fields := axes.map .pos ++ [Basis.forward, .right, .up].flatMap (fun b => axes.map (.basis b)) ++ axes.map .targetPos
  let s ← readFields initial fields tokens
  let s := s.set! Field.modelExponent.index (if live then 1 else 0)
  pure (words (bulletHit.eval s (fun _ => false)) [.hit])

end NetWarsIR.Spatial
