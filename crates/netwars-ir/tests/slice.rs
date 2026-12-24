use netwars_ir::{step, Event, Input, State, StepError, Vec2, PROJECTILE_CAPACITY};

fn input(turn: i32, thrust: i32, fire: bool) -> Input {
    Input { turn, thrust, fire }
}

#[test]
fn thrust_and_shots_use_real_trigonometry() {
    for (heading, expected) in [
        (0, Vec2 { x: 65536, y: 0 }),
        (16384, Vec2 { x: 0, y: 65536 }),
        (32768, Vec2 { x: -65536, y: 0 }),
        (49152, Vec2 { x: 0, y: -65536 }),
    ] {
        let mut state = State::default();
        state.ship.heading = heading;
        let events = step(&mut state, input(0, 1024, true)).unwrap();
        assert_eq!(state.ship.vel, expected);
        assert_eq!(state.ship.pos, expected);
        assert_eq!(events.as_slice(), &[Event::Spawned(0)]);
        assert_eq!(state.projectiles[0].vel.x, expected.x * 9);
        assert_eq!(state.projectiles[0].vel.y, expected.y * 9);
        assert_eq!(state.projectiles[0].ttl, 149);
    }
}

#[test]
fn invalid_input_is_an_atomic_rejection() {
    let mut state = State {
        tick: u32::MAX,
        ..State::default()
    };
    state.ship.cooldown = 3;
    let before = state;
    for (bad, error) in [
        (input(-2049, 0, true), StepError::InvalidTurn),
        (input(2049, -1, true), StepError::InvalidTurn),
        (input(0, -1, true), StepError::InvalidThrust),
        (input(0, 1025, true), StepError::InvalidThrust),
    ] {
        assert_eq!(step(&mut state, bad), Err(error));
        assert_eq!(state, before);
    }
}

#[test]
fn capacity_is_checked_before_expiration_and_events_are_ordered() {
    let mut state = State::default();
    for p in &mut state.projectiles {
        p.alive = true;
        p.ttl = 1;
    }
    let events = step(&mut state, input(0, 0, true)).unwrap();
    assert_eq!(events.len, PROJECTILE_CAPACITY + 1);
    assert_eq!(events.values[0], Event::NoCapacity);
    for (i, event) in events.as_slice()[1..].iter().enumerate() {
        assert_eq!(*event, Event::Expired(i as u8));
    }
    assert!(state.projectiles.iter().all(|p| !p.alive));
    assert_eq!(state.ship.cooldown, 0);
    assert_eq!(
        step(&mut state, input(0, 0, true)).unwrap().as_slice(),
        &[Event::Spawned(0)]
    );
}

#[test]
fn continuous_fire_has_exact_cadence_without_capacity_rejection() {
    let mut state = State::default();
    let mut count = 0;
    for tick in 0..10_000 {
        let events = step(&mut state, input(0, 0, true)).unwrap();
        assert!(!events.as_slice().contains(&Event::NoCapacity));
        let spawned = events
            .as_slice()
            .iter()
            .filter(|e| matches!(e, Event::Spawned(_)))
            .count();
        assert_eq!(spawned, usize::from(tick % 10 == 0));
        count += spawned;
    }
    assert_eq!(count, 1000);
}

#[test]
fn machine_boundaries_are_explicit() {
    let mut state = State {
        tick: u32::MAX,
        ..State::default()
    };
    state.ship.heading = 65535;
    state.ship.pos = Vec2 {
        x: i32::MAX,
        y: i32::MIN,
    };
    state.ship.vel = Vec2 {
        x: i32::MAX,
        y: i32::MIN,
    };
    step(&mut state, input(1, 0, false)).unwrap();
    assert_eq!(state.tick, 0);
    assert_eq!(state.ship.heading, 0);
    assert_eq!(
        state.ship.pos,
        Vec2 {
            x: i32::MAX,
            y: i32::MIN
        }
    );
}

#[test]
fn motion_and_weapons_match_the_existing_single_ship_kernel() {
    use netwars_kernel::{step as old, store, types};
    let mut legacy = types::GameState::empty();
    store::spawn_ship(&mut legacy, 0, 0, 0).unwrap();
    let mut generated = State::default();
    for tick in 0..10_000 {
        let turn = if tick % 71 < 35 { -257 } else { 513 };
        let thrust = if tick % 19 == 0 { 1024 } else { 17 };
        let command = input(turn, thrust, true);
        step(&mut generated, command).unwrap();
        let mut joint = old::JointInput {
            ships: [old::ShipInput {
                turn: 0,
                thrust: 0,
                fire: false,
            }; types::MAX_SHIPS],
        };
        joint.ships[0] = old::ShipInput {
            turn: turn as i16,
            thrust: thrust as i16,
            fire: true,
        };
        old::step(&mut legacy, &joint).unwrap();
        assert_eq!(generated.tick, legacy.tick);
        let a = generated.ship;
        let b = legacy.ships[0];
        assert_eq!(
            (a.pos.x, a.pos.y, a.vel.x, a.vel.y, a.heading, a.cooldown),
            (b.pos.x, b.pos.y, b.vel.x, b.vel.y, b.heading, b.cooldown)
        );
        for (a, b) in generated.projectiles.iter().zip(&legacy.projectiles) {
            assert_eq!(
                (a.alive, a.pos.x, a.pos.y, a.vel.x, a.vel.y, a.ttl),
                (b.alive, b.pos.x, b.pos.y, b.vel.x, b.vel.y, b.ttl)
            );
        }
        assert!(legacy.projectiles[PROJECTILE_CAPACITY..]
            .iter()
            .all(|p| !p.alive));
    }
}
