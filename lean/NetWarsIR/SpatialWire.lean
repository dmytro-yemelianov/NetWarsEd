import NetWarsIR.Spatial

namespace NetWarsIR.Spatial

-- One complete state and seven bools per line. All declared widths are checked.
def processSpatial (tokens : List String) : Except String String := do
  if tokens.length != 26 then throw "flight expects 19 state words and 7 keyboard flags"
  let mut s := initial
  for field in stateFields, token in tokens.take 19 do
    let some value := token.toInt? | throw "invalid state integer"
    if wrap field.bits value != value then throw "state integer outside declared width"
    s := s.set! field.index value
  let keys : List Key := [.pitchUp, .pitchDown, .yawLeft, .yawRight, .accelerate, .decelerate, .fire]
  let mut input : Input := fun _ => false
  for key in keys, token in tokens.drop 19 do
    if token != "0" && token != "1" then throw "keyboard flag must be 0 or 1"
    let previous := input
    input := fun k => if k = key then token == "1" else previous k
  let result := flight.eval s input
  let fields := stateFields ++ [.fired] ++ shotFields
  pure (String.intercalate " " (fields.map (fun f => toString result[f.index]!)))

end NetWarsIR.Spatial
