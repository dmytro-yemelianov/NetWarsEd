use netwars_spatial::{
    fighter_at, step_fighter, step_hostile, Basis, Fighter, HostileShot, Shot, Vec3, FIGHTER_HP,
};
fn facing_player() -> Basis {
    Basis {
        forward: netwars_spatial::Axis3 {
            x: 0,
            y: 0,
            z: -16384,
        },
        right: netwars_spatial::Axis3 {
            x: -16384,
            y: 0,
            z: 0,
        },
        up: netwars_spatial::Axis3 {
            x: 0,
            y: 16384,
            z: 0,
        },
    }
}
fn fighter() -> Fighter {
    fighter_at(
        Vec3 {
            x: 0,
            y: 0,
            z: 4500 * 65536,
        },
        facing_player(),
    )
}

#[test]
fn recovered_type_two_parameters_and_muzzle_order_are_preserved() {
    let f = fighter();
    assert_eq!(
        (
            FIGHTER_HP,
            f.speed,
            f.speed_limit,
            f.turn_limit,
            f.acceleration
        ),
        (2, 700, 700, 24, 0)
    );
    let o = step_fighter(&f, Vec3::default(), 4, true);
    let shot = o.shot.unwrap();
    assert_eq!(shot.pos, f.pos);
    assert_eq!(shot.basis, f.basis);
    assert_eq!(
        shot.vel,
        Vec3 {
            x: 0,
            y: 0,
            z: -67108864
        }
    );
    assert_eq!(o.state.pos.z, 4500 * 65536 - 175 * 65536);
    assert_eq!(o.state.active, 2);
}

#[test]
fn type_two_fires_only_on_aligned_four_update_cadence_with_a_free_slot() {
    let f = fighter();
    for tick in 0..8 {
        assert_eq!(
            step_fighter(&f, Vec3::default(), tick, true).shot.is_some(),
            tick % 4 == 0
        );
    }
    assert!(step_fighter(&f, Vec3::default(), 4, false).shot.is_none());
    let o = step_fighter(
        &f,
        Vec3 {
            x: 3000 * 65536,
            y: 4000 * 65536,
            z: 0,
        },
        4,
        true,
    );
    assert!(o.shot.is_none());
    assert_ne!(o.state.basis, f.basis);
    assert_ne!(o.state.pos.y, 0, "pursuit must leave the horizontal plane");
}

#[test]
fn close_chase_transitions_to_evade_in_the_same_update_after_firing() {
    let f = Fighter {
        visual_scale: 4,
        ..fighter()
    };
    let o = step_fighter(&f, Vec3::default(), 4, true);
    assert!(o.shot.is_some());
    assert_eq!((o.state.phase, o.state.pitch_rate), (1, 24));
    assert_eq!(o.shot.unwrap().basis, f.basis);
    assert_ne!(o.state.basis, f.basis);
    let f = Fighter {
        phase: 1,
        visual_scale: 1,
        ..fighter()
    };
    let o = step_fighter(&f, Vec3::default(), 4, true);
    assert_eq!((o.state.phase, o.state.pitch_rate), (0, 24));
    assert!(o.shot.is_none());
}

#[test]
fn dead_fighters_drift_without_turning_before_their_slot_retires() {
    let f = Fighter {
        phase: -1,
        visual_scale: 64,
        pitch_rate: 24,
        yaw_rate: 24,
        ..fighter()
    };
    let o = step_fighter(&f, Vec3::default(), 4, true);
    assert_eq!(o.state.active, 0);
    assert_eq!(o.state.pos.z, f.pos.z - 175 * 65536);
    assert_eq!(o.state.basis, f.basis);
    assert!(o.shot.is_none());
}

#[test]
fn hostile_contact_preserves_wide_right_axis_and_last_update_hit() {
    let p = HostileShot {
        shot: Shot::default(),
        ttl: 1,
    };
    let hit = step_hostile(
        &p,
        Vec3 {
            x: 900 * 65536,
            y: 0,
            z: 1024 * 65536,
        },
        32,
    );
    assert!(hit.hit);
    assert_eq!((hit.state.ttl, hit.shields), (0, 31));
    let miss = step_hostile(
        &p,
        Vec3 {
            x: 0,
            y: 0,
            z: (1024 + 257) * 65536,
        },
        32,
    );
    assert!(!miss.hit);
    assert_eq!((miss.state.ttl, miss.shields), (0, 32));
    let empty = HostileShot { ttl: 0, ..p };
    assert_eq!(step_hostile(&empty, Vec3::default(), 32).state, empty);
}
