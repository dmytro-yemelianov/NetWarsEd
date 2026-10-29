import NetWarsIR.IR

namespace NetWarsIR.Combat

def shipCapacity : Nat := 4
def projectileCapacity : Nat := 64
def eventCapacity : Nat := 256
def maxTurn : Int32 := 2048
def maxThrust : Int32 := 1024
def fireInterval : UInt16 := 10
def bulletAge : UInt16 := 150
def projectileSpeed : Int32 := 524288
def shipRadius : Int32 := 6291456
def projectileRadius : Int32 := 1966080
def initialHp : Int32 := 4
def arenaHalf : Int32 := 268435456
def maxSpeed : Int32 := 393216
def thrustScale : Int32 := 1
def brakeRetention : Int32 := 60293
def humanTurn : Int32 := 256

def wrapCoordinate (value : Int32) : Int32 :=
  Int32.ofInt ((value.toInt + arenaHalf.toInt) % (2 * arenaHalf.toInt) - arenaHalf.toInt)

-- Fixed 32-bit search covers sqrt(x²+y²) for every pair of Int32s.
def sqrtFloor (n : Nat) : Nat :=
  (List.range 32).foldl (fun root i =>
    let candidate := root + 2 ^ (31 - i)
    if candidate * candidate ≤ n then candidate else root) 0

def capComponent (x y limit : Int32) : Int32 :=
  let n := (x.toInt * x.toInt + y.toInt * y.toInt).toNat
  let floor := sqrtFloor n
  let length := floor + if floor * floor < n then 1 else 0
  let maximum := max 0 limit.toInt
  if length ≤ maximum.toNat then x
  else Int32.ofInt ((x.toInt * maximum).tdiv (Int.ofNat length))

def damp (value retention : Int32) : Int32 :=
  clampI32 ((value.toInt * retention.toInt).tdiv 65536)

structure Ship where
  alive : Bool := false
  generation : UInt32 := 0
  pos : Vec2 := {}
  vel : Vec2 := {}
  heading : UInt16 := 0
  cooldown : UInt16 := 0
  hp : Int32 := 0
  deriving Repr, BEq

structure Owner where
  slot : Fin shipCapacity := ⟨0, by decide⟩
  generation : UInt32 := 0
  deriving Repr, BEq

structure Projectile where
  alive : Bool := false
  generation : UInt32 := 0
  pos : Vec2 := {}
  vel : Vec2 := {}
  ttl : UInt16 := 0
  owner : Owner := {}
  deriving Repr, BEq

structure State where
  tick : UInt32 := 0
  ships : Vector Ship shipCapacity := Vector.replicate shipCapacity {}
  projectiles : Vector Projectile projectileCapacity := Vector.replicate projectileCapacity {}
  -- A slot denotes a persistent player for the entire match. Ship lives do not
  -- own the score; respawning that player's ship preserves the player's score.
  scores : Vector Int32 shipCapacity := Vector.replicate shipCapacity 0
  deriving Repr, BEq

structure ShipInput where
  turn : Int32 := 0
  thrust : Int32 := 0
  fire : Bool := false
  brake : Bool := false
  deriving Repr

structure Args where
  inputs : Vector ShipInput shipCapacity := Vector.replicate shipCapacity {}
  pos : Vec2 := {}
  heading : UInt16 := 0

inductive Error where
  | invalidTurn | invalidThrust | eventOverflow | occupied | generationExhausted
  deriving Repr, BEq

structure ProjectileId where
  slot : Fin projectileCapacity
  generation : UInt32
  deriving Repr, BEq

inductive Event where
  | spawned (owner : Owner) (projectile : ProjectileId)
  | expired (projectile : ProjectileId)
  | cooldown (ship : Owner)
  | noCapacity (ship : Owner)
  | hit (projectile : ProjectileId) (target : Owner)
  | destroyed (ship : Owner)
  | score (player : Fin shipCapacity) (value : Int32)
  deriving Repr, BEq

inductive Ty where
  | bool | i32 | u16 | u32 | slot

abbrev Ty.Value : Ty → Type
  | .bool => Bool
  | .i32 => Int32
  | .u16 => UInt16
  | .u32 => UInt32
  | .slot => Fin shipCapacity

