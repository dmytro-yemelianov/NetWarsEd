import NetWars.Step

namespace NetWars

/-- NW-M-001: a valid initial state is well-formed. -/
theorem NW_M_001 : WellFormed (GameState.empty) := by
  unfold WellFormed GameState.empty maxShips maxProjectiles bulletMaxAge
  refine ⟨by decide, by decide, ?_, ?_⟩
  · intro p hp
    simp only [List.mem_replicate] at hp
    rcases hp with ⟨_, rfl⟩
    unfold emptyProjSlot
    decide
  · intro sh hsh
    simp only [List.mem_replicate] at hsh
    rcases hsh with ⟨_, rfl⟩
    unfold emptyShipSlot bamFullTurn
    decide

-- ============================================================================
-- Helpers for NW-M-002: Preservation of structural invariants and RNG
-- ============================================================================

theorem allocProj_length (projs : List ProjSlot) (pos vel : Vec2) (owner : Handle)
    (projs' : List ProjSlot) (h : Handle)
    (hall : allocProj projs pos vel owner = some (projs', h)) :
    projs'.length = projs.length := by
  induction projs generalizing projs' h with
  | nil => contradiction
  | cons p ps ih =>
    dsimp [allocProj] at hall
    split at hall
    · cases hall
      rfl
    · cases heq : allocProj ps pos vel owner with
      | none =>
        rw [heq] at hall
        contradiction
      | some res =>
        rcases res with ⟨ps_sub, h_sub⟩
        rw [heq] at hall
        dsimp at hall
        cases hall
        dsimp
        rw [ih ps_sub h_sub heq]

theorem allocProj_ttl (projs : List ProjSlot) (pos vel : Vec2) (owner : Handle)
    (projs' : List ProjSlot) (h : Handle)
    (h_ttl : ∀ p ∈ projs, p.ttl ≤ bulletMaxAge)
    (hall : allocProj projs pos vel owner = some (projs', h)) :
    ∀ p ∈ projs', p.ttl ≤ bulletMaxAge := by
  induction projs generalizing projs' h with
  | nil => contradiction
  | cons p ps ih =>
    dsimp [allocProj] at hall
    split at hall
    · cases hall
      intro x hx
      cases hx with
      | head =>
        dsimp
        exact Nat.le_refl _
      | tail _ hx_tail =>
        exact h_ttl x (List.mem_cons_of_mem p hx_tail)
    · cases heq : allocProj ps pos vel owner with
      | none =>
        rw [heq] at hall
        contradiction
      | some res =>
        rcases res with ⟨ps_sub, h_sub⟩
        rw [heq] at hall
        dsimp at hall
        cases hall
        intro x hx
        cases hx with
        | head =>
          exact h_ttl p (List.Mem.head ps)
        | tail _ hx_tail =>
          apply ih ps_sub h_sub (fun y hy => h_ttl y (List.mem_cons_of_mem p hy)) heq x hx_tail

theorem stepShipWeapon_heading (i : Nat) (sh : ShipSlot) (inp : ShipInput) (projs : List ProjSlot) :
    (stepShipWeapon i sh inp projs).1.heading = sh.heading := by
  dsimp [stepShipWeapon]
  split <;> try rfl
  split <;> try rfl
  split <;> try rfl
  split <;> rfl

theorem stepShipWeapon_projs_length (i : Nat) (sh : ShipSlot) (inp : ShipInput) (projs : List ProjSlot) :
    (stepShipWeapon i sh inp projs).2.1.length = projs.length := by
  dsimp [stepShipWeapon]
  split
  · rfl
  · split
    · split
      · rfl
      · split
        · rename_i projsNew ph heq
          exact allocProj_length projs _ _ _ projsNew ph heq
        · rfl
    · rfl

theorem stepShipWeapon_projs_ttl (i : Nat) (sh : ShipSlot) (inp : ShipInput) (projs : List ProjSlot)
    (httl : ∀ p ∈ projs, p.ttl ≤ bulletMaxAge) :
    ∀ p ∈ (stepShipWeapon i sh inp projs).2.1, p.ttl ≤ bulletMaxAge := by
  dsimp [stepShipWeapon]
  split <;> try exact httl
  split <;> try exact httl
  split <;> try exact httl
  split
  · rename_i projsNew ph heq
    exact allocProj_ttl projs _ _ _ projsNew ph httl heq
  · exact httl

theorem weaponPhaseHelper_length (i : Nat) (ships : List ShipSlot) (inputs : List ShipInput)
    (projs : List ProjSlot) :
    (weaponPhaseHelper i ships inputs projs).1.length = ships.length ∧
    (weaponPhaseHelper i ships inputs projs).2.1.length = projs.length := by
  induction ships generalizing i inputs projs with
  | nil =>
    dsimp [weaponPhaseHelper]
    exact ⟨rfl, rfl⟩
  | cons sh rest ih =>
    cases inputs with
    | nil =>
      dsimp [weaponPhaseHelper]
      exact ⟨rfl, rfl⟩
    | cons inp inps =>
      dsimp [weaponPhaseHelper]
      have ih_res := ih (i + 1) inps (stepShipWeapon i sh inp projs).2.1
      have hlen := stepShipWeapon_projs_length i sh inp projs
      refine ⟨by simp [ih_res.1], ?_⟩
      rw [ih_res.2, hlen]

theorem weaponPhaseHelper_headings (i : Nat) (ships : List ShipSlot) (inputs : List ShipInput)
    (projs : List ProjSlot) (hhead : ∀ s ∈ ships, s.heading < bamFullTurn) :
    ∀ s ∈ (weaponPhaseHelper i ships inputs projs).1, s.heading < bamFullTurn := by
  induction ships generalizing i inputs projs with
  | nil =>
    dsimp [weaponPhaseHelper]
    intro s hs
    contradiction
  | cons sh rest ih =>
    cases inputs with
    | nil =>
      dsimp [weaponPhaseHelper]
      exact hhead
    | cons inp inps =>
      dsimp [weaponPhaseHelper]
      intro s hs
      cases hs with
      | head =>
        have h1 := stepShipWeapon_heading i sh inp projs
        rw [h1]
        exact hhead sh (List.Mem.head rest)
      | tail _ htail =>
        apply ih (i + 1) inps (stepShipWeapon i sh inp projs).2.1 (fun x hx => hhead x (List.Mem.tail sh hx)) s htail

theorem weaponPhaseHelper_projs_ttl (i : Nat) (ships : List ShipSlot) (inputs : List ShipInput)
    (projs : List ProjSlot) (httl : ∀ p ∈ projs, p.ttl ≤ bulletMaxAge) :
    ∀ p ∈ (weaponPhaseHelper i ships inputs projs).2.1, p.ttl ≤ bulletMaxAge := by
  induction ships generalizing i inputs projs with
  | nil =>
    dsimp [weaponPhaseHelper]
    exact httl
  | cons sh rest ih =>
    cases inputs with
    | nil =>
      dsimp [weaponPhaseHelper]
      exact httl
    | cons inp inps =>
      dsimp [weaponPhaseHelper]
      have hstep := stepShipWeapon_projs_ttl i sh inp projs httl
      exact ih (i + 1) inps (stepShipWeapon i sh inp projs).2.1 hstep

theorem stepProjectile_ttl (idx : Nat) (p : ProjSlot)
    (httl : p.ttl ≤ bulletMaxAge) :
    (stepProjectile idx p).1.ttl ≤ bulletMaxAge := by
  dsimp [stepProjectile]
  split
  · exact httl
  · split
    · dsimp
      decide
    · dsimp
      omega

theorem projectilePhaseHelper_length (idx : Nat) (projs : List ProjSlot) :
    (projectilePhaseHelper idx projs).1.length = projs.length := by
  induction projs generalizing idx with
  | nil => rfl
  | cons p ps ih =>
    dsimp [projectilePhaseHelper]
    simp [ih]

theorem projectilePhaseHelper_ttl (idx : Nat) (projs : List ProjSlot)
    (httl : ∀ p ∈ projs, p.ttl ≤ bulletMaxAge) :
    ∀ p ∈ (projectilePhaseHelper idx projs).1, p.ttl ≤ bulletMaxAge := by
  induction projs generalizing idx with
  | nil =>
    dsimp [projectilePhaseHelper]
    intro p hp
    contradiction
  | cons p ps ih =>
    dsimp [projectilePhaseHelper]
    intro x hx
    cases hx with
    | head =>
      exact stepProjectile_ttl idx p (httl p (List.Mem.head ps))
    | tail _ htail =>
      apply ih (idx + 1) (fun y hy => httl y (List.Mem.tail p hy)) x htail

theorem modifyAt_heading (idx : Nat) (f : ShipSlot → ShipSlot) (ships : List ShipSlot)
    (hf : ∀ s, (f s).heading = s.heading)
    (hhead : ∀ s ∈ ships, s.heading < bamFullTurn) :
    ∀ s ∈ modifyAt idx f ships, s.heading < bamFullTurn := by
  induction ships generalizing idx with
  | nil =>
    cases idx <;> intro s hs <;> contradiction
  | cons sh rest ih =>
    cases idx with
    | zero =>
      dsimp [modifyAt]
      intro s hs
      cases hs with
      | head =>
        rw [hf]
        exact hhead sh (List.Mem.head rest)
      | tail _ htail =>
        exact hhead s (List.Mem.tail sh htail)
    | succ n =>
      dsimp [modifyAt]
      intro s hs
      cases hs with
      | head =>
        exact hhead sh (List.Mem.head rest)
      | tail _ htail =>
        apply ih n (fun x hx => hhead x (List.Mem.tail sh hx)) s htail

theorem applyDamage_length (targetIdx : Nat) (ships : List ShipSlot) :
    (applyDamage targetIdx ships).length = ships.length :=
  modifyAt_length targetIdx _ ships

theorem applyDamage_heading (targetIdx : Nat) (ships : List ShipSlot)
    (hhead : ∀ s ∈ ships, s.heading < bamFullTurn) :
    ∀ s ∈ applyDamage targetIdx ships, s.heading < bamFullTurn :=
  modifyAt_heading targetIdx _ ships (by intro; rfl) hhead

theorem checkDestroy_length (targetIdx : Nat) (targetH : Handle) (ships : List ShipSlot) :
    (checkDestroy targetIdx targetH ships).1.length = ships.length := by
  dsimp [checkDestroy]
  split
  · split
    · exact modifyAt_length targetIdx _ ships
    · rfl
  · rfl

theorem checkDestroy_heading (targetIdx : Nat) (targetH : Handle) (ships : List ShipSlot)
    (hhead : ∀ s ∈ ships, s.heading < bamFullTurn) :
    ∀ s ∈ (checkDestroy targetIdx targetH ships).1, s.heading < bamFullTurn := by
  dsimp [checkDestroy]
  split
  · split
    · exact modifyAt_heading targetIdx _ ships (by intro; rfl) hhead
    · exact hhead
  · exact hhead

theorem applyScore_length (owner : Handle) (ships : List ShipSlot) :
    (applyScore owner ships).1.length = ships.length := by
  dsimp [applyScore]
  split
  · split
    · exact modifyAt_length owner.index _ ships
    · rfl
  · rfl

theorem applyScore_heading (owner : Handle) (ships : List ShipSlot)
    (hhead : ∀ s ∈ ships, s.heading < bamFullTurn) :
    ∀ s ∈ (applyScore owner ships).1, s.heading < bamFullTurn := by
  dsimp [applyScore]
  split
  · split
    · exact modifyAt_heading owner.index _ ships (by intro; rfl) hhead
    · exact hhead
  · exact hhead

theorem applyHitToShips_length (targetIdx : Nat) (owner : Handle) (ships : List ShipSlot) :
    (applyHitToShips targetIdx owner ships).1.length = ships.length := by
  dsimp [applyHitToShips]
  split <;> split
  · rw [checkDestroy_length, applyDamage_length]
  · rw [applyScore_length, checkDestroy_length, applyDamage_length]
  · rw [checkDestroy_length, applyDamage_length]
  · rw [applyScore_length, checkDestroy_length, applyDamage_length]

theorem applyHitToShips_heading (targetIdx : Nat) (owner : Handle) (ships : List ShipSlot)
    (hhead : ∀ s ∈ ships, s.heading < bamFullTurn) :
    ∀ s ∈ (applyHitToShips targetIdx owner ships).1, s.heading < bamFullTurn := by
  dsimp [applyHitToShips]
  have h_dmg := applyDamage_heading targetIdx ships hhead
  split <;> split
  · exact checkDestroy_heading _ _ _ h_dmg
  · exact applyScore_heading _ _ (checkDestroy_heading _ _ _ h_dmg)
  · exact checkDestroy_heading _ _ _ h_dmg
  · exact applyScore_heading _ _ (checkDestroy_heading _ _ _ h_dmg)

theorem stepCollision_ttl (pidx : Nat) (p : ProjSlot) (ships : List ShipSlot)
    (httl : p.ttl ≤ bulletMaxAge) :
    (stepCollision pidx p ships).1.ttl ≤ bulletMaxAge := by
  dsimp [stepCollision]
  split
  · exact httl
  · split
    · exact httl
    · dsimp
      exact httl

theorem stepCollision_ships_length (pidx : Nat) (p : ProjSlot) (ships : List ShipSlot) :
    (stepCollision pidx p ships).2.1.length = ships.length := by
  dsimp [stepCollision]
  split
  · rfl
  · split
    · rfl
    · dsimp
      exact applyHitToShips_length _ _ _

theorem stepCollision_ships_heading (pidx : Nat) (p : ProjSlot) (ships : List ShipSlot)
    (hhead : ∀ s ∈ ships, s.heading < bamFullTurn) :
    ∀ s ∈ (stepCollision pidx p ships).2.1, s.heading < bamFullTurn := by
  dsimp [stepCollision]
  split
  · exact hhead
  · split
    · exact hhead
    · dsimp
      exact applyHitToShips_heading _ _ _ hhead

theorem collisionPhaseHelper_length (pidx : Nat) (projs : List ProjSlot) (ships : List ShipSlot) :
    (collisionPhaseHelper pidx projs ships).1.length = projs.length ∧
    (collisionPhaseHelper pidx projs ships).2.1.length = ships.length := by
  induction projs generalizing pidx ships with
  | nil =>
    dsimp [collisionPhaseHelper]
    exact ⟨rfl, rfl⟩
  | cons p ps ih =>
    dsimp [collisionPhaseHelper]
    have ih_res := ih (pidx + 1) (stepCollision pidx p ships).2.1
    have hlen := stepCollision_ships_length pidx p ships
    refine ⟨by simp [ih_res.1], ?_⟩
    rw [ih_res.2, hlen]

theorem collisionPhaseHelper_ttl (pidx : Nat) (projs : List ProjSlot) (ships : List ShipSlot)
    (httl : ∀ p ∈ projs, p.ttl ≤ bulletMaxAge) :
    ∀ p ∈ (collisionPhaseHelper pidx projs ships).1, p.ttl ≤ bulletMaxAge := by
  induction projs generalizing pidx ships with
  | nil =>
    dsimp [collisionPhaseHelper]
    intro p hp
    contradiction
  | cons p ps ih =>
    dsimp [collisionPhaseHelper]
    intro x hx
    cases hx with
    | head =>
      exact stepCollision_ttl pidx p ships (httl p (List.Mem.head ps))
    | tail _ htail =>
      apply ih (pidx + 1) (stepCollision pidx p ships).2.1 (fun y hy => httl y (List.Mem.tail p hy)) x htail

theorem collisionPhaseHelper_heading (pidx : Nat) (projs : List ProjSlot) (ships : List ShipSlot)
    (hhead : ∀ s ∈ ships, s.heading < bamFullTurn) :
    ∀ s ∈ (collisionPhaseHelper pidx projs ships).2.1, s.heading < bamFullTurn := by
  induction projs generalizing pidx ships with
  | nil =>
    dsimp [collisionPhaseHelper]
    exact hhead
  | cons p ps ih =>
    dsimp [collisionPhaseHelper]
    have hstep := stepCollision_ships_heading pidx p ships hhead
    exact ih (pidx + 1) (stepCollision pidx p ships).2.1 hstep

/-- NW-M-002: step preserves structural invariants, and in the spike profile
    it leaves the RNG state untouched. -/
theorem NW_M_002 (s : GameState) (j : JointInput) (s' : GameState) (es : List Event)
    (hwf : WellFormed s) (h : step s j = some (s', es)) :
    WellFormed s' ∧ s'.rng = s.rng := by
  unfold step at h
  split at h
  · cases h
    dsimp [stepPhases]
    rcases hwf with ⟨h_ships_len, h_projs_len, h_ttl, h_headings⟩
    have h_mot_len : (motionPhaseShips s.ships j.ships).length = maxShips := by
      rw [motionPhaseShips_length, h_ships_len]
    have h_mot_head : ∀ sh ∈ motionPhaseShips s.ships j.ships, sh.heading < bamFullTurn :=
      motionPhaseShips_headings s.ships j.ships h_headings
    have h_wp_len := weaponPhaseHelper_length 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles
    have h_wp_head := weaponPhaseHelper_headings 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles h_mot_head
    have h_wp_ttl := weaponPhaseHelper_projs_ttl 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles h_ttl
    have h_pp_len := projectilePhaseHelper_length 0 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).2.1
    have h_pp_ttl := projectilePhaseHelper_ttl 0 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).2.1 h_wp_ttl
    have h_cp_len := collisionPhaseHelper_length 0 (projectilePhaseHelper 0 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).2.1).1 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).1
    have h_cp_ttl := collisionPhaseHelper_ttl 0 (projectilePhaseHelper 0 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).2.1).1 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).1 h_pp_ttl
    have h_cp_head := collisionPhaseHelper_heading 0 (projectilePhaseHelper 0 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).2.1).1 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).1 h_wp_head
    refine ⟨⟨?_, ?_, ?_, ?_⟩, rfl⟩
    · rw [h_cp_len.2, h_wp_len.1, h_mot_len]
    · rw [h_cp_len.1, h_pp_len, h_wp_len.2, h_projs_len]
    · exact h_cp_ttl
    · exact h_cp_head
  · contradiction

-- ============================================================================
-- Helpers for NW-M-005: Single hit per projectile per step
-- ============================================================================

@[simp]
theorem hitCount_nil (p : Handle) : hitCount [] p = 0 := rfl

theorem hitCount_append (es1 es2 : List Event) (p : Handle) :
    hitCount (es1 ++ es2) p = hitCount es1 p + hitCount es2 p := by
  dsimp [hitCount]
  exact List.countP_append

theorem hitCount_cons_hit (ph th : Handle) (es : List Event) (p : Handle) :
    hitCount (Event.hit ph th :: es) p = (if ph == p then 1 else 0) + hitCount es p := by
  unfold hitCount
  rw [List.countP_cons]
  dsimp
  split <;> omega

theorem hitCount_cons_non_hit (e : Event) (es : List Event) (p : Handle)
    (h : ∀ ph th, e ≠ Event.hit ph th) :
    hitCount (e :: es) p = hitCount es p := by
  dsimp [hitCount]
  cases e with
  | hit ph th => exfalso; exact h ph th rfl
  | _ => rfl

@[simp]
theorem hitCount_projectileSpawned (o proj : Handle) (es : List Event) (p : Handle) :
    hitCount (Event.projectileSpawned o proj :: es) p = hitCount es p :=
  hitCount_cons_non_hit _ es p (by intro _ _ heq; contradiction)

@[simp]
theorem hitCount_projectileExpired (proj : Handle) (es : List Event) (p : Handle) :
    hitCount (Event.projectileExpired proj :: es) p = hitCount es p :=
  hitCount_cons_non_hit _ es p (by intro _ _ heq; contradiction)

@[simp]
theorem hitCount_shipDestroyed (sh : Handle) (es : List Event) (p : Handle) :
    hitCount (Event.shipDestroyed sh :: es) p = hitCount es p :=
  hitCount_cons_non_hit _ es p (by intro _ _ heq; contradiction)

@[simp]
theorem hitCount_scoreChanged (sh : Handle) (sc : Int) (es : List Event) (p : Handle) :
    hitCount (Event.scoreChanged sh sc :: es) p = hitCount es p :=
  hitCount_cons_non_hit _ es p (by intro _ _ heq; contradiction)

@[simp]
theorem hitCount_fireRejected (sh : Handle) (r : FireReject) (es : List Event) (p : Handle) :
    hitCount (Event.fireRejected sh r :: es) p = hitCount es p :=
  hitCount_cons_non_hit _ es p (by intro _ _ heq; contradiction)

theorem stepShipWeapon_hitCount (i : Nat) (sh : ShipSlot) (inp : ShipInput) (projs : List ProjSlot) (p : Handle) :
    hitCount (stepShipWeapon i sh inp projs).2.2 p = 0 := by
  dsimp [stepShipWeapon]
  split
  · rfl
  · split
    · split
      · simp
      · split
        · simp
        · simp
    · rfl

theorem weaponPhaseHelper_hitCount (i : Nat) (ships : List ShipSlot) (inputs : List ShipInput)
    (projs : List ProjSlot) (p : Handle) :
    hitCount (weaponPhaseHelper i ships inputs projs).2.2 p = 0 := by
  induction ships generalizing i inputs projs with
  | nil => rfl
  | cons sh rest ih =>
    cases inputs with
    | nil => rfl
    | cons inp inps =>
      dsimp [weaponPhaseHelper]
      rw [hitCount_append]
      have h1 := stepShipWeapon_hitCount i sh inp projs p
      have h2 := ih (i + 1) inps (stepShipWeapon i sh inp projs).2.1
      rw [h1, h2]

theorem stepProjectile_hitCount (idx : Nat) (proj : ProjSlot) (p : Handle) :
    hitCount (stepProjectile idx proj).2 p = 0 := by
  dsimp [stepProjectile]
  split
  · rfl
  · split
    · simp
    · rfl

theorem projectilePhaseHelper_hitCount (idx : Nat) (projs : List ProjSlot) (p : Handle) :
    hitCount (projectilePhaseHelper idx projs).2 p = 0 := by
  induction projs generalizing idx with
  | nil => rfl
  | cons q qs ih =>
    dsimp [projectilePhaseHelper]
    rw [hitCount_append]
    have h1 := stepProjectile_hitCount idx q p
    have h2 := ih (idx + 1)
    rw [h1, h2]

theorem checkDestroy_hitCount (targetIdx : Nat) (targetH : Handle) (ships : List ShipSlot) (p : Handle) :
    hitCount (checkDestroy targetIdx targetH ships).2 p = 0 := by
  dsimp [checkDestroy]
  split
  · split
    · simp
    · rfl
  · rfl

theorem applyScore_hitCount (owner : Handle) (ships : List ShipSlot) (p : Handle) :
    hitCount (applyScore owner ships).2 p = 0 := by
  dsimp [applyScore]
  split
  · split
    · simp
    · rfl
  · rfl

theorem applyHitToShips_hitCount (targetIdx : Nat) (owner : Handle) (ships : List ShipSlot) (p : Handle) :
    hitCount (applyHitToShips targetIdx owner ships).2 p = 0 := by
  dsimp [applyHitToShips]
  split <;> split
  · exact checkDestroy_hitCount _ _ _ _
  · rw [hitCount_append, checkDestroy_hitCount, applyScore_hitCount]
  · exact checkDestroy_hitCount _ _ _ _
  · rw [hitCount_append, checkDestroy_hitCount, applyScore_hitCount]

theorem stepCollision_hitCount_le (pidx : Nat) (q : ProjSlot) (ships : List ShipSlot) (p : Handle) :
    hitCount (stepCollision pidx q ships).2.2 p ≤ 1 := by
  dsimp [stepCollision]
  split
  · exact Nat.zero_le 1
  · split
    · exact Nat.zero_le 1
    · rename_i tidx tsh hfind
      rw [hitCount_cons_hit]
      have h_ships := applyHitToShips_hitCount tidx q.owner ships p
      rw [h_ships]
      split <;> decide

theorem stepCollision_hitCount_eq_zero_of_ne (pidx : Nat) (q : ProjSlot) (ships : List ShipSlot) (p : Handle)
    (hne : pidx ≠ p.index) :
    hitCount (stepCollision pidx q ships).2.2 p = 0 := by
  dsimp [stepCollision]
  split
  · rfl
  · split
    · rfl
    · rename_i tidx tsh hfind
      rw [hitCount_cons_hit]
      have h_ships := applyHitToShips_hitCount tidx q.owner ships p
      rw [h_ships]
      have h_beq : (({ index := pidx, generation := q.generation } : Handle) == p) = false := by
        by_cases h : ({ index := pidx, generation := q.generation } : Handle) == p
        · exfalso
          simp only [beq_iff_eq] at h
          cases h
          exact hne rfl
        · simp only [Bool.not_eq_true] at h
          exact h
      rw [h_beq]
      rfl

theorem collisionPhaseHelper_hitCount_eq_zero_of_gt (pidx : Nat) (projs : List ProjSlot) (ships : List ShipSlot)
    (p : Handle) (hgt : p.index < pidx) :
    hitCount (collisionPhaseHelper pidx projs ships).2.2 p = 0 := by
  induction projs generalizing pidx ships with
  | nil => rfl
  | cons q qs ih =>
    dsimp [collisionPhaseHelper]
    rw [hitCount_append]
    have hne : pidx ≠ p.index := by omega
    have h1 := stepCollision_hitCount_eq_zero_of_ne pidx q ships p hne
    have hgt' : p.index < pidx + 1 := by omega
    have h2 := ih (pidx + 1) (stepCollision pidx q ships).2.1 hgt'
    rw [h1, h2]

theorem collisionPhaseHelper_hitCount_le_one (pidx : Nat) (projs : List ProjSlot) (ships : List ShipSlot)
    (p : Handle) :
    hitCount (collisionPhaseHelper pidx projs ships).2.2 p ≤ 1 := by
  induction projs generalizing pidx ships with
  | nil =>
    dsimp [collisionPhaseHelper, hitCount]
    decide
  | cons q qs ih =>
    dsimp [collisionPhaseHelper]
    rw [hitCount_append]
    by_cases heq : pidx = p.index
    · have h1 := stepCollision_hitCount_le pidx q ships p
      have hgt : p.index < pidx + 1 := by omega
      have h2 := collisionPhaseHelper_hitCount_eq_zero_of_gt (pidx + 1) qs (stepCollision pidx q ships).2.1 p hgt
      rw [h2, Nat.add_zero]
      exact h1
    · have h1 := stepCollision_hitCount_eq_zero_of_ne pidx q ships p heq
      have h2 := ih (pidx + 1) (stepCollision pidx q ships).2.1
      rw [h1, Nat.zero_add]
      exact h2

/-- NW-M-005: a single projectile produces at most one hit per step. -/
theorem NW_M_005 (s : GameState) (j : JointInput) (s' : GameState) (es : List Event)
    (_ : WellFormed s) (h : step s j = some (s', es)) (p : Handle) :
    hitCount es p ≤ 1 := by
  unfold step at h
  split at h
  · cases h
    dsimp [stepPhases]
    repeat rw [hitCount_append]
    have hw := weaponPhaseHelper_hitCount 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles p
    have hp := projectilePhaseHelper_hitCount 0 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).2.1 p
    have hc := collisionPhaseHelper_hitCount_le_one 0 (projectilePhaseHelper 0 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).2.1).1 (weaponPhaseHelper 0 (motionPhaseShips s.ships j.ships) j.ships s.projectiles).1 p
    rw [hw, hp]
    rw [Nat.add_zero, Nat.zero_add]
    exact hc
  · contradiction

end NetWars
