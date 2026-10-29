import NetWars.Types

namespace NetWars

structure ShipInput where
  turn   : Int
  thrust : Int
  fire   : Bool

structure JointInput where
  ships : List ShipInput

inductive StepError where
  | turnOutOfRange
  | thrustOutOfRange
  deriving DecidableEq

inductive FireReject where
  | cooldown
  | ownerDead
  | noCapacity
  deriving DecidableEq

inductive Event where
  | projectileSpawned (owner proj : Handle)
  | projectileExpired (proj : Handle)
  | hit (proj target : Handle)
  | shipDestroyed (ship : Handle)
  | scoreChanged (ship : Handle) (score : Int)
  | fireRejected (ship : Handle) (reason : FireReject)
  deriving DecidableEq

def maxTurn   : Int := 2048
def maxThrust : Int := 1024

def projectileSpeed : Fx := 8 * 65536
def shipRadius      : Fx := 96 * 65536
def projRadius      : Fx := 30 * 65536

def validInput (i : ShipInput) : Bool :=
  decide (-maxTurn ≤ i.turn ∧ i.turn ≤ maxTurn) &&
  decide (0 ≤ i.thrust ∧ i.thrust ≤ maxThrust)

def validate (j : JointInput) : Bool := j.ships.all validInput

/-- Count of projectiles that hit a given projectile handle in an event list.
    Used to state the single-hit property. -/
def hitCount (es : List Event) (p : Handle) : Nat :=
  es.countP (fun e => match e with
                      | Event.hit p' _ => p' == p
                      | _              => false)

/-- Turn a signed delta into a BAM rotation without leaving integer arithmetic. -/
def applyTurn (heading : Bam) (delta : Int) : Bam :=
  if delta ≥ 0 then
    bamAdd heading ((delta % (bamFullTurn : Int)).toNat)
  else
    let back := ((-delta) % (bamFullTurn : Int)).toNat
    bamAdd heading ((bamFullTurn - back) % bamFullTurn)

theorem applyTurn_lt_turn (heading : Bam) (delta : Int) :
    applyTurn heading delta < bamFullTurn := by
  unfold applyTurn
  split <;> exact bamAdd_lt_turn _ _

def stepShipMotion (sh : ShipSlot) (inp : ShipInput) : ShipSlot :=
  if ¬ sh.alive then sh
  else
    let h := applyTurn sh.heading inp.turn
    let thrust : Fx := clamp ((inp.thrust : Fx) <<< 6)
    let vel' := if thrust > 0 then
      let ax := fxMul thrust (bamCos h)
      let ay := fxMul thrust (bamSin h)
      ⟨fxAdd sh.vel.x ax, fxAdd sh.vel.y ay⟩
    else sh.vel
    let pos' := ⟨fxAdd sh.pos.x vel'.x, fxAdd sh.pos.y vel'.y⟩
    { sh with heading := h, vel := vel', pos := pos' }

def motionPhaseShips (ships : List ShipSlot) (inputs : List ShipInput) : List ShipSlot :=
  match ships, inputs with
  | [], _ => []
  | shs, [] => shs
  | sh :: restSh, inp :: restInp =>
    stepShipMotion sh inp :: motionPhaseShips restSh restInp

theorem motionPhaseShips_length (ships : List ShipSlot) (inputs : List ShipInput) :
    (motionPhaseShips ships inputs).length = ships.length := by
  induction ships generalizing inputs with
  | nil => rfl
  | cons sh rest ih =>
    cases inputs with
    | nil => rfl
    | cons inp inps =>
      simp [motionPhaseShips, ih]

theorem motionPhaseShips_headings (ships : List ShipSlot) (inputs : List ShipInput)
    (h_headings : ∀ sh ∈ ships, sh.heading < bamFullTurn) :
    ∀ sh ∈ motionPhaseShips ships inputs, sh.heading < bamFullTurn := by
  induction ships generalizing inputs with
  | nil => simp [motionPhaseShips]
  | cons sh rest ih =>
    cases inputs with
    | nil =>
      intro s hs
      exact h_headings s hs
    | cons inp inps =>
      simp only [motionPhaseShips, List.mem_cons]
      intro s hs
      cases hs with
      | inl hs_head =>
        subst hs_head
        unfold stepShipMotion
        split
        · exact h_headings sh (List.Mem.head rest)
        · exact applyTurn_lt_turn _ _
      | inr hs_tail =>
        apply ih inps (fun x hx => h_headings x (List.Mem.tail sh hx)) s hs_tail

