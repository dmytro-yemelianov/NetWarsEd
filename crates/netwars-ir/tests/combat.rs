use netwars_ir::combat::*;

fn ship(state: &mut State, slot: usize, x: i32) -> ShipHandle {
    spawn_ship(state, slot, Vec2 { x, y: 0 }, 0).unwrap()
}

fn bullet(state: &mut State, slot: usize, owner: ShipHandle, x: i32) {
    state.projectiles[slot] = Projectile {
        alive: true,
        generation: 1,
        pos: Vec2 { x, y: 0 },
        ttl: 10,
        owner,
        ..Projectile::default()
    };
}

#[test]
fn lowest_target_is_hit_once_and_events_follow_damage_order() {
    let mut state = State::default();
    let owner = ship(&mut state, 0, -1000 * 65536);
    let first = ship(&mut state, 1, 0);
    ship(&mut state, 2, 0);
    state.ships[1].hp = 1;
    bullet(&mut state, 0, owner, 0);
    let projectile = ProjectileHandle {
        slot: 0,
        generation: 1,
    };
    let events = step(&mut state, &JointInput::default()).unwrap();
    assert_eq!(
        events.as_slice(),
        &[
            Event::Hit {
                projectile,
                target: first
            },
            Event::Destroyed(first),
            Event::ScoreChanged {
                player: owner.slot,
                score: 1
            },
        ]
    );
    assert_eq!(state.ships[2].hp, 4);
    assert!(!projectile_alive(&state, projectile));
    assert_eq!(state.scores, [1, 0, 0, 0]);
}

#[test]
fn last_shots_can_mutually_destroy_ships_and_score_dead_players() {
    let mut state = State::default();
    let a = ship(&mut state, 0, -1000 * 65536);
    let b = ship(&mut state, 1, 1000 * 65536);
    state.ships[0].hp = 1;
    state.ships[1].hp = 1;
    bullet(&mut state, 0, a, 1000 * 65536);
    bullet(&mut state, 1, b, -1000 * 65536);
    let events = step(&mut state, &JointInput::default()).unwrap();
    assert_eq!(events.len(), 6);
    assert!(!ship_alive(&state, a));
    assert!(!ship_alive(&state, b));
    assert_eq!(state.scores, [1, 1, 0, 0]);
    assert_eq!(
        events.as_slice()[5],
        Event::ScoreChanged {
            player: b.slot,
            score: 1
        }
    );
}

#[test]
fn ship_identity_is_separate_from_persistent_player_score() {
    let mut state = State::default();
    let old = ship(&mut state, 2, -1000 * 65536);
    ship(&mut state, 1, 1000 * 65536);
    state.ships[1].hp = 1;
    state.ships[2].alive = false;
    state.scores[2] = 7;
    let new = ship(&mut state, 2, -1000 * 65536);
    assert_ne!(old, new);
    assert!(!ship_alive(&state, old));
    assert_eq!(state.scores[2], 7);
    bullet(&mut state, 0, old, 1000 * 65536);
    step(&mut state, &JointInput::default()).unwrap();
    assert_eq!(state.scores[2], 8);
}

#[test]
fn owner_immunity_uses_ship_identity_and_self_kills_award_no_points() {
    let mut state = State::default();
    let old = ship(&mut state, 0, 0);
    bullet(&mut state, 0, old, 0);
    assert!(step(&mut state, &JointInput::default()).unwrap().is_empty());
    assert_eq!(state.ships[0].hp, 4);
    state.ships[0].alive = false;
    let new = ship(&mut state, 0, 0);
    state.ships[0].hp = 1;
    let events = step(&mut state, &JointInput::default()).unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events.as_slice()[1], Event::Destroyed(new));
    assert_eq!(state.scores, [0; MAX_SHIPS]);
}

#[test]
fn contact_is_inclusive_and_outside_the_radius_misses() {
    for (distance, expected_hp) in [(126, 3), (127, 4)] {
        let mut state = State::default();
        let owner = ship(&mut state, 0, -1000 * 65536);
        ship(&mut state, 1, 0);
        bullet(&mut state, 0, owner, distance * 65536);
        step(&mut state, &JointInput::default()).unwrap();
        assert_eq!(state.ships[1].hp, expected_hp);
    }
}

#[test]
fn identity_exhaustion_retires_slots_instead_of_wrapping() {
    let mut state = State::default();
    let stale = ship(&mut state, 0, 0);
    for _ in 0..65_536 {
        state.ships[0].alive = false;
        ship(&mut state, 0, 0);
    }
    assert!(!ship_alive(&state, stale));
    state.ships[0].alive = false;
    state.ships[0].generation = u32::MAX;
    let before = state;
    assert_eq!(
        spawn_ship(&mut state, 0, Vec2::default(), 0),
        Err(StepError::GenerationExhausted)
    );
    assert_eq!(state, before);
    assert_eq!(
        spawn_ship(&mut state, MAX_SHIPS, Vec2::default(), 0),
        Err(StepError::InvalidSlot)
    );
    assert_eq!(state, before);

    ship(&mut state, 1, 0);
    for p in &mut state.projectiles {
        p.generation = u32::MAX;
    }
    let mut input = JointInput::default();
    input.ships[1].fire = true;
    let events = step(&mut state, &input).unwrap();
    assert!(matches!(events.as_slice(), [Event::NoCapacity(_)]));
    assert!(state
        .projectiles
        .iter()
        .all(|p| !p.alive && p.generation == u32::MAX));
}

#[test]
fn all_players_are_validated_before_any_mutation() {
    let mut state = State {
        tick: u32::MAX,
        ..State::default()
    };
    ship(&mut state, 0, 0);
    let before = state;
    let mut input = JointInput::default();
    input.ships[0].fire = true;
    input.ships[3].thrust = 1025;
    assert_eq!(step(&mut state, &input), Err(StepError::InvalidThrust));
    assert_eq!(state, before);
    input.ships[0].turn = -2049;
    assert_eq!(step(&mut state, &input), Err(StepError::InvalidTurn));
    assert_eq!(state, before);
}

#[test]
fn full_store_rejects_all_shots_before_ordered_expiration() {
    let mut state = State::default();
    let mut input = JointInput::default();
    for i in 0..MAX_SHIPS {
        ship(&mut state, i, i as i32 * 1000 * 65536);
        input.ships[i].fire = true;
    }
    for p in &mut state.projectiles {
        p.alive = true;
        p.ttl = 1;
    }
    let events = step(&mut state, &input).unwrap();
    assert_eq!(events.len(), MAX_SHIPS + MAX_PROJECTILES);
    for (i, e) in events.as_slice()[..MAX_SHIPS].iter().enumerate() {
        assert!(matches!(e, Event::NoCapacity(h) if h.slot.get() == i));
    }
    for (i, e) in events.as_slice()[MAX_SHIPS..].iter().enumerate() {
        assert!(matches!(e, Event::Expired(h) if usize::from(h.slot) == i));
    }
}

#[test]
fn hp_score_and_tick_boundaries_do_not_panic_or_wrap_scores() {
    let mut state = State {
        tick: u32::MAX,
        ..State::default()
    };
    let owner = ship(&mut state, 0, -1000 * 65536);
    ship(&mut state, 1, 0);
    state.ships[1].hp = i32::MIN;
    state.scores[0] = i32::MAX;
    bullet(&mut state, 0, owner, 0);
    step(&mut state, &JointInput::default()).unwrap();
    assert_eq!(state.tick, 0);
    assert_eq!(state.ships[1].hp, i32::MIN);
    assert_eq!(state.scores[0], i32::MAX);
}
