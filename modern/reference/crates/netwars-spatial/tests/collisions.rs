use netwars_spatial::{
    begin_collision_tick, end_collision_tick, fighter_at, player_impact, resolve_ram, step,
    step_fighter, step_pilot, Basis, CollisionState, Flight, Input, Vec3, IMPACT_VELOCITIES,
};

#[test]
fn impact_uses_original_rng_and_selected_kick_without_changing_orientation_or_throttle() {
    let ship = Flight {
        throttle: 80,
        fire_gate: 2,
        ..Flight::default()
    };
    for (seed, after) in [(0, 22695478), (1, 2156045615)] {
        let o = player_impact(
            &ship,
            CollisionState {
                rng: seed,
                ..CollisionState::default()
            },
            IMPACT_VELOCITIES[2],
        );
        assert_eq!(
            o.state,
            Flight {
                vel: IMPACT_VELOCITIES[2],
                ..ship
            }
        );
        assert_eq!(
            o.collision,
            CollisionState {
                immunity: 8,
                control_lock: 48,
                effect_ticks: 48,
                pitch: -48,
                roll: -48,
                yaw: 0,
                rng: after,
            }
        );
        assert!(o.shot.is_none());
    }
}

#[test]
fn forced_pitch_roll_and_yaw_decay_before_rotation_but_allow_throttle_and_fire() {
    let ship = Flight {
        vel: Vec3 {
            x: -65536,
            y: 2 * 65536,
            z: 3 * 65536,
        },
        ..Flight::default()
    };
    let c = CollisionState {
        control_lock: 48,
        pitch: 9,
        roll: -10,
        yaw: 11,
        ..CollisionState::default()
    };
    let o = step_pilot(
        &ship,
        c,
        Input {
            fire: true,
            accelerate: true,
            ..Input::default()
        },
    );
    assert_eq!(
        (o.collision.pitch, o.collision.roll, o.collision.yaw),
        (8, -9, 10)
    );
    assert_eq!(
        (o.state.pitch_rate, o.state.yaw_rate, o.state.throttle),
        (8, 10, 8)
    );
    assert_eq!(
        o.state.vel, ship.vel,
        "tumble suppresses velocity correction"
    );
    assert_eq!(o.state.pos, ship.vel);
    assert_ne!(o.state.basis, ship.basis);
    let shot = o.shot.unwrap();
    assert_eq!(shot.basis, o.state.basis);
    assert_ne!(
        shot.pos, o.state.pos,
        "firing remains before position integration"
    );
}

#[test]
fn zero_lock_recovers_normal_flight_while_negative_raw_lock_has_distinct_behavior() {
    let ship = Flight {
        throttle: 64,
        ..Flight::default()
    };
    let input = Input {
        pitch_down: true,
        accelerate: true,
        fire: true,
        ..Input::default()
    };
    let c = CollisionState::default();
    let normal = step(&ship, input);
    let pilot = step_pilot(&ship, c, input);
    assert_eq!(pilot.state, normal.state);
    assert_eq!(pilot.shot, normal.shot);
    assert_eq!(pilot.collision, c);
    let raw = step_pilot(
        &ship,
        CollisionState {
            control_lock: -1,
            pitch: 48,
            ..c
        },
        input,
    );
    assert_eq!(
        raw.collision.pitch, 48,
        "negative lock must not apply or decay forced rates"
    );
    assert_eq!(raw.state.pitch_rate, 2);
    assert_eq!(
        raw.state.vel, ship.vel,
        "nonzero raw lock still skips velocity correction"
    );
}

#[test]
fn timers_run_before_controller_and_effect_counter_runs_after_new_impact() {
    let o = player_impact(
        &Flight::default(),
        CollisionState::default(),
        IMPACT_VELOCITIES[0],
    );
    let mut c = end_collision_tick(o.collision);
    assert_eq!((c.immunity, c.control_lock, c.effect_ticks), (8, 48, 47));
    let mut ship = o.state;
    for remaining in (1..48).rev() {
        c = begin_collision_tick(c);
        assert_eq!(c.control_lock, remaining);
        let o = step_pilot(&ship, c, Input::default());
        ship = o.state;
        c = end_collision_tick(o.collision);
    }
    c = begin_collision_tick(c);
    assert_eq!((c.immunity, c.control_lock), (0, 0));
    let recovered = step_pilot(&ship, c, Input::default());
    assert_eq!(recovered.state, step(&ship, Input::default()).state);
    let raw = CollisionState {
        immunity: -1,
        control_lock: -1,
        effect_ticks: -1,
        ..c
    };
    assert_eq!(end_collision_tick(begin_collision_tick(raw)), raw);
}

#[test]
fn ram_contact_damages_both_and_immunity_blocks_the_next_enemy() {
    let mut body = fighter_at(Vec3::default(), Basis::default());
    body.speed = 0;
    let body = step_fighter(&body, Vec3::default(), 1, false).state;
    let hit = resolve_ram(
        body,
        2,
        &Flight::default(),
        CollisionState::default(),
        32,
        IMPACT_VELOCITIES[0],
    );
    assert!(hit.hit);
    assert_eq!((hit.enemy_hp, hit.shields), (1, 31));
    assert_eq!(hit.state.vel, IMPACT_VELOCITIES[0]);
    let immune = resolve_ram(
        body,
        2,
        &hit.state,
        hit.collision,
        hit.shields,
        IMPACT_VELOCITIES[0],
    );
    assert!(!immune.hit);
    assert_eq!(
        (immune.enemy_hp, immune.shields, immune.collision),
        (2, 31, hit.collision)
    );
}

#[test]
fn lethal_ram_skips_tumble_rng_and_kick_but_still_destroys_the_enemy() {
    let mut body = fighter_at(Vec3::default(), Basis::default());
    body.speed = 0;
    let body = step_fighter(&body, Vec3::default(), 1, false).state;
    let ship = Flight::default();
    let c = CollisionState::default();
    let o = resolve_ram(body, 1, &ship, c, 1, IMPACT_VELOCITIES[0]);
    assert!(o.hit);
    assert_eq!(
        (o.shields, o.enemy_hp, o.enemy.phase, o.enemy.visual_scale),
        (0, 0, -1, 0)
    );
    assert_eq!(o.state, ship);
    assert_eq!(o.collision, c);
}

#[test]
fn post_ram_acquisition_uses_new_dead_scale_with_existing_normalized_projection() {
    let mut body = fighter_at(
        Vec3 {
            x: 32768,
            y: 0,
            z: 10 * 65536,
        },
        Basis::default(),
    );
    body.phase = -1;
    body.visual_scale = 0;
    assert!(netwars_spatial::fighter_contact(&Flight::default(), &body).lock);
    body.pos.x = 49152; // normalized right=192, the strict new scale-0 boundary.
    assert!(!netwars_spatial::fighter_contact(&Flight::default(), &body).lock);
}