def allocProj (projs : List ProjSlot) (pos vel : Vec2) (owner : Handle) :
    Option (List ProjSlot × Handle) :=
  match projs with
  | [] => none
  | p :: ps =>
    if ¬ p.alive then
      let g := (p.generation + 1) % 65536
      let newP : ProjSlot := {
        alive      := true
        generation := g
        pos        := pos
        vel        := vel
        ttl        := bulletMaxAge
        owner      := owner
      }
      some (newP :: ps, ⟨0, g⟩)
    else
      match allocProj ps pos vel owner with
      | none => none
      | some (ps', ⟨idx, g⟩) => some (p :: ps', ⟨idx + 1, g⟩)

def stepShipWeapon (i : Nat) (sh : ShipSlot) (inp : ShipInput) (projs : List ProjSlot) :
    ShipSlot × List ProjSlot × List Event :=
  if ¬ sh.alive then (sh, projs, [])
  else
    let cd := sh.cooldown - 1
    let me : Handle := ⟨i, sh.generation⟩
    if inp.fire then
      if sh.cooldown > 1 then
        ({ sh with cooldown := cd }, projs, [Event.fireRejected me FireReject.cooldown])
      else
        let vx := fxAdd sh.vel.x (fxMul projectileSpeed (bamCos sh.heading))
        let vy := fxAdd sh.vel.y (fxMul projectileSpeed (bamSin sh.heading))
        match allocProj projs sh.pos ⟨vx, vy⟩ me with
        | some (projsNew, ph) =>
          ({ sh with cooldown := fireInterval }, projsNew, [Event.projectileSpawned me ph])
        | none =>
          ({ sh with cooldown := cd }, projs, [Event.fireRejected me FireReject.noCapacity])
    else
      ({ sh with cooldown := cd }, projs, [])

