import NetWarsIR.SineTable

namespace NetWarsIR

def capacity : Nat := 16
def eventCapacity : Nat := 32

structure Vec2 where
  x : Int32 := 0
  y : Int32 := 0
  deriving Repr, BEq

structure Ship where
  alive : Bool := true
  pos : Vec2 := {}
  vel : Vec2 := {}
  heading : UInt16 := 0
  cooldown : UInt16 := 0
  deriving Repr, BEq

structure Projectile where
  alive : Bool := false
  pos : Vec2 := {}
  vel : Vec2 := {}
  ttl : UInt16 := 0
  deriving Repr, BEq

structure State where
  tick : UInt32 := 0
  ship : Ship := {}
  projectiles : Vector Projectile capacity := Vector.replicate capacity {}
  deriving Repr, BEq

structure Input where
  turn : Int32
  thrust : Int32
  fire : Bool
  deriving Repr

inductive Error where
  | invalidTurn | invalidThrust | eventOverflow
  deriving Repr, BEq

inductive Event where
  | spawned (slot : Fin capacity)
  | expired (slot : Fin capacity)
  | cooldown | noCapacity
  deriving Repr, BEq

inductive Ty where
  | bool | i32 | u16 | u32

abbrev Ty.Value : Ty → Type
  | .bool => Bool
  | .i32 => Int32
  | .u16 => UInt16
  | .u32 => UInt32

-- An index is either a statically checked slot or a bound loop index.
-- There is no operation that manufactures an unchecked array index.
inductive Index (depth : Nat) where
  | slot (value : Fin capacity)
  | bound (v : Fin depth)

abbrev Env (depth : Nat) := Fin depth → Fin capacity

def Index.eval (env : Env d) : Index d → Fin capacity
  | .slot i => i
  | .bound v => env v

inductive Place (depth : Nat) : Ty → Type where
  | tick : Place depth .u32
  | alive : Place depth .bool
  | x : Place depth .i32
  | y : Place depth .i32
  | vx : Place depth .i32
  | vy : Place depth .i32
  | heading : Place depth .u16
  | cooldown : Place depth .u16
  | projAlive (i : Index depth) : Place depth .bool
  | projX (i : Index depth) : Place depth .i32
  | projY (i : Index depth) : Place depth .i32
  | projVx (i : Index depth) : Place depth .i32
  | projVy (i : Index depth) : Place depth .i32
  | ttl (i : Index depth) : Place depth .u16

def Place.read {d : Nat} {t : Ty} (s : State) (env : Env d) : Place d t → t.Value
  | .tick => s.tick
  | .alive => s.ship.alive
  | .x => s.ship.pos.x
  | .y => s.ship.pos.y
  | .vx => s.ship.vel.x
  | .vy => s.ship.vel.y
  | .heading => s.ship.heading
  | .cooldown => s.ship.cooldown
  | .projAlive i => s.projectiles[i.eval env].alive
  | .projX i => s.projectiles[i.eval env].pos.x
  | .projY i => s.projectiles[i.eval env].pos.y
  | .projVx i => s.projectiles[i.eval env].vel.x
  | .projVy i => s.projectiles[i.eval env].vel.y
  | .ttl i => s.projectiles[i.eval env].ttl

private def modifyProjectile (v : Vector Projectile capacity) (i : Fin capacity) (f : Projectile → Projectile) :=
  v.set i (f v[i])

def Place.write {d : Nat} {t : Ty} (s : State) (env : Env d) : (p : Place d t) → t.Value → State
  | .tick, v => { s with tick := v }
  | .alive, v => { s with ship.alive := v }
  | .x, v => { s with ship.pos.x := v }
  | .y, v => { s with ship.pos.y := v }
  | .vx, v => { s with ship.vel.x := v }
  | .vy, v => { s with ship.vel.y := v }
  | .heading, v => { s with ship.heading := v }
  | .cooldown, v => { s with ship.cooldown := v }
  | .projAlive i, v => { s with projectiles := modifyProjectile s.projectiles (i.eval env) (fun p => { p with alive := v }) }
  | .projX i, v => { s with projectiles := modifyProjectile s.projectiles (i.eval env) (fun p => { p with pos.x := v }) }
  | .projY i, v => { s with projectiles := modifyProjectile s.projectiles (i.eval env) (fun p => { p with pos.y := v }) }
  | .projVx i, v => { s with projectiles := modifyProjectile s.projectiles (i.eval env) (fun p => { p with vel.x := v }) }
  | .projVy i, v => { s with projectiles := modifyProjectile s.projectiles (i.eval env) (fun p => { p with vel.y := v }) }
  | .ttl i, v => { s with projectiles := modifyProjectile s.projectiles (i.eval env) (fun p => { p with ttl := v }) }

def clampI32 (n : Int) : Int32 :=
  Int32.ofInt (max (-2147483648) (min 2147483647 n))

