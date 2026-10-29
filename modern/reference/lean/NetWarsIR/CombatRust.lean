import NetWarsIR.CombatRules
import NetWarsIR.CombatRulesV1

namespace NetWarsIR.Combat

private abbrev Names (sd pd : Nat) := (Fin sd → String) × (Fin pd → String)

private def PIndex.rust (env : Names sd pd) : PIndex pd → String
  | .slot i => toString i.val
  | .bound v => env.2 v

private def SIndex.rust (env : Names sd pd) : SIndex sd pd → String
  | .slot i => toString i.val
  | .bound v => env.1 v
  | .owner p => s!"next.projectiles[{p.rust env}].owner.slot.get()"

private def ShipField.rust : ShipField t → String
  | .alive => "alive"
  | .generation => "generation"
  | .x => "pos.x"
  | .y => "pos.y"
  | .vx => "vel.x"
  | .vy => "vel.y"
  | .heading => "heading"
  | .cooldown => "cooldown"
  | .hp => "hp"

private def ProjField.rust : ProjField t → String
  | .alive => "alive"
  | .generation => "generation"
  | .x => "pos.x"
  | .y => "pos.y"
  | .vx => "vel.x"
  | .vy => "vel.y"
  | .ttl => "ttl"
  | .ownerSlot => "owner.slot"
  | .ownerGeneration => "owner.generation"

private def Place.rust (env : Names sd pd) : Place sd pd t → String
  | .tick => "next.tick"
  | .ship i f => s!"next.ships[{i.rust env}].{f.rust}"
  | .projectile p f => s!"next.projectiles[{p.rust env}].{f.rust}"
  | .score i => s!"next.scores[{i.rust env}]"

private def Expr.rust (env : Names sd pd) : Expr sd pd t → String
  | .bool v => toString v
  | .int v => s!"({v.toInt}i32)"
  | .word v => s!"{v.toNat}u16"
  | .read p => p.rust env
  | .slot i => s!"ShipIndex(({i.rust env}) as u8)"
  | .turn i => s!"input.ships[{i.rust env}].turn"
  | .thrust i => s!"input.ships[{i.rust env}].thrust"
  | .fire i => s!"input.ships[{i.rust env}].fire"
  | .brake i => s!"input.ships[{i.rust env}].brake"
  | .wrap v => s!"wrap_coordinate({v.rust env})"
  | .damp v r => s!"damp({v.rust env}, {r.rust env})"
  | .cap x y m => s!"cap_component({x.rust env}, {y.rust env}, {m.rust env})"
  | .spawnX => "pos.x"
  | .spawnY => "pos.y"
  | .spawnHeading => "heading"
  | .and a b => s!"({a.rust env} && {b.rust env})"
  | .not a => s!"!({a.rust env})"
  | .le a b => s!"({a.rust env} <= {b.rust env})"
  | .eq32 a b => s!"({a.rust env} == {b.rust env})"
  | .eqSlot a b => s!"({a.rust env} == {b.rust env})"
  | .canIncrement a => s!"({a.rust env} < u32::MAX)"
  | .zero a => s!"({a.rust env} == 0)"
  | .add a b => s!"({a.rust env}).saturating_add({b.rust env})"
  | .sub a b => s!"({a.rust env}).saturating_sub({b.rust env})"
  | .mul a b => s!"({a.rust env}).saturating_mul({b.rust env})"
  | .fixedMul a b => s!"crate::fx_mul({a.rust env}, {b.rust env})"
  | .rotate a b => s!"({a.rust env}).wrapping_add(({b.rust env}) as u16)"
  | .sin a => s!"crate::bam_sin({a.rust env})"
  | .cos a => s!"crate::bam_sin(({a.rust env}).wrapping_add(16384))"
  | .dec a => s!"({a.rust env}).saturating_sub(1)"
  | .increment a => s!"({a.rust env}).wrapping_add(1)"

private def Error.rust : Error → String
  | .invalidTurn => "StepError::InvalidTurn"
  | .invalidThrust => "StepError::InvalidThrust"
  | .eventOverflow => "StepError::EventOverflow"
  | .occupied => "StepError::Occupied"
  | .generationExhausted => "StepError::GenerationExhausted"

