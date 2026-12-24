import NetWarsIR.Rust
import NetWarsIR.CombatRust
import NetWarsIR.CombatWire
import NetWarsIR.SpatialRust
import NetWarsIR.SpatialWire
import NetWarsIR.MissileWire
import NetWarsIR.EnemyWire
import NetWarsIR.CollisionWire

namespace NetWarsIR

private abbrev Parser := StateT (List String) (Except String)

private def integer : Parser Int := do
  match ← get with
  | [] => throw "missing integer"
  | token :: rest =>
    set rest
    match token.toInt? with
    | some n => pure n
    | none => throw s!"invalid integer: {token}"

private def bounded (lo hi : Int) : Parser Int := do
  let n ← integer
  if lo ≤ n && n ≤ hi then pure n else throw s!"integer out of range: {n}"

private def i32 : Parser Int32 := return Int32.ofInt (← bounded (-2147483648) 2147483647)
private def u16 : Parser UInt16 := return UInt16.ofNat (← bounded 0 65535).toNat
private def u32 : Parser UInt32 := return UInt32.ofNat (← bounded 0 4294967295).toNat
private def boolean : Parser Bool := return (← bounded 0 1) == 1
private def vec : Parser Vec2 := return { x := ← i32, y := ← i32 }

private def request : Parser (State × Input) := do
  let tick ← u32
  let ship : Ship := {
    alive := ← boolean, pos := ← vec, vel := ← vec,
    heading := ← u16, cooldown := ← u16 }
  let mut ps := Vector.replicate capacity ({} : Projectile)
  for i in List.finRange capacity do
    let p : Projectile := { alive := ← boolean, pos := ← vec, vel := ← vec, ttl := ← u16 }
    ps := ps.set i p
  let input : Input := { turn := ← i32, thrust := ← i32, fire := ← boolean }
  pure ({ tick, ship, projectiles := ps }, input)

private def bit (b : Bool) := if b then "1" else "0"
private def vecWords (v : Vec2) := [toString v.x.toInt, toString v.y.toInt]

private def stateWords (s : State) : List String :=
  [toString s.tick.toNat, bit s.ship.alive] ++ vecWords s.ship.pos ++ vecWords s.ship.vel ++
  [toString s.ship.heading.toNat, toString s.ship.cooldown.toNat] ++
  s.projectiles.toArray.toList.flatMap (fun p =>
    [bit p.alive] ++ vecWords p.pos ++ vecWords p.vel ++ [toString p.ttl.toNat])

private def eventWord : Event → String
  | .spawned i => s!"spawn:{i.val}"
  | .expired i => s!"expire:{i.val}"
  | .cooldown => "cooldown"
  | .noCapacity => "capacity"

private def errorWord : Error → String
  | .invalidTurn => "turn"
  | .invalidThrust => "thrust"
  | .eventOverflow => "events"

private def response (s : State) (i : Input) : String :=
  match execute slice s i with
  | .error e => String.intercalate " " (s!"err:{errorWord e}" :: stateWords s ++ ["0"])
  | .ok r => String.intercalate " "
      ("ok" :: stateWords r.state ++ [toString r.events.size] ++ r.events.toList.map eventWord)