inductive PIndex (pd : Nat) where
  | slot (i : Fin projectileCapacity)
  | bound (i : Fin pd)

inductive SIndex (sd pd : Nat) where
  | slot (i : Fin shipCapacity)
  | bound (i : Fin sd)
  | owner (p : PIndex pd)

abbrev Env (sd pd : Nat) := (Fin sd → Fin shipCapacity) × (Fin pd → Fin projectileCapacity)

def PIndex.eval (env : Env sd pd) : PIndex pd → Fin projectileCapacity
  | .slot i => i
  | .bound v => env.2 v

def SIndex.eval (s : State) (env : Env sd pd) : SIndex sd pd → Fin shipCapacity
  | .slot i => i
  | .bound v => env.1 v
  | .owner p => s.projectiles[p.eval env].owner.slot

inductive ShipField : Ty → Type where
  | alive : ShipField .bool
  | generation : ShipField .u32
  | x : ShipField .i32
  | y : ShipField .i32
  | vx : ShipField .i32
  | vy : ShipField .i32
  | heading : ShipField .u16
  | cooldown : ShipField .u16
  | hp : ShipField .i32

inductive ProjField : Ty → Type where
  | alive : ProjField .bool
  | generation : ProjField .u32
  | x : ProjField .i32
  | y : ProjField .i32
  | vx : ProjField .i32
  | vy : ProjField .i32
  | ttl : ProjField .u16
  | ownerSlot : ProjField .slot
  | ownerGeneration : ProjField .u32

def ShipField.read {t : Ty} (s : Ship) : ShipField t → t.Value
  | .alive => s.alive
  | .generation => s.generation
  | .x => s.pos.x
  | .y => s.pos.y
  | .vx => s.vel.x
  | .vy => s.vel.y
  | .heading => s.heading
  | .cooldown => s.cooldown
  | .hp => s.hp

def ShipField.write {t : Ty} (s : Ship) : ShipField t → t.Value → Ship
  | .alive, v => { s with alive := v }
  | .generation, v => { s with generation := v }
  | .x, v => { s with pos.x := v }
  | .y, v => { s with pos.y := v }
  | .vx, v => { s with vel.x := v }
  | .vy, v => { s with vel.y := v }
  | .heading, v => { s with heading := v }
  | .cooldown, v => { s with cooldown := v }
  | .hp, v => { s with hp := v }

def ProjField.read {t : Ty} (p : Projectile) : ProjField t → t.Value
  | .alive => p.alive
  | .generation => p.generation
  | .x => p.pos.x
  | .y => p.pos.y
  | .vx => p.vel.x
  | .vy => p.vel.y
  | .ttl => p.ttl
  | .ownerSlot => p.owner.slot
  | .ownerGeneration => p.owner.generation

def ProjField.write {t : Ty} (p : Projectile) : ProjField t → t.Value → Projectile
  | .alive, v => { p with alive := v }
  | .generation, v => { p with generation := v }
  | .x, v => { p with pos.x := v }
  | .y, v => { p with pos.y := v }
  | .vx, v => { p with vel.x := v }
  | .vy, v => { p with vel.y := v }
  | .ttl, v => { p with ttl := v }
  | .ownerSlot, v => { p with owner.slot := v }
  | .ownerGeneration, v => { p with owner.generation := v }

inductive Place (sd pd : Nat) : Ty → Type where
  | tick : Place sd pd .u32
  | ship (i : SIndex sd pd) (field : ShipField t) : Place sd pd t
  | projectile (i : PIndex pd) (field : ProjField t) : Place sd pd t
  | score (i : SIndex sd pd) : Place sd pd .i32

def Place.read {t : Ty} (s : State) (env : Env sd pd) : Place sd pd t → t.Value
  | .tick => s.tick
  | .ship i f => f.read s.ships[i.eval s env]
  | .projectile i f => f.read s.projectiles[i.eval env]
  | .score i => s.scores[i.eval s env]

