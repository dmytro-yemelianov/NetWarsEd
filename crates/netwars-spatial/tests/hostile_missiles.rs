use netwars_spatial::{
    launch_hostile_missile, step_hostile_missile, Axis3, Basis, Enemy, Missile, Vec3,
};

#[test]
fn launch_copies_source_and_preserves_previous_slot_rates() {
    let previous = Missile {
        pitch_rate: 7,
        roll_rate: -9,
        yaw_rate: 3,
        ..Missile::default()
    };
    for (kind, variant, turn, acceleration) in [(1, 1, 8, 0), (4, 2, 32, 50)] {
        let source = Enemy {
            active: kind,
            pos: Vec3 { x: 1, y: -2, z: 3 },
            ..Enemy::default()
        };
        assert!(launch_hostile_missile(&previous, &source, false).is_none());
        let m = launch_hostile_missile(&previous, &source, true).unwrap();
        assert_eq!(
            (
                m.active,
                m.speed,
                m.speed_limit,
                m.turn_limit,
                m.acceleration
            ),
            (variant, 1600, 1600, turn, acceleration)
        );
        assert_eq!((m.pos, m.basis), (source.pos, source.basis));
        assert_eq!((m.pitch_rate, m.roll_rate, m.yaw_rate), (7, -9, 3));
    }
    assert!(launch_hostile_missile(&previous, &Enemy::default(), true).is_none());
}

#[test]
fn variant_one_retires_outside_observer_range_but_variant_two_keeps_flying() {
    let m = Missile {
        active: 1,
        pos: Vec3 {
            x: 0,
            y: 0,
            z: 50000 * 65536,
        },
        basis: Basis {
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
        },
        speed: 1600,
        speed_limit: 1600,
        turn_limit: 8,
        ..Missile::default()
    };
    let one = step_hostile_missile(&m, Vec3::default(), 32);
    let two = step_hostile_missile(&Missile { active: 2, ..m }, Vec3::default(), 32);
    assert_eq!((one.state.active, two.state.active), (0, 2));
    assert!(!one.hit && !two.hit);
}

#[test]
fn contact_after_motion_takes_one_shield_and_starts_explosion() {
    let m = Missile {
        active: 1,
        pos: Vec3 {
            x: 0,
            y: 0,
            z: 400 * 65536,
        },
        basis: Basis {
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
        },
        speed: 1600,
        speed_limit: 1600,
        turn_limit: 8,
        ..Missile::default()
    };
    let hit = step_hostile_missile(&m, Vec3::default(), 1);
    assert!(hit.hit);
    assert_eq!(
        (hit.shields, hit.state.phase, hit.state.visual_scale),
        (0, -1, 0)
    );
    assert_eq!(hit.state.pos, Vec3::default());
    let dead = step_hostile_missile(
        &Missile {
            phase: -1,
            visual_scale: 64,
            ..m
        },
        Vec3::default(),
        32,
    );
    assert_eq!(dead.state.active, 0);
}
