use netwars_spatial::{
    guard_at, step_enemy, step_guard, Axis3, Basis, CollisionState, Flight, Target, Vec3, GUARD_HP,
    IMPACT_VELOCITIES,
};
fn facing_player() -> Basis {
    Basis {
        forward: Axis3 {
            x: 0,
            y: 0,
            z: -16384,
        },
        right: Axis3 {
            x: -16384,
            y: 0,
            z: 0,
        },
        up: Axis3 {
            x: 0,
            y: 16384,
            z: 0,
        },
    }
}
fn at(z: i64) -> netwars_spatial::Guard {
    guard_at(
        Vec3 {
            x: 0,
            y: 0,
            z: z * 65536,
        },
        facing_player(),
    )
}
#[test]
fn guard_uses_recovered_parameters_and_steers_to_waypoint_independently_of_player() {
    let mut g = at(5000);
    g.speed = 500;
    assert_eq!(
        (GUARD_HP, g.speed_limit, g.turn_limit, g.acceleration),
        (4, 1100, 32, 0)
    );
    let o = step_guard(
        &g,
        Vec3 {
            x: 10000 * 65536,
            y: 10000 * 65536,
            z: 0,
        },
        1,
        true,
        Vec3::default(),
    );
    assert_eq!((o.state.speed, o.state.phase), (1100, 0));
    assert_eq!(o.state.pos.z, (5000 - 275) * 65536);
    assert_eq!(o.state.basis, g.basis);
    assert!(o.shot.is_none());
}
#[test]
fn guard_braking_can_overshoot_negative_and_transition_does_not_fire_until_next_update() {
    let mut g = at(2000);
    g.speed = 50;
    let o = step_guard(&g, Vec3::default(), 1, true, Vec3::default());
    assert_eq!((o.state.speed, o.state.phase), (-50, 0));
    assert_eq!(o.state.pos.z, g.pos.z + 819200);
    let o = step_guard(&o.state, Vec3::default(), 3, true, Vec3::default());
    assert_eq!((o.state.speed, o.state.phase), (0, 1));
    assert!(
        o.shot.is_none(),
        "phase 0 must not fall through into the attack branch"
    );
    let o = step_guard(&o.state, Vec3::default(), 5, true, Vec3::default());
    assert!(o.shot.is_some());
    assert_eq!((o.state.speed, o.state.phase), (0, 1));
}
#[test]
fn waypoint_alignment_has_strict_256_band_and_retains_zero_to_one_turn_quirk() {
    let mut g = guard_at(Vec3::default(), Basis::default());
    g.speed = 0;
    g.speed_limit = 0;
    for x in [-255, 0, 255] {
        let o = step_guard(
            &g,
            Vec3::default(),
            1,
            true,
            Vec3 {
                x: x * 65536,
                y: 0,
                z: 8192 * 65536,
            },
        );
        assert_eq!((o.state.pitch_rate, o.state.yaw_rate), (0, 0));
    }
    for (x, yaw) in [(-256, -2), (256, 2)] {
        let o = step_guard(
            &g,
            Vec3::default(),
            1,
            true,
            Vec3 {
                x: x * 65536,
                y: 0,
                z: 8192 * 65536,
            },
        );
        assert_eq!((o.state.pitch_rate, o.state.yaw_rate), (1, yaw));
    }
}
#[test]
fn settled_guard_fires_on_odd_shared_ticks_with_free_slot_without_chase_evade_switch() {
    let mut g = at(4500);
    g.speed = 0;
    g.phase = 1;
    g.visual_scale = 8;
    for tick in 0..8 {
        let o = step_guard(&g, Vec3::default(), tick, true, Vec3::default());
        assert_eq!(o.shot.is_some(), tick & 1 != 0);
        assert_eq!(o.state.pos, g.pos);
        assert_eq!(o.state.phase, 1);
        assert_eq!(
            step_enemy(&g, Vec3::default(), tick, true, Vec3::default()),
            o
        );
        if let Some(shot) = o.shot {
            assert_eq!(shot.pos, g.pos);
            assert_eq!(shot.basis, g.basis);
        }
    }
    assert!(step_guard(&g, Vec3::default(), 1, false, Vec3::default())
        .shot
        .is_none());
}
#[test]
fn guard_uses_common_model_zero_weapon_damage_and_ram_recovery() {
    let mut g = at(0);
    g.speed = 0;
    g.phase = 1;
    let moved = step_guard(&g, Vec3::default(), 0, false, Vec3::default()).state;
    let ram = netwars_spatial::resolve_ram(
        moved,
        GUARD_HP,
        &Flight::default(),
        CollisionState::default(),
        32,
        IMPACT_VELOCITIES[0],
    );
    assert!(ram.hit);
    assert_eq!((ram.enemy_hp, ram.shields), (3, 31));
    let target = Target {
        active: 3,
        hp: GUARD_HP,
        ..Target::default()
    };
    assert_eq!(netwars_spatial::apply_gun_hit(target).hp, 3);
    let m = netwars_spatial::launch_missile(
        &Flight::default(),
        &Default::default(),
        16,
        true,
        true,
        Some(0),
    )
    .missile
    .unwrap();
    let hit = netwars_spatial::step_missile(&m, target, Vec3::default());
    assert!(hit.hit);
    assert_eq!((hit.target_hp, hit.target_phase), (0, -1));
}
#[test]
fn destroyed_guard_drifts_without_turning_and_retires_after_age_64() {
    let mut g = at(4500);
    g.phase = -1;
    g.visual_scale = 64;
    g.pitch_rate = 32;
    g.roll_rate = 32;
    let o = step_guard(&g, Vec3::default(), 1, true, Vec3::default());
    assert_eq!(o.state.active, 0);
    assert_eq!(o.state.basis, g.basis);
    assert_eq!(o.state.pos.z, g.pos.z - 275 * 65536);
    assert!(o.shot.is_none());
}