def fixedMul (a b : Int32) : Int32 :=
  clampI32 ((a.toInt * b.toInt) / 65536)

def sin (h : UInt16) : Int32 :=
  sineTable[h.toNat / 64]'(by rw [sineTable_size]; exact Nat.div_lt_of_lt_mul (UInt16.toNat_lt h))
def cos (h : UInt16) : Int32 := sin (h + 16384)

inductive Expr (depth : Nat) : Ty → Type where
  | bool (v : Bool) : Expr depth .bool
  | int (v : Int32) : Expr depth .i32
  | word (v : UInt16) : Expr depth .u16
  | read (p : Place depth t) : Expr depth t
  | turn : Expr depth .i32
  | thrust : Expr depth .i32
  | fire : Expr depth .bool
  | and (a b : Expr depth .bool) : Expr depth .bool
  | not (a : Expr depth .bool) : Expr depth .bool
  | le (a b : Expr depth .i32) : Expr depth .bool
  | zero (a : Expr depth .u16) : Expr depth .bool
  | add (a b : Expr depth .i32) : Expr depth .i32
  | mul (a b : Expr depth .i32) : Expr depth .i32
  | fixedMul (a b : Expr depth .i32) : Expr depth .i32
  | rotate (heading : Expr depth .u16) (delta : Expr depth .i32) : Expr depth .u16
  | sin : Expr depth .u16 → Expr depth .i32
  | cos : Expr depth .u16 → Expr depth .i32
  | dec (a : Expr depth .u16) : Expr depth .u16
  | nextTick (a : Expr depth .u32) : Expr depth .u32

def Expr.eval {d : Nat} {t : Ty} (s : State) (input : Input) (env : Env d) : Expr d t → t.Value
  | .bool v => v
  | .int v => v
  | .word v => v
  | .read p => p.read s env
  | .turn => input.turn
  | .thrust => input.thrust
  | .fire => input.fire
  | .and a b => a.eval s input env && b.eval s input env
  | .not a => !(a.eval s input env)
  | .le a b => a.eval s input env ≤ b.eval s input env
  | .zero a => a.eval s input env == 0
  | .add a b => clampI32 ((a.eval s input env).toInt + (b.eval s input env).toInt)
  | .mul a b => clampI32 ((a.eval s input env).toInt * (b.eval s input env).toInt)
  | .fixedMul a b => NetWarsIR.fixedMul (a.eval s input env) (b.eval s input env)
  | .rotate h delta => h.eval s input env + UInt16.ofNat (((delta.eval s input env).toInt % 65536).toNat)
  | .sin a => NetWarsIR.sin (a.eval s input env)
  | .cos a => NetWarsIR.cos (a.eval s input env)
  | .dec a => let v := a.eval s input env; if v == 0 then 0 else v - 1
  | .nextTick a => a.eval s input env + 1

inductive EventExpr (depth : Nat) where
  | spawned (slot : Index depth)
  | expired (slot : Index depth)
  | cooldown | noCapacity

def EventExpr.eval (env : Env d) : EventExpr d → Event
  | .spawned i => .spawned (i.eval env)
  | .expired i => .expired (i.eval env)
  | .cooldown => .cooldown
  | .noCapacity => .noCapacity

inductive Stmt : Nat → Type where
  | skip : Stmt d
  | assign (p : Place d t) (value : Expr d t) : Stmt d
  | seq (a b : Stmt d) : Stmt d
  | branch (condition : Expr d .bool) (yes no : Stmt d) : Stmt d
  | forProjectiles (body : Stmt (d + 1)) : Stmt d
  | require (condition : Expr d .bool) (error : Error) : Stmt d
  | emit (event : EventExpr d) : Stmt d

structure Execution where
  state : State
  events : Array Event := #[]

def Stmt.exec (input : Input) (env : Env d) (run : Execution) : Stmt d → Except Error Execution
  | .skip => .ok run
  | .assign p e => .ok { run with state := p.write run.state env (e.eval run.state input env) }
  | .seq a b => do b.exec input env (← a.exec input env run)
  | .branch c yes no => if c.eval run.state input env then yes.exec input env run else no.exec input env run
  | .forProjectiles body =>
    (List.finRange capacity).foldlM (fun r i => body.exec input (Fin.cases i env) r) run
  | .require c e => if c.eval run.state input env then .ok run else .error e
  | .emit e =>
    if run.events.size < eventCapacity then .ok { run with events := run.events.push (e.eval env) }
    else .error .eventOverflow

def block (stmts : List (Stmt d)) : Stmt d := stmts.foldr Stmt.seq .skip

def execute (program : Stmt 0) (s : State) (input : Input) : Except Error Execution :=
  program.exec input (fun i => Fin.elim0 i) { state := s }

end NetWarsIR