def process (line : String) : Except String String := do
  let tokens := (line.trimAscii.toString.splitOn " ").filter (fun s => !s.isEmpty)
  match tokens with
  | "impact" :: words => Spatial.processImpact words
  | "pilot" :: words => Spatial.processPilot words
  | "dead_pilot" :: words => Spatial.processDeadPilot words
  | "powered_pilot" :: words => Spatial.processPoweredPilot words
  | "mouse_powered_pilot" :: words => Spatial.processMousePilot words false
  | "mouse_dead_pilot" :: words => Spatial.processMousePilot words true
  | "mouse_callback_y" :: words => Spatial.processMouseCallbackY words
  | "death_countdown" :: words => Spatial.processDeathCountdown words
  | "death_resolve" :: words => Spatial.processDeathResolution words
  | "score_insert" :: words => Spatial.processHighScore words
  | "seed_rng" :: words => Spatial.processSeedRng words
  | "menu_cycle" :: words => Spatial.processMenuCycle words
  | "distant_marker" :: words => Spatial.processDistantMarker words
  | "star_pixels" :: words => Spatial.processStarPixels words
  | "circle_width" :: words => Spatial.processCircleWidth words
  | "polygon_slope" :: words => Spatial.processPolygonSlope words
  | "line_boundary" :: words => Spatial.processLineBoundary words
  | "initials_edit" :: words => Spatial.processInitialsEdit words
  | "level_select" :: words => Spatial.processLevelSelect words
  | "ram" :: words => Spatial.processRam words
  | "ram_live" :: words => Spatial.processRam words true
  | "fighter" :: words => Spatial.processFighter words
  | "fighter_live" :: words => Spatial.processFighter words true
  | "guard" :: words => Spatial.processGuard words
  | "guard_live" :: words => Spatial.processGuard words true
  | "raider" :: words => Spatial.processRaider words
  | "raider_live" :: words => Spatial.processRaider words true
  | "spawn_npc" :: words => Spatial.processNpcSpawn words
  | "mission_setup" :: words => Spatial.processMissionSetup words
  | "star" :: words => Spatial.processStar words
  | "face_winding" :: words => Spatial.processFaceWinding words
  | "model_projection" :: words => Spatial.processModelProjection words
  | "projectile_projection" :: words => Spatial.processProjectileProjection words
  | "explosion_projection" :: words => Spatial.processExplosionProjection words
  | "pickup_spawn" :: words => Spatial.processPickupSpawn words
  | "pickup" :: words => Spatial.processPickup words
  | "powered_gun" :: words => Spatial.processPoweredGun words
  | "gun_charge" :: words => Spatial.processGunCharge words
  | "score_add" :: words => Spatial.processScore words
  | "enemy_score" :: words => Spatial.processEnemyScore words
  | "finish_stage" :: words => Spatial.processFinishStage words
  | "stage_intro" :: words => Spatial.processStageIntro words
  | "hud_velocity" :: words => Spatial.processHudVelocity words
  | "speaker_tick" :: words => Spatial.processSpeakerTick words
  | "radar_blip" :: words => Spatial.processRadarBlip words
  | "interstage_model" :: words => Spatial.processInterstageModel words
  | "reset_enemy" :: words => Spatial.processResetEnemy words
  | "reset_linked" :: words => Spatial.processResetLinked words
  | "linked" :: words => Spatial.processLinked words
  | "linked_live" :: words => Spatial.processLinked words true
  | "hostile" :: words => Spatial.processHostile words
  | "hostile_missile" :: words => Spatial.processHostileMissile words
  | "hostile_launch" :: words => Spatial.processHostileLaunch words
  | "bullet" :: words => Spatial.processBullet words
  | "bullet_live" :: words => Spatial.processBullet words true
  | "missile" :: words => Spatial.processMissile words
  | "launch" :: words => Spatial.processLaunch words
  | "contact" :: words => Spatial.processContact words
  | "flight" :: words => Spatial.processSpatial words
  | "combat" :: _ => Combat.process tokens
  | "combat-v1" :: _ => Combat.process tokens
  | "spawn" :: _ => Combat.process tokens
  | "spawn-v1" :: _ => Combat.process tokens
  | "step" :: words =>
    let ((s, input), rest) ← request.run words
    if !rest.isEmpty then throw "trailing tokens"
    pure (response s input)
  | ["trig", h] =>
    let (angle, _) ← u16.run [h]
    pure s!"{(sin angle).toInt} {(cos angle).toInt}"
  | _ => throw "expected step <state> <input> or trig <u16>"

end NetWarsIR

def main (args : List String) : IO UInt32 := do
  let stdout ← IO.getStdout
  match args with
  | ["emit"] => stdout.putStr NetWarsIR.emitRust; pure 0
  | ["emit-combat"] => stdout.putStr NetWarsIR.Combat.emitRust; pure 0
  | ["emit-profile"] => stdout.putStr NetWarsIR.Combat.emitProfile; pure 0
  | ["emit-spatial"] => stdout.putStr NetWarsIR.Spatial.emitSpatialRust; pure 0
  | ["replay"] =>
    let stdin ← IO.getStdin
    repeat
      let line ← stdin.getLine
      if line.isEmpty then break
      match NetWarsIR.process line with
      | .ok answer => stdout.putStrLn answer
      | .error e => (← IO.getStderr).putStrLn e; return 1
    pure 0
  | _ =>
    (← IO.getStderr).putStrLn "usage: netwars_ir emit | emit-combat | replay"
    pure 1
