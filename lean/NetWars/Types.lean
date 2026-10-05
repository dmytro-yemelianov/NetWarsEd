import NetWars.Arithmetic

namespace NetWars

def maxShips       : Nat := 4
def maxProjectiles : Nat := 64
def maxEvents      : Nat := 128
def bulletMaxAge   : Nat := 150
def fireInterval   : Nat := 10

structure Handle where
  index      : Nat
  generation : Nat
  deriving DecidableEq

structure Vec2 where
  x : Fx
  y : Fx

structure ShipSlot where
  alive      : Bool
  generation : Nat
  pos        : Vec2
  vel        : Vec2
  heading    : Bam
  cooldown   : Nat
  hp         : Int
  score      : Int

structure ProjSlot where
  alive      : Bool
  generation : Nat
  pos        : Vec2
  vel        : Vec2
  ttl        : Nat
  owner      : Handle

structure GameState where
  ships       : List ShipSlot
  projectiles : List ProjSlot
  tick        : Nat
  rng         : Nat

def emptyShipSlot : ShipSlot := {
  alive      := false
  generation := 0
  pos        := ⟨0, 0⟩
  vel        := ⟨0, 0⟩
  heading    := 0
  cooldown   := 0
  hp         := 0
  score      := 0
}

def emptyProjSlot : ProjSlot := {
  alive      := false
  generation := 0
  pos        := ⟨0, 0⟩
  vel        := ⟨0, 0⟩
  ttl        := 0
  owner      := ⟨0, 0⟩
}

def GameState.empty : GameState := {
  ships       := List.replicate maxShips emptyShipSlot
  projectiles := List.replicate maxProjectiles emptyProjSlot
  tick        := 0
  rng         := 1
}

/-- Structural well-formedness: the stores have exactly their fixed capacity,
    every heading is a valid angle, and no ttl exceeds the configured maximum. -/
def WellFormed (s : GameState) : Prop :=
  s.ships.length = maxShips ∧
  s.projectiles.length = maxProjectiles ∧
  (∀ p ∈ s.projectiles, p.ttl ≤ bulletMaxAge) ∧
  (∀ sh ∈ s.ships, sh.heading < bamFullTurn)

/-- Liveness is checked before generation, so a stale handle never resolves
    even when a generation counter has wrapped. -/
def shipAlive (s : GameState) (h : Handle) : Bool :=
  match s.ships[h.index]? with
  | none    => false
  | some sh => sh.alive && sh.generation == h.generation

end NetWars