private def SIndex.idRust (env : Names sd pd) (i : SIndex sd pd) : String :=
  s!"ShipHandle \{ slot: ShipIndex(({i.rust env}) as u8), generation: next.ships[{i.rust env}].generation }"

private def PIndex.idRust (env : Names sd pd) (i : PIndex pd) : String :=
  s!"ProjectileHandle \{ slot: ({i.rust env}) as u8, generation: next.projectiles[{i.rust env}].generation }"

private def EventExpr.rust (env : Names sd pd) : EventExpr sd pd → String
  | .spawned s p => s!"Event::Spawned \{ owner: {s.idRust env}, projectile: {p.idRust env} }"
  | .expired p => s!"Event::Expired({p.idRust env})"
  | .cooldown s => s!"Event::Cooldown({s.idRust env})"
  | .noCapacity s => s!"Event::NoCapacity({s.idRust env})"
  | .hit p s => s!"Event::Hit \{ projectile: {p.idRust env}, target: {s.idRust env} }"
  | .destroyed s => s!"Event::Destroyed({s.idRust env})"
  | .score s => s!"Event::ScoreChanged \{ player: ShipIndex(({s.rust env}) as u8), score: next.scores[{s.rust env}] }"

private def spaces (n : Nat) := String.ofList (List.replicate n ' ')

private def Stmt.rust (env : Names sd pd) (indent : Nat) : Stmt sd pd → String
  | .skip => ""
  | .assign p e => s!"{spaces indent}{p.rust env} = {e.rust env};\n"
  | .assignPair p q x y =>
    s!"{spaces indent}\{\n{spaces (indent + 4)}let a = {x.rust env};\n" ++
    s!"{spaces (indent + 4)}let b = {y.rust env};\n" ++
    s!"{spaces (indent + 4)}{p.rust env} = a;\n{spaces (indent + 4)}{q.rust env} = b;\n{spaces indent}}\n"
  | .seq a b => a.rust env indent ++ b.rust env indent
  | .branch c a .skip =>
    s!"{spaces indent}if {c.rust env} \{\n" ++ a.rust env (indent + 4) ++ s!"{spaces indent}}\n"
  | .branch c a b =>
    s!"{spaces indent}if {c.rust env} \{\n" ++ a.rust env (indent + 4) ++
      s!"{spaces indent}} else \{\n" ++ b.rust env (indent + 4) ++ s!"{spaces indent}}\n"
  | .forShips body =>
    let name := s!"s{sd}"
    s!"{spaces indent}for {name} in 0..MAX_SHIPS \{\n" ++
      body.rust (Fin.cases name env.1, env.2) (indent + 4) ++ s!"{spaces indent}}\n"
  | .forProjectiles body =>
    let name := s!"p{pd}"
    s!"{spaces indent}for {name} in 0..MAX_PROJECTILES \{\n" ++
      body.rust (env.1, Fin.cases name env.2) (indent + 4) ++ s!"{spaces indent}}\n"
  | .require (.not c) e => s!"{spaces indent}if {c.rust env} \{ return Err({e.rust}); }\n"
  | .require (.canIncrement a) e =>
    s!"{spaces indent}if {a.rust env} == u32::MAX \{ return Err({e.rust}); }\n"
  | .require c e => s!"{spaces indent}if !({c.rust env}) \{ return Err({e.rust}); }\n"
  | .emit e => s!"{spaces indent}events.push({e.rust env})?;\n"

