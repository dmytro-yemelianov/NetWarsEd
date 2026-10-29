use netwars_spatial::{integrate_position, step, Flight, Input, Vec3};

#[test]
fn pitch_changes_height_and_inversion_remains_flyable() {
    let mut s = Flight::default();
    for tick in 0..90 {
        s = step(
            &s,
            Input {
                pitch_down: tick < 24,
                accelerate: tick < 18,
                ..Input::default()
            },
        )
        .state;
    }
    assert!(s.pos.y > 0, "flight must leave the horizontal plane");
    assert_ne!(s.basis.up.y, 16384);
    assert_eq!(s.throttle, 144);
    assert_eq!(s.pitch_rate, 0);
    for _ in 0..40 {
        s = step(
            &s,
            Input {
                decelerate: true,
                ..Input::default()
            },
        )
        .state;
    }
    assert_eq!(s.throttle, -112);
}

#[test]
fn keyboard_priority_ramp_release_and_shot_inheritance() {
    let mut s = Flight::default();
    let input = Input {
        pitch_up: true,
        pitch_down: true,
        yaw_left: true,
        yaw_right: true,
        ..Input::default()
    };
    for _ in 0..20 {
        s = step(&s, input).state;
    }
    assert_eq!((s.pitch_rate, s.yaw_rate), (24, 24));
    s = step(
        &s,
        Input {
            pitch_up: true,
            yaw_left: true,
            ..Input::default()
        },
    )
    .state;
    assert_eq!((s.pitch_rate, s.yaw_rate), (-2, -2));
    s = step(&s, Input::default()).state;
    assert_eq!((s.pitch_rate, s.yaw_rate), (0, 0));
    let mut s = Flight {
        vel: Vec3 {
            x: -123,
            y: 345,
            z: 678,
        },
        ..Flight::default()
    };
    let first = step(
        &s,
        Input {
            fire: true,
            ..Input::default()
        },
    );
    let shot = first.shot.unwrap();
    assert_eq!(
        shot.pos,
        Vec3 {
            x: 0,
            y: 4194304,
            z: 0
        }
    );
    assert_eq!(
        shot.vel,
        Vec3 {
            x: -123,
            y: 345,
            z: 67109542
        }
    );
    s = first.state;
    for _ in 0..2 {
        let o = step(
            &s,
            Input {
                fire: true,
                ..Input::default()
            },
        );
        assert!(o.shot.is_none());
        s = o.state;
    }
    assert!(step(
        &s,
        Input {
            fire: true,
            ..Input::default()
        }
    )
    .shot
    .is_some());
    let s = step(&s, Input::default()).state;
    assert_eq!(s.fire_gate, 0);
    assert!(step(
        &s,
        Input {
            fire: true,
            ..Input::default()
        }
    )
    .shot
    .is_some());
}

#[test]
fn integration_wraps_all_three_64_bit_components_without_arena_seams() {
    assert_eq!(
        integrate_position(
            Vec3 {
                x: i64::MAX,
                y: i64::MIN,
                z: 4096 * 65536
            },
            Vec3 {
                x: 1,
                y: -1,
                z: 65536
            }
        ),
        Vec3 {
            x: i64::MIN,
            y: i64::MAX,
            z: 4097 * 65536
        }
    );
}