def Place.write {t : Ty} (s : State) (env : Env sd pd) : Place sd pd t → t.Value → State
  | .tick, v => { s with tick := v }
  | .ship i f, v =>
    let idx := i.eval s env
    { s with ships := s.ships.set idx (f.write s.ships[idx] v) }
  | .projectile i f, v =>
    let idx := i.eval env
    { s with projectiles := s.projectiles.set idx (f.write s.projectiles[idx] v) }
  | .score i, v => { s with scores := s.scores.set (i.eval s env) v }

inductive Expr (sd pd : Nat) : Ty → Type where
  | bool (v : Bool) : Expr sd pd .bool
  | int (v : Int32) : Expr sd pd .i32
  | word (v : UInt16) : Expr sd pd .u16
  | read (p : Place sd pd t) : Expr sd pd t
  | slot (i : SIndex sd pd) : Expr sd pd .slot
  | turn (i : SIndex sd pd) : Expr sd pd .i32
  | thrust (i : SIndex sd pd) : Expr sd pd .i32
  | fire (i : SIndex sd pd) : Expr sd pd .bool
  | brake (i : SIndex sd pd) : Expr sd pd .bool
  | wrap (value : Expr sd pd .i32) : Expr sd pd .i32
  | damp (value retention : Expr sd pd .i32) : Expr sd pd .i32
  | cap (x y limit : Expr sd pd .i32) : Expr sd pd .i32
  | spawnX : Expr sd pd .i32
  | spawnY : Expr sd pd .i32
  | spawnHeading : Expr sd pd .u16
  | and (a b : Expr sd pd .bool) : Expr sd pd .bool
  | not (a : Expr sd pd .bool) : Expr sd pd .bool
  | le (a b : Expr sd pd .i32) : Expr sd pd .bool
  | eq32 (a b : Expr sd pd .u32) : Expr sd pd .bool
  | eqSlot (a b : Expr sd pd .slot) : Expr sd pd .bool
  | canIncrement (a : Expr sd pd .u32) : Expr sd pd .bool
  | zero (a : Expr sd pd .u16) : Expr sd pd .bool
  | add (a b : Expr sd pd .i32) : Expr sd pd .i32
  | sub (a b : Expr sd pd .i32) : Expr sd pd .i32
  | mul (a b : Expr sd pd .i32) : Expr sd pd .i32
  | fixedMul (a b : Expr sd pd .i32) : Expr sd pd .i32
  | rotate (a : Expr sd pd .u16) (b : Expr sd pd .i32) : Expr sd pd .u16
  | sin : Expr sd pd .u16 → Expr sd pd .i32
  | cos : Expr sd pd .u16 → Expr sd pd .i32
  | dec (a : Expr sd pd .u16) : Expr sd pd .u16
  | increment (a : Expr sd pd .u32) : Expr sd pd .u32

def Expr.eval {t : Ty} (s : State) (args : Args) (env : Env sd pd) : Expr sd pd t → t.Value
  | .bool v => v
  | .int v => v
  | .word v => v
  | .read p => p.read s env
  | .slot i => i.eval s env
  | .turn i => args.inputs[i.eval s env].turn
  | .thrust i => args.inputs[i.eval s env].thrust
  | .fire i => args.inputs[i.eval s env].fire
  | .brake i => args.inputs[i.eval s env].brake
  | .wrap v => wrapCoordinate (v.eval s args env)
  | .damp v r => NetWarsIR.Combat.damp (v.eval s args env) (r.eval s args env)
  | .cap x y m => capComponent (x.eval s args env) (y.eval s args env) (m.eval s args env)
  | .spawnX => args.pos.x
  | .spawnY => args.pos.y
  | .spawnHeading => args.heading
  | .and a b => a.eval s args env && b.eval s args env
  | .not a => !(a.eval s args env)
  | .le a b => a.eval s args env ≤ b.eval s args env
  | .eq32 a b => a.eval s args env == b.eval s args env
  | .eqSlot a b => a.eval s args env == b.eval s args env
  | .canIncrement a => a.eval s args env < 4294967295
  | .zero a => a.eval s args env == 0
  | .add a b => clampI32 ((a.eval s args env).toInt + (b.eval s args env).toInt)
  | .sub a b => clampI32 ((a.eval s args env).toInt - (b.eval s args env).toInt)
  | .mul a b => clampI32 ((a.eval s args env).toInt * (b.eval s args env).toInt)
  | .fixedMul a b => NetWarsIR.fixedMul (a.eval s args env) (b.eval s args env)
  | .rotate a b => a.eval s args env + UInt16.ofNat (((b.eval s args env).toInt % 65536).toNat)
  | .sin a => NetWarsIR.sin (a.eval s args env)
  | .cos a => NetWarsIR.cos (a.eval s args env)
  | .dec a => let v := a.eval s args env; if v == 0 then 0 else v - 1
  | .increment a => a.eval s args env + 1