private def prelude : String := r#"// GENERATED by lean/NetWarsIR/CombatRust.lean; do not edit.
// Modern four-player combat. Compiler correctness and DOS fidelity are unproved.
#![allow(unused_parens, clippy::double_parens)]
pub use super::Vec2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShipIndex(u8);
impl ShipIndex {
    pub fn new(index: usize) -> Option<Self> { if index < MAX_SHIPS { Some(Self(index as u8)) } else { None } }
    pub fn get(self) -> usize { usize::from(self.0) }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShipHandle { pub slot: ShipIndex, pub generation: u32 }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProjectileHandle { pub slot: u8, pub generation: u32 }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ship {
    pub alive: bool, pub generation: u32, pub pos: Vec2, pub vel: Vec2,
    pub heading: u16, pub cooldown: u16, pub hp: i32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Projectile {
    pub alive: bool, pub generation: u32, pub pos: Vec2, pub vel: Vec2,
    pub ttl: u16, pub owner: ShipHandle,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub tick: u32, pub ships: [Ship; MAX_SHIPS], pub projectiles: [Projectile; MAX_PROJECTILES],
    pub scores: [i32; MAX_SHIPS],
}
impl Default for State {
    fn default() -> Self { Self { tick: 0, ships: [Ship::default(); MAX_SHIPS], projectiles: [Projectile::default(); MAX_PROJECTILES], scores: [0; MAX_SHIPS] } }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShipInput { pub turn: i32, pub thrust: i32, pub fire: bool, pub brake: bool }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JointInput { pub ships: [ShipInput; MAX_SHIPS] }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepError { InvalidTurn, InvalidThrust, EventOverflow, InvalidSlot, Occupied, GenerationExhausted }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Event {
    #[default] None,
    Spawned { owner: ShipHandle, projectile: ProjectileHandle },
    Expired(ProjectileHandle), Cooldown(ShipHandle), NoCapacity(ShipHandle),
    Hit { projectile: ProjectileHandle, target: ShipHandle }, Destroyed(ShipHandle),
    ScoreChanged { player: ShipIndex, score: i32 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Events { values: [Event; EVENT_CAPACITY], len: usize }
impl Events {
    fn new() -> Self { Self { values: [Event::None; EVENT_CAPACITY], len: 0 } }
    fn push(&mut self, event: Event) -> Result<(), StepError> {
        if self.len == EVENT_CAPACITY { return Err(StepError::EventOverflow); }
        self.values[self.len] = event; self.len += 1; Ok(())
    }
    pub fn as_slice(&self) -> &[Event] { &self.values[..self.len] }
    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }
}
pub fn ship_alive(state: &State, handle: ShipHandle) -> bool {
    let ship = state.ships[handle.slot.get()];
    ship.alive && ship.generation == handle.generation
}
pub fn projectile_alive(state: &State, handle: ProjectileHandle) -> bool {
    state.projectiles.get(usize::from(handle.slot)).is_some_and(|p| p.alive && p.generation == handle.generation)
}
"#

private def emitPrograms (stepProgram : Stmt 0 0) (spawnProgram : Stmt 1 0) : String :=
  "pub fn step(state: &mut State, input: &JointInput) -> Result<Events, StepError> {\n" ++
  "    let mut next = *state;\n    let mut events = Events::new();\n" ++
  stepProgram.rust (Fin.elim0, Fin.elim0) 4 ++ "    *state = next;\n    Ok(events)\n}\n" ++
  "pub fn spawn_ship(state: &mut State, slot: usize, pos: Vec2, heading: u16) -> Result<ShipHandle, StepError> {\n" ++
  "    let slot = ShipIndex::new(slot).ok_or(StepError::InvalidSlot)?;\n    let s0 = slot.get();\n    let mut next = *state;\n" ++
  spawnProgram.rust ((fun _ => "s0"), Fin.elim0) 4 ++
  "    *state = next;\n    Ok(ShipHandle { slot, generation: next.ships[s0].generation })\n}\n"

private def arenaHelpers : String := r#"
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ruleset { LegacyV1, #[default] ArenaV2 }
pub fn wrap_coordinate(value: i32) -> i32 {
    let half = i64::from(ARENA_HALF);
    ((i64::from(value) + half).rem_euclid(2 * half) - half) as i32
}
/// Signed shortest displacement from `from` to `to` on the arena.
pub fn relative_axis(to: i32, from: i32) -> i32 {
    let half = i64::from(ARENA_HALF);
    ((i64::from(to) - i64::from(from) + half).rem_euclid(2 * half) - half) as i32
}
pub fn damp(value: i32, retention: i32) -> i32 {
    (i64::from(value) * i64::from(retention) / 65536).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}
pub fn cap_component(x: i32, y: i32, limit: i32) -> i32 {
    let x = i64::from(x);
    let y = i64::from(y);
    let squared = (x * x) as u64 + (y * y) as u64;
    let floor = squared.isqrt();
    let length = floor + u64::from(floor * floor < squared);
    let maximum = i64::from(limit.max(0));
    if length <= maximum as u64 { x as i32 }
    else { (x * maximum / length as i64) as i32 }
}
pub fn step_for(ruleset: Ruleset, state: &mut State, input: &JointInput) -> Result<Events, StepError> {
    match ruleset { Ruleset::LegacyV1 => legacy_v1::step(state, input), Ruleset::ArenaV2 => step(state, input) }
}
pub fn spawn_ship_for(ruleset: Ruleset, state: &mut State, slot: usize, pos: Vec2, heading: u16) -> Result<ShipHandle, StepError> {
    match ruleset { Ruleset::LegacyV1 => legacy_v1::spawn_ship(state, slot, pos, heading), Ruleset::ArenaV2 => spawn_ship(state, slot, pos, heading) }
}
"#

def emitRust : String :=
  prelude ++
  s!"pub const MAX_SHIPS: usize = {shipCapacity};\npub const MAX_PROJECTILES: usize = {projectileCapacity};\npub const EVENT_CAPACITY: usize = {eventCapacity};\n" ++
  s!"pub const MAX_TURN: i32 = {maxTurn.toInt};\npub const MAX_THRUST: i32 = {maxThrust.toInt};\n" ++
  s!"pub const INITIAL_HP: i32 = {initialHp.toInt};\npub const BULLET_MAX_AGE: u16 = {bulletAge.toNat};\npub const FIRE_INTERVAL: u16 = {fireInterval.toNat};\n" ++
  s!"pub const ARENA_HALF: i32 = {arenaHalf.toInt};\npub const MAX_SPEED: i32 = {maxSpeed.toInt};\n" ++
  s!"pub const BRAKE_RETENTION: i32 = {brakeRetention.toInt};\npub const HUMAN_TURN_STEP: i32 = {humanTurn.toInt};\n" ++
  arenaHelpers ++ emitPrograms combat spawn ++
  "pub mod legacy_v1 {\nuse super::*;\n" ++ emitPrograms LegacyV1.combat LegacyV1.spawn ++ "}\n"

def emitProfile : String :=
  "# GENERATED from the compiled Lean combat constants.\n" ++
  "name: modern-ir\nrevision: 2\nselectable: true\n" ++
  "description: Modern four-player combat generated from typed Lean IR\n" ++
  "target: netwars-ir::combat\nconfidence: proposed\nassurance: differential-tests\n" ++
  "timing:\n  tick_rate_hz: 100\n  tick_duration_ms: 10\n" ++
  "numerics:\n  format: Q16.16\n  arithmetic: saturating-i32\n  angles: BAM16\n  tick_overflow: wrap-u32\n" ++
  s!"capacities:\n  max_ships: {shipCapacity}\n  max_projectiles: {projectileCapacity}\n  max_events: {eventCapacity}\n" ++
  s!"mechanics:\n  bullet_max_age: {bulletAge.toNat}\n  fire_interval: {fireInterval.toNat}\n" ++
  s!"  initial_hp: {initialHp.toInt}\n" ++
  s!"  projectile_speed: {projectileSpeed.toInt}\n  ship_radius: {shipRadius.toInt}\n  proj_radius: {projectileRadius.toInt}\n" ++
  s!"  max_turn: {maxTurn.toInt}\n  max_thrust: {maxThrust.toInt}\n" ++
  s!"  max_speed: {maxSpeed.toInt}\n  thrust_scale: {thrustScale.toInt}\n  brake_retention: {brakeRetention.toInt}\n  keyboard_turn: {humanTurn.toInt}\n" ++
  s!"world:\n  topology: torus\n  half_extent: {arenaHalf.toInt}\n  collision_distance: nearest-image\n" ++
  "identity:\n  generation_bits: 32\n  exhaustion: retire-slot\n  player_slots: persistent-until-match-reset\n" ++
  "scoring:\n  posthumous_credit: true\n  self_kill_credit: false\n  overflow: saturate-i32\n" ++
  "phases: [validate, motion, weapons, projectile-motion-and-expiry, collision, tick]\n"

end NetWarsIR.Combat