def weaponPhaseHelper (i : Nat) (ships : List ShipSlot) (inputs : List ShipInput)
    (projs : List ProjSlot) :
    List ShipSlot × List ProjSlot × List Event :=
  match ships, inputs with
  | [], _ => ([], projs, [])
  | shs, [] => (shs, projs, [])
  | sh :: restSh, inp :: restInp =>
    let (sh', projs', evs1) := stepShipWeapon i sh inp projs
    let (restSh', finalProjs, evs2) :=
      weaponPhaseHelper (i + 1) restSh restInp projs'
    (sh' :: restSh', finalProjs, evs1 ++ evs2)

def stepProjectile (idx : Nat) (p : ProjSlot) :
    ProjSlot × List Event :=
  if ¬ p.alive then (p, [])
  else
    let px := fxAdd p.pos.x p.vel.x
    let py := fxAdd p.pos.y p.vel.y
    let ttl' := p.ttl - 1
    if ttl' == 0 then
      ({ p with alive := false, pos := ⟨px, py⟩, ttl := 0 },
       [Event.projectileExpired ⟨idx, p.generation⟩])
    else
      ({ p with pos := ⟨px, py⟩, ttl := ttl' }, [])

def projectilePhaseHelper (idx : Nat) (projs : List ProjSlot) :
    List ProjSlot × List Event :=
  match projs with
  | [] => ([], [])
  | p :: rest =>
    let (p', evs1) := stepProjectile idx p
    let (rest', evs2) := projectilePhaseHelper (idx + 1) rest
    (p' :: rest', evs1 ++ evs2)

def distSq (x1 y1 x2 y2 : Fx) : Fx :=
  let dx := fxSub x1 x2
  let dy := fxSub y1 y2
  fxAdd (fxMul dx dx) (fxMul dy dy)

def reachSq : Fx :=
  let r := fxAdd shipRadius projRadius
  fxMul r r

def findTarget (px py : Fx) (owner : Handle) (ships : List ShipSlot) : Option (Nat × ShipSlot) :=
  let rec loop (idx : Nat) (shs : List ShipSlot) : Option (Nat × ShipSlot) :=
    match shs with
    | [] => none
    | sh :: rest =>
      let isOwner := idx == owner.index && sh.generation == owner.generation
      if sh.alive && ¬ isOwner && distSq px py sh.pos.x sh.pos.y ≤ reachSq then
        some (idx, sh)
      else
        loop (idx + 1) rest
  loop 0 ships

def modifyAt {α : Type} : Nat → (α → α) → List α → List α
  | _, _, [] => []
  | 0, f, x :: xs => f x :: xs
  | n + 1, f, x :: xs => x :: modifyAt n f xs

theorem modifyAt_length {α : Type} (idx : Nat) (f : α → α) (xs : List α) :
    (modifyAt idx f xs).length = xs.length := by
  induction xs generalizing idx with
  | nil => cases idx <;> rfl
  | cons x xs ih =>
    cases idx with
    | zero => rfl
    | succ n =>
      dsimp [modifyAt]
      rw [ih]

def applyDamage (targetIdx : Nat) (ships : List ShipSlot) : List ShipSlot :=
  modifyAt targetIdx (fun sh => { sh with hp := sh.hp - 1 }) ships

def checkDestroy (targetIdx : Nat) (targetH : Handle) (ships : List ShipSlot) :
    List ShipSlot × List Event :=
  match ships[targetIdx]? with
  | some sh =>
    if sh.hp ≤ 0 then
      (modifyAt targetIdx (fun s => { s with alive := false }) ships,
       [Event.shipDestroyed targetH])
    else (ships, [])
  | none => (ships, [])

def applyScore (owner : Handle) (ships : List ShipSlot) :
    List ShipSlot × List Event :=
  match ships[owner.index]? with
  | some osh =>
    if osh.alive && osh.generation == owner.generation then
      (modifyAt owner.index (fun s => { s with score := s.score + 1 }) ships,
       [Event.scoreChanged owner (osh.score + 1)])
    else (ships, [])
  | none => (ships, [])

def applyHitToShips (targetIdx : Nat) (owner : Handle) (ships : List ShipSlot) :
    List ShipSlot × List Event :=
  let targetH := match ships[targetIdx]? with
    | some sh => Handle.mk targetIdx sh.generation
    | none => ⟨0, 0⟩
  let sDmg := applyDamage targetIdx ships
  let (sDeath, evDeath) := checkDestroy targetIdx targetH sDmg
  if evDeath.isEmpty then
    (sDeath, evDeath)
  else
    let (sFinal, evScore) := applyScore owner sDeath
    (sFinal, evDeath ++ evScore)

def stepCollision (pidx : Nat) (p : ProjSlot) (ships : List ShipSlot) :
    ProjSlot × List ShipSlot × List Event :=
  if ¬ p.alive then (p, ships, [])
  else
    match findTarget p.pos.x p.pos.y p.owner ships with
    | none => (p, ships, [])
    | some (tidx, tsh) =>
      let ph : Handle := ⟨pidx, p.generation⟩
      let th : Handle := ⟨tidx, tsh.generation⟩
      let (newShips, shipEvents) := applyHitToShips tidx p.owner ships
      let newEvents := [Event.hit ph th] ++ shipEvents
      ({ p with alive := false }, newShips, newEvents)

def collisionPhaseHelper (pidx : Nat) (projs : List ProjSlot) (ships : List ShipSlot) :
    List ProjSlot × List ShipSlot × List Event :=
  match projs with
  | [] => ([], ships, [])
  | p :: rest =>
    let (p', ships', evs1) := stepCollision pidx p ships
    let (rest', finalShips, evs2) :=
      collisionPhaseHelper (pidx + 1) rest ships'
    (p' :: rest', finalShips, evs1 ++ evs2)

def stepPhases (s : GameState) (j : JointInput) : GameState × List Event :=
  let sMotion := { s with ships := motionPhaseShips s.ships j.ships }
  let (shipsW, projsW, eventsW) := weaponPhaseHelper 0 sMotion.ships j.ships sMotion.projectiles
  let (projsP, eventsP) := projectilePhaseHelper 0 projsW
  let (projsC, shipsC, eventsC) := collisionPhaseHelper 0 projsP shipsW
  ({ ships := shipsC, projectiles := projsC, tick := s.tick + 1, rng := s.rng }, eventsW ++ eventsP ++ eventsC)

/-- The step relation. Returns `none` when the input is rejected, which is how
    the specification records that a rejected step leaves state untouched. -/
def step (s : GameState) (j : JointInput) : Option (GameState × List Event) :=
  if validate j then
    some (stepPhases s j)
  else
    none

end NetWars