inductive EventExpr (sd pd : Nat) where
  | spawned (s : SIndex sd pd) (p : PIndex pd)
  | expired (p : PIndex pd)
  | cooldown (s : SIndex sd pd)
  | noCapacity (s : SIndex sd pd)
  | hit (p : PIndex pd) (s : SIndex sd pd)
  | destroyed (s : SIndex sd pd)
  | score (s : SIndex sd pd)

def shipId (s : State) (i : Fin shipCapacity) : Owner := ⟨i, s.ships[i].generation⟩
def projectileId (s : State) (i : Fin projectileCapacity) : ProjectileId := ⟨i, s.projectiles[i].generation⟩

def EventExpr.eval (s : State) (env : Env sd pd) : EventExpr sd pd → Event
  | .spawned i p => .spawned (shipId s (i.eval s env)) (projectileId s (p.eval env))
  | .expired p => .expired (projectileId s (p.eval env))
  | .cooldown i => .cooldown (shipId s (i.eval s env))
  | .noCapacity i => .noCapacity (shipId s (i.eval s env))
  | .hit p i => .hit (projectileId s (p.eval env)) (shipId s (i.eval s env))
  | .destroyed i => .destroyed (shipId s (i.eval s env))
  | .score i => .score (i.eval s env) s.scores[i.eval s env]

inductive Stmt : Nat → Nat → Type where
  | skip : Stmt sd pd
  | assign (p : Place sd pd t) (value : Expr sd pd t) : Stmt sd pd
  | assignPair (p q : Place sd pd .i32) (x y : Expr sd pd .i32) : Stmt sd pd
  | seq (a b : Stmt sd pd) : Stmt sd pd
  | branch (c : Expr sd pd .bool) (yes no : Stmt sd pd) : Stmt sd pd
  | forShips (body : Stmt (sd + 1) pd) : Stmt sd pd
  | forProjectiles (body : Stmt sd (pd + 1)) : Stmt sd pd
  | require (c : Expr sd pd .bool) (error : Error) : Stmt sd pd
  | emit (event : EventExpr sd pd) : Stmt sd pd

structure Execution where
  state : State
  events : Array Event := #[]

def Stmt.exec (args : Args) (env : Env sd pd) (r : Execution) : Stmt sd pd → Except Error Execution
  | .skip => .ok r
  | .assign p e => .ok { r with state := p.write r.state env (e.eval r.state args env) }
  | .assignPair p q x y =>
    let a := x.eval r.state args env
    let b := y.eval r.state args env
    .ok { r with state := q.write (p.write r.state env a) env b }
  | .seq a b => do b.exec args env (← a.exec args env r)
  | .branch c yes no => if c.eval r.state args env then yes.exec args env r else no.exec args env r
  | .forShips body =>
    (List.finRange shipCapacity).foldlM (fun a i => body.exec args (Fin.cases i env.1, env.2) a) r
  | .forProjectiles body =>
    (List.finRange projectileCapacity).foldlM (fun a i => body.exec args (env.1, Fin.cases i env.2) a) r
  | .require c e => if c.eval r.state args env then .ok r else .error e
  | .emit e =>
    if r.events.size < eventCapacity then .ok { r with events := r.events.push (e.eval r.state env) }
    else .error .eventOverflow

def block (statements : List (Stmt sd pd)) : Stmt sd pd := statements.foldr Stmt.seq .skip

def execute (program : Stmt 0 0) (s : State) (args : Args) : Except Error Execution :=
  program.exec args (Fin.elim0, Fin.elim0) { state := s }

end NetWarsIR.Combat
