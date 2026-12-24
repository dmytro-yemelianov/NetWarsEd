import NetWarsIR.CombatRules
import NetWarsIR.CombatRulesV1

namespace NetWarsIR.Combat

private abbrev Parser := StateT (List String) (Except String)

private def bounded (lo hi : Int) : Parser Int := do
  match ← get with
  | [] => throw "missing combat field"
  | token :: rest =>
    set rest
    match token.toInt? with
    | some n => if lo ≤ n && n ≤ hi then pure n else throw s!"combat value out of range: {token}"
    | none => throw s!"invalid combat integer: {token}"

private def i32 : Parser Int32 := return Int32.ofInt (← bounded (-2147483648) 2147483647)
private def u16 : Parser UInt16 := return UInt16.ofNat (← bounded 0 65535).toNat
private def u32 : Parser UInt32 := return UInt32.ofNat (← bounded 0 4294967295).toNat
private def boolean : Parser Bool := return (← bounded 0 1) == 1
private def slot : Parser (Fin shipCapacity) := do
  let n ← bounded 0 (Int.ofNat (shipCapacity - 1))
  if h : n.toNat < shipCapacity then pure ⟨n.toNat, h⟩ else throw "invalid player slot"
private def vec : Parser Vec2 := return { x := ← i32, y := ← i32 }

private def state : Parser State := do
  let tick ← u32
  let mut scores := Vector.replicate shipCapacity (0 : Int32)
  let mut ships := Vector.replicate shipCapacity ({} : Ship)
  let mut projectiles := Vector.replicate projectileCapacity ({} : Projectile)
  for i in List.finRange shipCapacity do scores := scores.set i (← i32)
  for i in List.finRange shipCapacity do
    let sh : Ship := {
      alive := ← boolean, generation := ← u32, pos := ← vec,
      vel := ← vec, heading := ← u16, cooldown := ← u16, hp := ← i32 }
    ships := ships.set i sh
  for i in List.finRange projectileCapacity do
    let p : Projectile := {
      alive := ← boolean, generation := ← u32, pos := ← vec,
      vel := ← vec, ttl := ← u16, owner := { slot := ← slot, generation := ← u32 } }
    projectiles := projectiles.set i p
  pure { tick, scores, ships, projectiles }

private def args (legacy : Bool) : Parser Args := do
  let mut inputs := Vector.replicate shipCapacity ({} : ShipInput)
  for i in List.finRange shipCapacity do
    let turn ← i32
    let thrust ← i32
    let fire ← boolean
    let brake ← if legacy then pure false else boolean
    inputs := inputs.set i { turn, thrust, fire, brake }
  pure { inputs }

private def bit (b : Bool) := if b then "1" else "0"
private def vecWords (v : Vec2) := [toString v.x.toInt, toString v.y.toInt]

private def words (s : State) : List String :=
  [toString s.tick.toNat] ++ s.scores.toArray.toList.map (fun n => toString n.toInt) ++
  s.ships.toArray.toList.flatMap (fun sh =>
    [bit sh.alive, toString sh.generation.toNat] ++ vecWords sh.pos ++ vecWords sh.vel ++
    [toString sh.heading.toNat, toString sh.cooldown.toNat, toString sh.hp.toInt]) ++
  s.projectiles.toArray.toList.flatMap (fun p =>
    [bit p.alive, toString p.generation.toNat] ++ vecWords p.pos ++ vecWords p.vel ++
    [toString p.ttl.toNat, toString p.owner.slot.val, toString p.owner.generation.toNat])

private def ownerWord (o : Owner) := s!"{o.slot.val}:{o.generation.toNat}"
private def projectileWord (p : ProjectileId) := s!"{p.slot.val}:{p.generation.toNat}"

private def eventWord : Event → String
  | .spawned o p => s!"spawn:{ownerWord o}:{projectileWord p}"
  | .expired p => s!"expire:{projectileWord p}"
  | .cooldown o => s!"cooldown:{ownerWord o}"
  | .noCapacity o => s!"capacity:{ownerWord o}"
  | .hit p o => s!"hit:{projectileWord p}:{ownerWord o}"
  | .destroyed o => s!"destroy:{ownerWord o}"
  | .score i n => s!"score:{i.val}:{n.toInt}"

private def errorWord : Error → String
  | .invalidTurn => "turn"
  | .invalidThrust => "thrust"
  | .eventOverflow => "events"
  | .occupied => "occupied"
  | .generationExhausted => "generation"

private def response (original : State) : Except Error Execution → String
  | .error e => String.intercalate " " (s!"err:{errorWord e}" :: words original ++ ["0"])
  | .ok r => String.intercalate " "
      ("ok" :: words r.state ++ [toString r.events.size] ++ r.events.toList.map eventWord)

def process (tokens : List String) : Except String String := do
  match tokens with
  | command :: rest =>
    if command == "combat" || command == "combat-v1" then
      let legacy := command == "combat-v1"
      let ((s, a), extra) ← (do let s ← state; let a ← args legacy; pure (s, a)).run rest
      if !extra.isEmpty then throw "trailing combat tokens"
      pure (response s (execute (if legacy then LegacyV1.combat else combat) s a))
    else if command == "spawn" || command == "spawn-v1" then
      let ((s, i, pos, h), extra) ← (do
        let s ← state; let i ← slot; let pos ← vec; let h ← u16; pure (s, i, pos, h)).run rest
      if !extra.isEmpty then throw "trailing spawn tokens"
      pure (response s (if command == "spawn-v1" then LegacyV1.executeSpawn s i pos h else executeSpawn s i pos h))
    else throw "expected combat or spawn"
  | _ => throw "expected combat or spawn"

end NetWarsIR.Combat
